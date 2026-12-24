// For each hooked function: calls, returned low bytes and chosen fields, grouped by one argument.
const MAX_OBJECTS = 64;
const functions = {};

function readField(object, field) {
  try {
    let p = object;
    for (const offset of field.path.slice(0, -1)) p = p.add(offset).readPointer();
    p = p.add(field.path[field.path.length - 1]);
    if (field.size === 1) return p.readU8();
    if (field.size === 2) return p.readU16();
    if (field.size === 4) return p.readU32();
    const value = p.readPointer();
    const mod = Process.getModuleByName('NewWorld.exe');
    const inside = value.compare(mod.base) >= 0 && value.compare(mod.base.add(mod.size)) < 0;
    return inside ? 'va ' + value.sub(mod.base).add(ptr('0x140000000')) : value.toString();
  } catch (e) { return null; }
}
register('hook', function (va, expected, argument) {
  const target = checkedTarget(va, expected);
  const entry = { objects: new Map(), dropped: 0 };
  functions[va + '@' + argument] = entry;
  Interceptor.attach(target, {
    onEnter(args) { this.object = args[argument]; },
    onLeave(value) {
      const key = this.object.toString();
      let seen = entry.objects.get(key);
      if (!seen) {
        if (entry.objects.size >= MAX_OBJECTS) { entry.dropped++; return; }
        seen = { calls: 0, low_bytes: {}, last: null };
        entry.objects.set(key, seen);
      }
      seen.calls++;
      const low = value.and(0xff).toString();
      seen.low_bytes[low] = (seen.low_bytes[low] || 0) + 1;
      seen.last = value.toString();
    },
  });
  Interceptor.flush();
  return null;
});
function readFields(object, fields) {
  const values = {};
  for (const field of fields) values[field.name] = readField(ptr(object), field);
  return values;
}
register('sample', function (fields) {
  const objects = {};
  for (const entry of Object.values(functions)) {
    for (const object of entry.objects.keys()) objects[object] = readFields(object, fields);
  }
  return [Date.now(), objects];
});
register('report', function (fields) {
  const out = {};
  for (const [va, entry] of Object.entries(functions)) {
    out[va] = { dropped: entry.dropped, objects: Array.from(entry.objects, ([object, seen]) => {
      return Object.assign({ object, fields: readFields(object, fields) }, seen);
    }) };
  }
  return out;
});
register('teardown', function () {
  Interceptor.detachAll();
  Interceptor.flush();
  return null;
});
