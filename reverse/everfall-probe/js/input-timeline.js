// Each input frame the client builds, with the player's real place and animation at that moment.
const rows = [];
const scripts = new Set();
const actors = new Set();
const LAYER = 0x2a8;
const PLAYER_LAYERS = 4;
const MATRIX_SLOT = 0x448;
// The world matrix an actor keeps, rows of four floats with the place in the last column.
const ACTOR_MATRIX = 0x4b0;

function vec3(p) { return [p.readFloat(), p.add(4).readFloat(), p.add(8).readFloat()]; }
function numberAt(p) { return p.isNull() ? null : p.readU32(); }
function layers() {
  const out = {};
  for (const key of scripts) {
    try {
      const first = ptr(key).add(0x190).readPointer();
      out[key] = [0, 1, 2, 3].map((index) => {
        const layer = first.add(index * LAYER);
        return [numberAt(layer.add(0x1f8).readPointer()), numberAt(layer.add(0x58).readPointer()),
          layer.add(0x24).readFloat(), layer.add(0x220).readU16()];
      });
    } catch (e) { out[key] = null; }
  }
  return out;
}
function others(own) {
  const out = {};
  for (const key of actors) {
    if (key === own) continue;
    try {
      const m = ptr(key).add(ACTOR_MATRIX);
      out[key] = [0xc, 0x1c, 0x2c, 0x4, 0x14].map((at) => m.add(at).readFloat());
    } catch (e) { out[key] = null; }
  }
  return out;
}
register('hook', function (fillVa, fillBytes, scriptVa, scriptBytes, placeVa, placeBytes) {
  Interceptor.attach(checkedTarget(placeVa, placeBytes), {
    onEnter(args) { actors.add(args[0].toString()); },
  });
  Interceptor.attach(checkedTarget(scriptVa, scriptBytes), {
    onEnter(args) {
      const begin = args[0].add(0x190).readPointer();
      const end = args[0].add(0x198).readPointer();
      if (end.sub(begin).toInt32() === PLAYER_LAYERS * LAYER) scripts.add(args[0].toString());
    },
  });
  Interceptor.attach(checkedTarget(fillVa, fillBytes), {
    onEnter(args) { this.frame = args[0]; this.actor = args[1]; },
    onLeave() {
      const f = this.frame;
      const slot = this.actor.readPointer().add(MATRIX_SLOT).readPointer();
      const m = new NativeFunction(slot, 'pointer', ['pointer'])(this.actor);
      const words = [];
      const end = f.add(0x38).readPointer();
      for (let p = f.add(0x30).readPointer(); p.compare(end) < 0; p = p.add(4)) words.push(p.readU32());
      rows.push({
        ms: Date.now(), id: f.add(0xa).readU16(), options: f.readU64().toString(16), words,
        dt: f.add(0xc0).readFloat(), camera: vec3(f.add(0xe0)),
        camera_turn: vec3(f.add(0xd0)).concat(f.add(0xdc).readFloat()),
        feet: [0xc, 0x1c, 0x2c].map((at) => m.add(at).readFloat()),
        facing: [m.add(0x4).readFloat(), m.add(0x14).readFloat()],
        speed: vec3(f.add(0x100)), layers: layers(),
        others: others(this.actor.toString()),
      });
    },
  });
  Interceptor.flush();
  return null;
});
register('take', function () { return rows.splice(0, rows.length); });
register('teardown', function () {
  Interceptor.detachAll();
  Interceptor.flush();
  return null;
});