"""How many times per second does the client call these functions?

Run it before any other probe on a function: the cost of a hook is its rate times the
work per call (research/runs/run-20261223-frida-cost.md). It is also the model to copy
for a new probe.

    efm probe A -- .azoth/venv/Scripts/python.exe reverse/probes/client/frida-call-rate.py 0x145ee3b90
"""

from __future__ import annotations

import argparse
import json
import sys
import time
from pathlib import Path

from _paths import RUNTIME_EXE, attach, limited, probe_capture, safe_shutdown

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools" / "corpus"))
from catalog import PE  # noqa: E402

PROBE = "frida-call-rate"
# 1.460 with the private DTLS patch.
BUILD_SHA256 = "97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c"

# The counters are C: they do not take the script's lock, so the game's threads never
# wait for each other. Only teardown and stats run in JavaScript.
AGENT = r"""
const game = Process.getModuleByName('NewWorld.exe');
const counters = {};
rpc.exports = {
  hook(va, expected) {
    const target = game.base.add(ptr(va).sub(ptr('0x140000000')));
    const live = Array.from(new Uint8Array(target.readByteArray(expected.length / 2)))
      .map(b => ('0' + b.toString(16)).slice(-2)).join('');
    if (live !== expected) throw new Error(va + ': live bytes ' + live + ', file has ' + expected);
    const counter = Memory.alloc(8);
    const code = new CModule(`
      #include <gum/guminterceptor.h>
      extern volatile gint counter;
      void onEnter(GumInvocationContext * ic) { g_atomic_int_add(&counter, 1); }
    `, { counter });
    counters[va] = { counter, code };
    Interceptor.attach(target, code);
    Interceptor.flush();
  },
  stats() {
    return Object.fromEntries(Object.entries(counters).map(([va, c]) => [va, c.counter.readU32()]));
  },
  teardown() { Interceptor.detachAll(); Interceptor.flush(); }
};
"""


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("va", nargs="+", type=lambda text: int(text, 16), help="function start, in hexadecimal")
    parser.add_argument("--pid", type=int, help="client process, from `efm status`")
    parser.add_argument("--seconds", type=float, default=10.0)
    parser.add_argument("--out", type=Path, default=probe_capture(f"{PROBE}.json"))
    args = parser.parse_args()

    exe = PE(RUNTIME_EXE)
    device, session = attach(BUILD_SHA256, PROBE, args.pid)
    lost: list[str] = []
    session.on("detached", lambda reason, _crash: lost.append(reason))
    script = session.create_script(AGENT, name=PROBE)
    script.on("message", lambda message, _data: print(f"[{PROBE}] {message}", flush=True))
    result = {"probe": PROBE, "build": BUILD_SHA256, "seconds": args.seconds, "calls_per_second": {}}
    try:
        limited(script.load)
        api = script.exports_sync
        for va in args.va:
            limited(api.hook, hex(va), exe.read_va(va, 8).hex())
        first, started = limited(api.stats), time.perf_counter()
        time.sleep(args.seconds)
        last, elapsed = limited(api.stats), time.perf_counter() - started
        result["calls_per_second"] = {va: round((last[va] - first[va]) / elapsed, 1) for va in last}
    finally:
        result["client_lost"] = lost[0] if lost else None
        result["shutdown"] = "client gone" if lost else safe_shutdown(session, script, kill=False, device=device)
        args.out.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
        print(json.dumps(result), flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
