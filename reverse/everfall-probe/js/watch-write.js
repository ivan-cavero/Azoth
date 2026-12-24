// Watch writes to one word with hardware watchpoints on every client thread.
// Hits are counted in the exception handler and reported only when asked.

const CC_CHARINSTANCE_VA = 0x1485c2850;

let mod = null;
let base = null;
let renderCtx = null;
let gateHookId = null;
let active = null;
let otherExceptions = 0;
const nodes = new Map();
const nodeSeen = new Map();

function at(va) { return base.add(va - 0x140000000); }
function rptr(p) { try { if (!p || p.isNull()) return null; const q = p.readPointer(); return q.isNull() ? null : q; } catch (e) { return null; } }
function normPath(s) { return String(s || '').split(String.fromCharCode(92)).join('/').toLowerCase(); }
function compCount(entity) {
  try {
    if (!entity || entity.isNull()) return 0;
    const b = entity.add(0x10).readPointer();
    const e = entity.add(0x18).readPointer();
    if (b.isNull() || e.isNull()) return 0;
    const n = e.sub(b).toInt32();
    if (n < 8 || n % 8 !== 0 || n > (1 << 20)) return 0;
    return n / 8;
  } catch (e) { return 0; }
}
function readWatch(address, size) {
  try {
    if (size === 1) return address.readU8();
    if (size === 2) return address.readU16();
    if (size === 8) return '0x' + address.readU64().toString(16);
    return address.readU32();
  } catch (e) { return null; }
}
function inModule(p) {
  try { return !!p && p.compare(base) >= 0 && p.compare(base.add(mod.size)) < 0; } catch (e) { return false; }
}
function moduleOffset(p) {
  try { if (inModule(p)) return '0x' + p.sub(base).toString(16); } catch (e) {}
  return p ? p.toString() : null;
}
function shortStack(ctx) {
  try {
    return Thread.backtrace(ctx, Backtracer.FUZZY).slice(0, 7).map((a) => {
      try { return inModule(a) ? a.sub(base).toString(16) : a.toString(); } catch (e) { return a.toString(); }
    });
  } catch (e) { return []; }
}
function firstRegs(ctx) {
  const out = {};
  if (!ctx) return out;
  for (const name of ['rax', 'rbx', 'rcx', 'rdx', 'rsi', 'rdi']) {
    try { out[name] = ctx[name] ? ctx[name].toString() : null; } catch (e) { out[name] = null; }
  }
  return out;
}
function collectNode(p) {
  try {
    if (!p || p.isNull()) return;
    const key = p.toString();
    if (nodeSeen.has(key)) return;
    nodeSeen.set(key, true);
    const vt = at(CC_CHARINSTANCE_VA);
    for (const off of [0, 0xe0, 0x108, 0x1a8, 0x1d0]) {
      const rn = p.sub(off);
      let helper = null;
      try { helper = rptr(rn.add(0x5c0)); } catch (e) { continue; }
      if (!helper) continue;
      let hvt = null;
      try { hvt = helper.readPointer(); } catch (e) { continue; }
      if (!hvt.equals(vt)) continue;
      const comp = rn.sub(0x1c0);
      let entity = null, comps = 0;
      try { entity = rptr(comp.add(0x08)); if (entity) comps = compCount(entity); } catch (e) {}
      const role = comps >= 120 ? 'local' : (comps >= 40 ? 'remote' : 'other');
      nodes.set(helper.toString(), {
        helper: helper.toString(), rn: rn.toString(),
        entity: entity ? entity.toString() : null, comps: comps, role: role,
      });
      return;
    }
  } catch (e) {}
}
function liveInfo(n) {
  try {
    const h = ptr(n.helper);
    return {
      helper: n.helper, rn: n.rn, entity: n.entity, comps: n.comps, role: n.role,
      h240: h.add(0x240).readU32(), h250: h.add(0x250).readS32(),
      cf0: '0x' + h.add(0xcf0).readU32().toString(16),
    };
  } catch (e) { return Object.assign({}, n, { h240: null, h250: null, cf0: null }); }
}
function resolveLocal() {
  const locals = Array.from(nodes.values()).filter((n) => n.role === 'local');
  if (!locals.length) {
    return { found: false, kind: 'local', reason: renderCtx ? 'no local character node seen yet' : 'no render context yet',
             nodes_seen: nodes.size };
  }
  const chosen = liveInfo(locals[0]);
  let listCount = null;
  try { if (renderCtx) listCount = renderCtx.add(0x10cd8).readU32(); } catch (e) {}
  return Object.assign({ found: true, kind: 'local', list_count: listCount, nodes_seen: nodes.size }, chosen);
}
function resolveRemote() {
  const local = resolveLocal();
  const localHelper = local.found ? local.helper : null;
  const others = Array.from(nodes.values()).filter((n) => n.helper !== localHelper);
  const remotes = others.filter((n) => n.role === 'remote').map(liveInfo);
  remotes.sort((a, b) => {
    const pa = (a.h240 >= 1 && a.h240 <= 20) ? 0 : 1;
    const pb = (b.h240 >= 1 && b.h240 <= 20) ? 0 : 1;
    if (pa !== pb) return pa - pb;
    return a.h240 - b.h240;
  });
  const chosen = remotes.length ? remotes[0] : null;
  return {
    found: !!chosen, kind: 'remote', helper: chosen ? chosen.helper : null,
    rn: chosen ? chosen.rn : null, entity: chosen ? chosen.entity : null,
    comps: chosen ? chosen.comps : null, h240: chosen ? chosen.h240 : null,
    h250: chosen ? chosen.h250 : null, cf0: chosen ? chosen.cf0 : null,
    candidates_count: remotes.length, candidates: remotes.slice(0, 16),
    local_helper: localHelper, local: local.found ? local : null,
    nodes_seen: nodes.size,
  };
}
function handleException(details) {
  try {
    const type = details && details.type ? details.type : '';
    if (type !== 'single-step') {
      if (active) otherExceptions++;
      return false;
    }
    if (!active) return true;
    if (active.stopped) return true;
    active.hits++;
    const ctx = details.context;
    const pc = ctx && ctx.pc ? ctx.pc : (details.address || null);
    const key = pc ? moduleOffset(pc) : 'unknown';
    let writer = active.writers.get(key);
    const now = Date.now() - active.startedMs;
    if (!writer) {
      writer = {
        next_pc: pc ? pc.toString() : null, rva: key, count: 0,
        first_ms: now, last_ms: now, stacks: [], regs: firstRegs(ctx),
      };
      active.writers.set(key, writer);
    }
    writer.count++;
    writer.last_ms = now;
    if (writer.stacks.length < 2) writer.stacks.push(shortStack(ctx));
    if (active.hits >= active.maxHits) active.stopped = true;
    return true;
  } catch (e) {
    if (active) active.handler_errors = (active.handler_errors || 0) + 1;
    return true;
  }
}
function snapshot() {
  const s = active;
  if (!s) return { hits: 0, stopped: true, writers: [] };
  const writers = [];
  for (const w of s.writers.values()) {
    writers.push({
      next_pc: w.next_pc, rva: w.rva, count: w.count,
      first_ms: w.first_ms, last_ms: w.last_ms, stacks: w.stacks, regs: w.regs,
    });
  }
  return {
    hits: s.hits, stopped: s.stopped, elapsed_ms: Date.now() - s.startedMs,
    current_value: readWatch(s.watched, s.size), initial_value: s.initial,
    threads_armed: s.armed.size, arm_errors: s.armErrors, first_arm_error: s.firstError,
    unset_errors: s.unsetErrors, other_exceptions: otherExceptions,
    handler_errors: s.handler_errors || 0, writers_count: writers.length, writers: writers,
  };
}
function unsetAll(s) {
  try {
    for (const t of Process.enumerateThreads()) {
      if (!s.armed.has(t.id)) continue;
      try {
        if (typeof t.unsetHardwareWatchpoint === 'function') t.unsetHardwareWatchpoint(0);
        else if (typeof t.clearHardwareWatchpoint === 'function') t.clearHardwareWatchpoint(0);
      } catch (e) { s.unsetErrors++; }
    }
  } catch (e) { s.unsetErrors++; }
}

