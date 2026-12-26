// Read-only: remote-actor interest slots and the client's removal handlers.
const SLOT_TABLE_OFFSET = 0x608;
const SLOT_STRIDE = 0x10;
const ACTOR_ID_OFFSET = 0x870;
const GDE_ID_OFFSET = 0x880;
const MAX_EVENTS = 128;
const WATCHED_INTERESTS = [1];
for (let id = 90; id <= 127; id++) WATCHED_INTERESTS.push(id);

const state = {
  mod: null, base: null, manager: null, hooks: {}, events: [],
  stopCounts: {}, gdeCounts: {}, dispatchCounts: {},
};

function vaOf(address) {
  try {
    if (!address) return null;
    if (address.compare(state.base) < 0 || address.compare(state.base.add(state.mod.size)) >= 0) {
      return address.toString();
    }
    return '0x' + address.sub(state.base).add(ptr('0x140000000')).toString(16);
  } catch (e) { return null; }
}

function hexBytes(address, count) {
  const bytes = new Uint8Array(address.readByteArray(count));
  let out = '';
  for (let i = 0; i < bytes.length; i++) out += ('0' + bytes[i].toString(16)).slice(-2);
  return out;
}

function readSlot(manager, id) {
  try {
    const obj = manager.add(SLOT_TABLE_OFFSET + id * SLOT_STRIDE).readPointer();
    if (obj.isNull()) return null;
    return {
      actor_id: hexBytes(obj.add(ACTOR_ID_OFFSET), 16),
      gde_id: '0x' + obj.add(GDE_ID_OFFSET).readU64().toString(16),
    };
  } catch (e) { return { error: String(e) }; }
}

function readSlots(manager) {
  const occupied = [];
  for (const id of WATCHED_INTERESTS) {
    const slot = readSlot(manager, id);
    if (slot !== null) occupied.push(Object.assign({ interest_id: id }, slot));
  }
  return occupied;
}

function pushEvent(event) {
  state.events.push(event);
  if (state.events.length > MAX_EVENTS) state.events.shift();
}

register('init', function (specs) {
  state.mod = Process.findModuleByName('NewWorld.exe');
  if (state.mod === null) throw new Error('NewWorld.exe not loaded');
  state.base = state.mod.base;
  for (const spec of specs) {
    const target = checkedTarget(spec.va, spec.expected);
    const entry = { count: 0, errors: 0 };
    state.hooks[spec.kind] = entry;
    Interceptor.attach(target, {
      onEnter(args) {
        const now = Date.now();
        entry.count++;
        try {
          if (spec.kind === 'frame' || spec.kind === 'state_bundle') return;
          const manager = args[0];
          if (!manager.isNull()) state.manager = manager;
          if (spec.kind === 'stop') {
            const id = args[1].toUInt32() & 0xffff;
            const flag = args[2].toUInt32() & 0xff;
            state.stopCounts[id] = (state.stopCounts[id] || 0) + 1;
            pushEvent({
              kind: 'stop', t_ms: now, interest_id: id, flag: flag,
              caller: vaOf(this.returnAddress), slot_before: readSlot(manager, id),
            });
          } else if (spec.kind === 'gde_removal') {
            const gde = '0x' + args[1].toString(16);
            state.gdeCounts[gde] = (state.gdeCounts[gde] || 0) + 1;
            pushEvent({ kind: 'gde_removal', t_ms: now, gde_id: gde, caller: vaOf(this.returnAddress) });
          } else if (spec.kind === 'record_dispatch') {
            const id = args[1].toUInt32() & 0xffff;
            state.dispatchCounts[id] = (state.dispatchCounts[id] || 0) + 1;
          }
        } catch (e) { entry.errors++; }
      },
    });
  }
  Interceptor.flush();
  return { hooks: Object.keys(state.hooks) };
});

register('sample', function () {
  const counts = {};
  for (const [kind, hook] of Object.entries(state.hooks)) counts[kind] = hook.count;
  const out = { t_ms: Date.now(), manager: state.manager ? state.manager.toString() : null, counts: counts, dispatch_counts: state.dispatchCounts, slots: null };
  if (state.manager) {
    try { out.slots = readSlots(state.manager); } catch (e) { out.slots_error = String(e); }
  }
  return out;
});

register('report', function () {
  const hooks = {};
  for (const [kind, hook] of Object.entries(state.hooks)) hooks[kind] = { count: hook.count, errors: hook.errors };
  return {
    hooks: hooks,
    stop_counts: state.stopCounts,
    gde_counts: state.gdeCounts,
    dispatch_counts: state.dispatchCounts,
    events: state.events,
  };
});

register('teardown', function () {
  Interceptor.detachAll();
  Interceptor.flush();
  return null;
});
