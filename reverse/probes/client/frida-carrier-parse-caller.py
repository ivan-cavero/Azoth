#!/usr/bin/env python3
"""Name the decoder/router that calls the client's record parser.

`FUN_146b701b0` is the parse step (validated: it runs in the Python control and starves
against the Rust server). It is reached through a vtable, so a static `--callers-of`
finds nothing. This probe records the return address of every parse call, which IS the
caller -- the decode/router -- and counts it. Run against the Python control to name the
router with 1.460-native evidence, then against the Rust server to see whether it fires.

Read-only. Usage:  python ef.py probe frida-carrier-parse-caller --timeout 600
"""

from __future__ import annotations

import argparse
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools" / "corpus"))
from _paths import RUNTIME_EXE, attach, limited, probe_capture, safe_shutdown  # noqa: E402
from catalog import PE  # noqa: E402

PROBE = "frida-carrier-parse-caller"
PROBE_BUILD_SHA256 = "97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c"

PARSE = 0x146B701B0

JS = r"""
const EXPECTED = __EXPECTED__;
const mod = Process.findModuleByName('NewWorld.exe');
if (mod === null) { send({ ev: 'error', error: 'no exe' }); } else {
  const base = mod.base;
  const rva = (v) => base.add(v - 0x140000000);
  function checked(va) {
    const target = rva(va);
    const expected = EXPECTED['0x' + va.toString(16)];
    if (!expected) throw new Error('0x' + va.toString(16) + ': no file bytes');
    const live = Array.from(new Uint8Array(target.readByteArray(expected.length / 2)))
      .map(b => ('0' + b.toString(16)).slice(-2)).join('');
    if (live !== expected) {
      throw new Error('0x' + va.toString(16) + ': live bytes ' + live + ', file has ' + expected);
    }
    return target;
  }
  let parse = 0;
  const callers = {};
  rpc.exports = {
    status() { return { parse: parse, callers: callers }; },
    teardown() { Interceptor.detachAll(); Interceptor.flush(); }
  };
  const PARSE_TARGET = checked(0x146B701B0);
  Interceptor.attach(PARSE_TARGET, {
    onEnter() {
      parse++;
      try {
        const r = this.returnAddress.sub(base).toString(16);
        callers[r] = (callers[r] || 0) + 1;
        if (callers[r] <= 2) send({ ev: 'caller', caller_rva: r, n: parse });
      } catch (e) {}
    }
  });
  send({ ev: 'ready', base: base.toString(16) });
}
"""


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--pid", type=int, help="client process, from `efm status`")
    ap.add_argument("--timeout", type=int, default=600)
    ap.add_argument("--wait", type=int, default=300)
    ap.add_argument("--poll", type=float, default=15.0)
    args = ap.parse_args()
    device, session = attach(PROBE_BUILD_SHA256, PROBE, args.pid)
    exe = PE(RUNTIME_EXE)
    expected = {hex(PARSE): exe.read_va(PARSE, 8).hex()}
    src = JS.replace("__EXPECTED__", json.dumps(expected))
    out = probe_capture(f"carrier-parse-caller-{int(time.time())}.jsonl")
    out.parent.mkdir(parents=True, exist_ok=True)
    fh = None
    script = None
    try:
        fh = out.open("a", encoding="utf-8")
        script = session.create_script(src)

        def on_message(m, _d):
            if m.get("type") == "send":
                payload = m["payload"]
                fh.write(json.dumps(payload) + chr(10)); fh.flush()
                print(f"[pc] {json.dumps(payload)[:300]}", flush=True)
            else:
                print("[pc] err:", str(m.get("description"))[:300], flush=True)

        script.on("message", on_message)
        limited(script.load)
        api = script.exports_sync
        print(f"[pc] live -> {out}", flush=True)
        end = time.time() + args.timeout
        try:
            while time.time() < end:
                time.sleep(args.poll)
                try:
                    st = limited(api.status)
                    print(f"[pc] parse={st['parse']} callers={json.dumps(st['callers'])}", flush=True)
                except Exception as exc:
                    print("[pc] status error:", exc, flush=True)
        except KeyboardInterrupt:
            pass
    finally:
        strategy = safe_shutdown(session, script, kill=False, device=device)
        print(f"[pc] shutdown: {strategy}", flush=True)
        if fh is not None:
            fh.close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
