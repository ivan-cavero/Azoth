const mod = Process.findModuleByName('NewWorld.exe');
if (!mod) throw new Error('no NewWorld.exe module');
const target = checkedTarget('0x1461adb90', %EXPECTED%);
const batch = [];
register('drain', function () { return batch.splice(0); });
register('teardown', function () {
  Interceptor.detachAll();
  Interceptor.flush();
  return null;
});
setInterval(function () {
  if (batch.length) send({ kind: 'unmarshal_batch', records: batch.splice(0) });
}, 1000);
send({ kind: 'ready', base: mod.base.toString(), target: target.toString() });
Interceptor.attach(target, {
  onEnter(args) {
    // FUN_1461adb90(param_1, param_2, param_3, param_4)
    // param_3 is the reader/context pointer the body advances (+0x18, +0x30, +0x6c).
    let p3 = null, p2 = null, p4 = null;
    try { p3 = args[2]; } catch (e) {}
    try { p2 = args[1]; } catch (e) {}
    try { p4 = args[3]; } catch (e) {}
    const rec = {
      kind: 'unmarshal',
      t: Date.now(),
      p1: args[0].toString(),
      p2: p2 ? p2.toString() : null,
      p3: p3 ? p3.toString() : null,
      p4: p4 ? p4.toString() : null,
    };
    // Best-effort reads. A wrong offset yields garbage, not a crash, because
    // every read is guarded and the probe must never take the client down.
    const tryU32 = (addr) => { try { return addr.readU32(); } catch (e) { return null; } };
    const tryHex = (addr, n) => {
      try { return Array.from(new Uint8Array(addr.readByteArray(n))); } catch (e) { return null; }
    };
    // param_3 is a uint* FLAGS word (`*param_3 >> 2 & 1` is tested in the body),
    // and param_3+6 (i.e. +0x18 bytes) is a second flag block. The PAYLOAD is
    // param_4, the reader object, which is why reading param_3 gave all zeroes on
    // the first run (731 calls, one shape). Read the flags properly and dump the
    // reader's head so the buffer pointers can be followed on the next iteration.
    if (p3 !== null) {
      rec.flags = tryU32(p3);
      rec.flags18 = tryU32(p3.add(0x18));
    }
    if (p4 !== null) {
      rec.p4_head = tryHex(p4, 64);
      rec.p4_0x00 = tryU32(p4);
      rec.p4_0x08 = tryU32(p4.add(8));
      rec.p4_0x10 = tryU32(p4.add(0x10));
      rec.p4_0x18 = tryU32(p4.add(0x18));
      // follow the first pointer-looking qword if it lands in a mapped range
      try {
        const q0 = p4.readPointer();
        if (q0 && !q0.isNull()) rec.p4_ptr0_head = tryHex(q0, 64);
      } catch (e) {}
      try {
        const q1 = p4.add(8).readPointer();
        if (q1 && !q1.isNull()) rec.p4_ptr1_head = tryHex(q1, 64);
      } catch (e) {}
    }
    batch.push(rec);
  }
});
