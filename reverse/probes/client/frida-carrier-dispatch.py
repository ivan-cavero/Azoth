#!/usr/bin/env python3
"""Which handlers does the client's record dispatcher invoke? (Rust vs Python)

CONTEXT. Rung 15 is stuck against our Rust server because the client never dispatches our
ladder records to their handlers (`frida-carrier-65c-handler.py`: 0x65c handler 0 against
Rust, 1 against the Python world). `FUN_14647c210` is the generic dispatcher: it resolves a
handler from a table and calls it indirectly --

    v0  = *param_1
    A   = *(longlong *)(v0 + 0x68)
    off = *(int *)(A + 0x14)
    h   = **(void ***)(v0 + 0x68 + off)      // the code pointer it calls

This probe hooks `0x14647c210`, decodes `off` and the resolved handler RVA per call, and
counts them. Known handler RVAs: `0x65c` -> `0x146455ec0`, `0x663` -> `0x146447ac0`.

If our Rust run's handler map lacks `0x146455ec0`/`0x146447ac0` (while the Python run has
them), the ladder records are dropped BEFORE dispatch -- the fault is upstream of the
message processor.

Usage:
  python ef.py probe frida-carrier-dispatch --timeout 600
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

PROBE = "frida-carrier-dispatch"
PROBE_BUILD_SHA256 = "97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c"

DISPATCH = 0x14647C210

JS = r"""
const EXPECTED = __EXPECTED__;
const mod = Process.findModuleByName('NewWorld.exe');
if (mod === null) {
  send({ ev: 'error', error: 'NewWorld.exe not found' });
} else {
  const base = mod.base;
  const rva = (v) => base.add(v - 0x140000000);
  const counts = {};
  let total = 0;
  const sent = {};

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
  rpc.exports = {
    status() { return { total: total, counts: counts }; },
    teardown() { Interceptor.detachAll(); Interceptor.flush(); }
  };
  const DISPATCH_TARGET = checked(0x14647C210);

  Interceptor.attach(DISPATCH_TARGET, {
    onEnter() {
      total++;
      let off = null, handler = null, rec = null;
      try {
        const p1 = this.context.rcx;
        const p2 = this.context.rdx;
        const v0 = p1.readPointer();
        const A = v0.add(0x68).readPointer();
        off = A.add(0x14).readS32();
        const pv2 = v0.add(0x68 + off);
        handler = pv2.readPointer().readPointer(); // (**(code **)*puVar2): two derefs
        rec = p2.readPointer();
      } catch (e) {}
      const hr = handler ? handler.sub(base).toString(16) : 'null';
      counts[hr] = (counts[hr] || 0) + 1;
      if (counts[hr] <= 2 && handler) {
        let bt = [];
        try {
          bt = Thread.backtrace(this.context, Backtracer.ACCURATE)
                 .map((a) => DebugSymbol.fromAddress(a).toString());
        } catch (e) {}
        send({ ev: 'dispatch', handler_rva: hr, off: off, record: rec && rec.toString(),
               n: total, ret_rva: this.returnAddress ? this.returnAddress.sub(base).toString(16) : null,
               backtrace: bt });
      }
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
    expected = {hex(DISPATCH): exe.read_va(DISPATCH, 8).hex()}
    src = JS.replace("__EXPECTED__", json.dumps(expected))
    out = probe_capture(f"carrier-dispatch-{int(time.time())}.jsonl")
    out.parent.mkdir(parents=True, exist_ok=True)
    fh = None
    script = None
    try:
        fh = out.open("a", encoding="utf-8")
        script = session.create_script(src)

        def on_message(m, _d):
            if m.get("type") == "send":
                payload = m["payload"]
                fh.write(json.dumps(payload) + "\n")
                fh.flush()
                print(f"[disp] {json.dumps(payload)[:300]}", flush=True)
            else:
                print("[disp] err:", str(m.get("description"))[:300], flush=True)

        script.on("message", on_message)
        limited(script.load)
        api = script.exports_sync
        print(f"[disp] live -> {out}", flush=True)
        end = time.time() + args.timeout
        try:
            while time.time() < end:
                time.sleep(args.poll)
                try:
                    st = limited(api.status)
                    print(f"[disp] total={st['total']} counts={json.dumps(st['counts'])}", flush=True)
                except Exception as exc:  # noqa: BLE001
                    print("[disp] status error:", exc, flush=True)
        except KeyboardInterrupt:
            pass
    finally:
        strategy = safe_shutdown(session, script, kill=False, device=device)
        print(f"[disp] shutdown: {strategy}", flush=True)
        if fh is not None:
            fh.close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
