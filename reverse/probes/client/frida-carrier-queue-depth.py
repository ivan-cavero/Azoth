#!/usr/bin/env python3
"""How deep is the client's inbound message queue? (Rust vs Python)

The drainer `FUN_146b6e7c0` pops from a concurrent queue at `processor+0x50`, and its
64-bit item count lives at `queue+0x30` (decompiled: `plVar5 = (longlong *)(piVar12 + 0xc);
*plVar5 = *plVar5 + -1;`, where piVar12 is an `int *`). A depth that reaches 1 proves a
record was ENQUEUED (the parse accepted it); a depth that stays 0 while the drainer runs
proves nothing is ever enqueued -- the loss is in the parse, before the queue.

Read-only. Usage:
  python ef.py probe frida-carrier-queue-depth --timeout 600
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

PROBE = "frida-carrier-queue-depth"
PROBE_BUILD_SHA256 = "97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c"

DRAIN = 0x146B6E7C0

JS = r"""
const EXPECTED = __EXPECTED__;
const mod = Process.findModuleByName('NewWorld.exe');
if (mod === null) {
  send({ ev: 'error', error: 'NewWorld.exe not found' });
} else {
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
  let drains = 0;
  const queues = {};   // queue ptr -> {maxDepth, positives}
  function note(q) {
    const key = q.toString();
    let rec = queues[key];
    if (rec === undefined) { rec = { maxDepth: 0, positives: 0 }; queues[key] = rec; }
    return rec;
  }
  rpc.exports = {
    status() { return { drains: drains, queues: queues }; },
    teardown() { Interceptor.detachAll(); Interceptor.flush(); }
  };
  const DRAIN_TARGET = checked(0x146B6E7C0);
  Interceptor.attach(DRAIN_TARGET, {
    onEnter() {
      drains++;
      try {
        const q = this.context.rcx.add(0x50).readPointer();
        if (!q.isNull()) {
          const rec = note(q);
          const d = q.add(0x30).readS64().toNumber();
          if (d > rec.maxDepth) rec.maxDepth = d;
          if (d > 0) {
            rec.positives++;
            if (rec.positives <= 5) send({ ev: 'depth', q: q.toString(), depth: d, drains: drains });
          }
        }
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
    expected = {hex(DRAIN): exe.read_va(DRAIN, 8).hex()}
    src = JS.replace("__EXPECTED__", json.dumps(expected))
    out = probe_capture(f"carrier-queue-depth-{int(time.time())}.jsonl")
    out.parent.mkdir(parents=True, exist_ok=True)
    fh = None
    script = None
    try:
        fh = out.open("a", encoding="utf-8")
        script = session.create_script(src)

        def on_message(m, _d):
            if m.get("type") == "send":
                payload = m["payload"]
                fh.write(json.dumps(payload) + chr(10))
                fh.flush()
                print(f"[qd] {json.dumps(payload)[:300]}", flush=True)
            else:
                print("[qd] err:", str(m.get("description"))[:300], flush=True)

        script.on("message", on_message)
        limited(script.load)
        api = script.exports_sync
        print(f"[qd] live -> {out}", flush=True)
        end = time.time() + args.timeout
        try:
            while time.time() < end:
                time.sleep(args.poll)
                try:
                    st = limited(api.status)
                    print(f"[qd] drains={st['drains']} queues={json.dumps(st['queues'])}", flush=True)
                except Exception as exc:  # noqa: BLE001
                    print("[qd] status error:", exc, flush=True)
        except KeyboardInterrupt:
            pass
    finally:
        strategy = safe_shutdown(session, script, kill=False, device=device)
        print(f"[qd] shutdown: {strategy}", flush=True)
        if fh is not None:
            fh.close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