register('init', function (cfg) {
  mod = Process.findModuleByName('NewWorld.exe');
  if (mod === null) throw new Error('NewWorld.exe not found');
  if (normPath(mod.path) !== normPath(cfg.path)) {
    throw new Error('module path mismatch: live ' + mod.path + ', expected ' + cfg.path);
  }
  base = mod.base;
  Process.setExceptionHandler(handleException);
  const target = checkedTarget('0x146ba39e0', cfg.render_gate_head);
  gateHookId = Interceptor.attach(target, {
    onEnter(args) {
      try {
        if (!renderCtx) {
          const ctx = args[0];
          if (ctx && !ctx.isNull()) {
            const lp = ctx.add(0x10cd0).readPointer();
            if (!lp.isNull()) {
              const n = ctx.add(0x10cd8).readU32();
              if (n > 0 && n < 4000) renderCtx = ctx;
            }
          }
        }
        collectNode(args[1]);
      } catch (e) {}
    },
  });
  const threads = Process.enumerateThreads();
  return {
    base: base.toString(), gate_hook: gateHookId, threads: threads.length,
    has_watchpoint: !!(threads.length && typeof threads[0].setHardwareWatchpoint === 'function'),
  };
});
register('resolve', function (kind) { return kind === 'remote' ? resolveRemote() : resolveLocal(); });
register('arm', function (cfg) {
  const address = ptr(cfg.address);
  const threads = Process.enumerateThreads();
  if (!threads.length || typeof threads[0].setHardwareWatchpoint !== 'function') {
    throw new Error('Frida hardware watchpoints are unavailable on this client');
  }
  const state = {
    watched: address, size: cfg.size, maxHits: cfg.hits,
    stopped: false, hits: 0, writers: new Map(),
    armed: new Map(), failed: new Set(),
    armErrors: 0, firstError: null, unsetErrors: 0,
    startedMs: Date.now(), initial: readWatch(address, cfg.size), interval: null,
  };
  active = state;
  function armThread(t) {
    if (!t || state.armed.has(t.id) || state.failed.has(t.id)) return;
    try {
      t.setHardwareWatchpoint(0, state.watched, state.size, 'w');
      state.armed.set(t.id, true);
    } catch (e) {
      state.armErrors++;
      state.failed.add(t.id);
      if (!state.firstError) state.firstError = String(e);
    }
  }
  for (const t of threads) armThread(t);
  state.interval = setInterval(function () {
    if (!active || active !== state) return;
    try { for (const t of Process.enumerateThreads()) armThread(t); } catch (e) {}
  }, 400);
  return {
    watched: address.toString(), initial_value: state.initial,
    threads: threads.length, threads_armed: state.armed.size,
    arm_errors: state.armErrors, first_arm_error: state.firstError,
  };
});
register('status', function () { return snapshot(); });
register('disarm', function () {
  const s = active;
  if (!s) return snapshot();
  const report = snapshot();
  s.stopped = true;
  if (s.interval) { clearInterval(s.interval); s.interval = null; }
  unsetAll(s);
  if (gateHookId !== null) {
    try { Interceptor.detach(gateHookId); } catch (e) {}
    gateHookId = null;
  }
  report.unset_errors = s.unsetErrors;
  report.current_value = readWatch(s.watched, s.size);
  active = null;
  return report;
});
register('teardown', function () {
  try {
    const s = active;
    if (s) {
      if (s.interval) { clearInterval(s.interval); s.interval = null; }
      unsetAll(s);
      active = null;
    }
    if (gateHookId !== null) { try { Interceptor.detach(gateHookId); } catch (e) {} gateHookId = null; }
    Interceptor.detachAll();
    Interceptor.flush();
    return null;
  } catch (e) { return String(e); }
});
