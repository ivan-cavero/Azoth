#!/usr/bin/env python3
"""Does the inbound parse chain run against the Rust server? (three validated-adjacent hooks)

Chain (1.460, all inside NewWorld.exe next to the drainer):
  FUN_146b701b0  parse: builds the typed object from the inbound record
  FUN_146b707d0  type dispatch: ten-GUID switch; fallback enqueues
  FUN_146b6d590  enqueue: pushes {object, owner} into the ring, bumps queue+0x30

`FUN_146b6d590` is validated (captured as the enqueue PC against the Python control).
Run against the Rust server: if the PARSE never fires, the bytes never reach the parser
(routing/DTLS layer); if the parse fires but the enqueue never does, the parse REJECTS our
records. Read-only.

Usage:  python ef.py probe frida-carrier-inbound-chain --timeout 600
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

PROBE = "frida-carrier-inbound-chain"
PROBE_BUILD_SHA256 = "97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c"

DEFRAMER = 0x146AE5A70   # Carrier record de-frame/reassembly state machine
PARSE = 0x146B701B0
DISPATCH = 0x146B707D0
ENQUEUE = 0x146B6D590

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
  let deframe = 0, parse = 0, dispatch = 0, enqueue = 0;
  const states = {};
  rpc.exports = {
    status() { return { deframe: deframe, states: states, parse: parse, dispatch: dispatch, enqueue: enqueue }; },
    teardown() { Interceptor.detachAll(); Interceptor.flush(); }
  };
  const T_DEFRAMER = checked(0x146AE5A70);
  const T_PARSE = checked(0x146B701B0);
  const T_DISPATCH = checked(0x146B707D0);
  const T_ENQUEUE = checked(0x146B6D590);
  Interceptor.attach(T_DEFRAMER, {
    onEnter() {
      deframe++;
      try { const st = this.context.rcx.readS32(); states[st] = (states[st] || 0) + 1; } catch (e) {}
    }
  });
  Interceptor.attach(T_PARSE, { onEnter() { parse++; } });
  Interceptor.attach(T_DISPATCH, { onEnter() { dispatch++; } });
  Interceptor.attach(T_ENQUEUE, { onEnter() { enqueue++; } });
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
    expected = {hex(va): exe.read_va(va, 8).hex() for va in (DEFRAMER, PARSE, DISPATCH, ENQUEUE)}
    src = JS.replace("__EXPECTED__", json.dumps(expected))
    out = probe_capture(f"carrier-chain-{int(time.time())}.jsonl")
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
                print(f"[chain] {json.dumps(payload)[:300]}", flush=True)
            else:
                print("[chain] err:", str(m.get("description"))[:300], flush=True)

        script.on("message", on_message)
        limited(script.load)
        api = script.exports_sync
        print(f"[chain] live -> {out}", flush=True)
        end = time.time() + args.timeout
        try:
            while time.time() < end:
                time.sleep(args.poll)
                try:
                    st = limited(api.status)
                    print(f"[chain] deframe={st['deframe']} states={json.dumps(st['states'])} parse={st['parse']} dispatch={st['dispatch']} enqueue={st['enqueue']}", flush=True)
                except Exception as exc:
                    print("[chain] status error:", exc, flush=True)
        except KeyboardInterrupt:
            pass
    finally:
        strategy = safe_shutdown(session, script, kill=False, device=device)
        print(f"[chain] shutdown: {strategy}", flush=True)
        if fh is not None:
            fh.close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
