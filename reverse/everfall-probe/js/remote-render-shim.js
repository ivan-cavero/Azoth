
const EXPECTED_PATH = %EXPECTED_PATH%;
const CRITICAL_HEADS = %CRITICAL_HEADS%;
const DRY_RUN = %DRY_RUN%;
const DELAY_MS = %DELAY_MS%;
const MIN_REMOTES = %MIN_REMOTES%;

const SKINNED_GUID = "c99eb110ca744d9583f02fcdd1ff418b";
const ASYNC_COMP_VT = 0x1480414f8;
const CC_CHARINSTANCE_VT = 0x1485c2850;

const mod = Process.findModuleByName('NewWorld.exe');
if (mod === null) {
  send({ ev: 'error', error: 'NewWorld.exe not found' });
} else {
  const base = mod.base;
  const BS = String.fromCharCode(92);
  const normPath = (s) => String(s || '').split(BS).join('/').toLowerCase();
  if (normPath(mod.path) !== normPath(EXPECTED_PATH)) {
    send({ ev: 'error', error: 'module path mismatch', path: String(mod.path || ''), expected: EXPECTED_PATH });
  } else {
    const at = (va) => base.add(va - 0x140000000);
    const startedAt = Date.now();
    const facets = new Map();          // AsyncRender component ptr -> remote facet rec
    const pendingComponents = new Map(); // AsyncRender component ptr -> component ptr (entity/gde not ready yet)
    const gdes = new Map();            // GDE ptr -> { actor }
    const guidByObj = new Map();
    const guidFnByVtable = new Map();
    const patched = new Map();         // entity ptr -> patch record
    const dryReported = new Map();
    const skipLogged = new Map();
    const hookCounts = {};
    let renderCtx = null;
    let renderListPtr = null;
    let lastListKey = null;
    let lastListMs = 0;
    let listChecks = 0;
    let readyWall = 0;
    let readyEmitted = false;
    let lastStatusMs = 0;
    let patchedCount = 0;
    let dryRunCount = 0;
    let skippedCount = 0;
    let pollCount = 0;

    function emit(ev) {
      ev.t = Date.now();
      ev.ms = ev.t - startedAt;
      send(ev);
    }
    function hex(buf) {
      try {
        if (buf === null) return null;
        const u8 = new Uint8Array(buf);
        let s = '';
        for (let i = 0; i < u8.length; i++) s += ('0' + u8[i].toString(16)).slice(-2);
        return s;
      } catch (e) { return null; }
    }
    function rhex(p, n) { try { if (!p || p.isNull()) return null; return hex(p.readByteArray(n)); } catch (e) { return null; } }
    function rptr(p) { try { if (!p || p.isNull()) return null; const q = p.readPointer(); return q.isNull() ? null : q; } catch (e) { return null; } }
    function count(name) { hookCounts[name] = (hookCounts[name] || 0) + 1; }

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
    function classify(entity) {
      // Raw 1.460 roster sizes seen live: local 126, remote 61, other-8 8.
      const c = compCount(entity);
      if (c >= 120) return 'local';
      if (c >= 40) return 'remote';
      if (c > 0) return 'other-' + c;
      return 'unknown';
    }
    function isAsyncComponent(p) {
      try { return !!p && !p.isNull() && p.readPointer().equals(at(ASYNC_COMP_VT)); } catch (e) { return false; }
    }
    function typeGuid(obj) {
      try {
        const key = obj.toString();
        if (guidByObj.has(key)) return guidByObj.get(key);
        let g = null;
        const vtbl = obj.readPointer();
        if (!vtbl.isNull()) {
          const fnp = vtbl.readPointer();
          if (!fnp.isNull()) {
            let fn = guidFnByVtable.get(fnp.toString());
            if (!fn) {
              fn = new NativeFunction(fnp, 'pointer', ['pointer']);
              guidFnByVtable.set(fnp.toString(), fn);
            }
            const tp = fn(obj);
            if (!tp.isNull()) g = rhex(tp, 16);
          }
        }
        if (guidByObj.size < 8000) guidByObj.set(key, g);
        return g;
      } catch (e) { return null; }
    }
    function findComponentByGuid(entity, guid) {
      try {
        if (!entity || entity.isNull()) return null;
        const b = entity.add(0x10).readPointer();
        const e = entity.add(0x18).readPointer();
        if (b.isNull() || e.isNull()) return null;
        const n = e.sub(b).toInt32();
        if (n < 8 || n % 8 !== 0 || n > (1 << 20)) return null;
        const count = n / 8;
        for (let i = 0; i < count; i++) {
          const comp = b.add(i * 8).readPointer();
          if (comp.isNull()) continue;
          if (typeGuid(comp) === guid) return comp;
        }
      } catch (e) {}
      return null;
    }
    function actorOfGde(gde) {
      try {
        if (!gde || gde.isNull()) return null;
        return rhex(gde.add(0x78), 16);
      } catch (e) { return null; }
    }
    function ensureRemote(component, source) {
      try {
        const c = ptr(component);
        const gde = rptr(c.add(0x60));
        const entity = rptr(c.add(0x08));
        if (!entity) return;
        const role = classify(entity);
        const gdeKey = gde ? gde.toString() : null;
        let actor = gde ? (actorOfGde(gde) || null) : null;
        if (gdeKey) {
          const prev = gdes.get(gdeKey);
          if (prev && prev.actor) actor = prev.actor;
          else gdes.set(gdeKey, { actor: actor });
        }
        if (role !== 'remote') return;
        const key = c.toString();
        if (facets.has(key)) return;
        const rec = {
          component: key, entity: entity.toString(), gde: gdeKey, actor: actor, role: 'remote',
          comps: compCount(entity), source: source, firstSeenMs: Date.now() - startedAt,
          comp: null, rn: null, helper: null,
        };
        facets.set(key, rec);
        emit({ ev: 'facet_seen', source: source, component: key, entity: rec.entity, gde: gdeKey, actor: actor, comps: rec.comps, ms: rec.firstSeenMs });
      } catch (e) { emit({ ev: 'hook-error', name: 'ensureRemote', error: String(e) }); }
    }
    function resolveRemote(rec) {
      if (rec.rn && rec.helper) return true;
      try {
        const ent = ptr(rec.entity);
        const comp = findComponentByGuid(ent, SKINNED_GUID);
        if (!comp) return false;
        const rn = comp.add(0x1c0);
        const helper = rptr(rn.add(0x5c0));
        if (!helper) return false;
        rec.comp = comp.toString();
        rec.rn = rn.toString();
        rec.helper = helper.toString();
        emit({ ev: 'remote_handles', actor: rec.actor, entity: rec.entity, comp: rec.comp, rn: rec.rn, helper: rec.helper, ms: Date.now() - startedAt });
        return true;
      } catch (e) { return false; }
    }
    function drainPending(source) {
      for (const [k, c] of Array.from(pendingComponents.entries())) {
        try {
          if (facets.has(k)) { pendingComponents.delete(k); continue; }
          const entity = rptr(c.add(0x08));
          if (!entity) continue;
          const role = classify(entity);
          if (role === 'remote') {
            ensureRemote(c, source);
            if (facets.has(k)) pendingComponents.delete(k);
          } else if (role !== 'unknown') {
            pendingComponents.delete(k);
          }
        } catch (e) {}
      }
    }
    function readyRemoteCount() {
      let n = 0;
      for (const rec of facets.values()) if (rec.role !== 'local' && rec.rn && rec.helper) n++;
      return n;
    }
    function applyShim() {
      try {
        let changed = false;
        const now = Date.now();
        for (const rec of facets.values()) {
          if (!rec.rn || !rec.helper) continue;
          const key = rec.entity;
          if (DRY_RUN) {
            if (dryReported.has(key)) continue;
            dryReported.set(key, true);
            const rn = ptr(rec.rn), helper = ptr(rec.helper);
            emit({
              ev: 'shim_dry_run', actor: rec.actor, entity: rec.entity, rn: rec.rn, helper: rec.helper,
              f40_before: '0x' + rn.add(0x40).readU32().toString(16),
              cf0_before: '0x' + helper.add(0xcf0).readU32().toString(16),
              plan: ['rn+0x40 |= 0x10', 'helper+0xcf0 &= ~0x2000'], ms: now - startedAt,
            });
            dryRunCount++; changed = true;
            continue;
          }
          if (patched.has(key)) continue;
          const rn = ptr(rec.rn), helper = ptr(rec.helper);
          const hvt = rptr(helper);
          if (!hvt || !hvt.equals(at(CC_CHARINSTANCE_VT))) {
            if (!skipLogged.has(key)) {
              skipLogged.set(key, true);
              skippedCount++;
              emit({ ev: 'shim_skip', actor: rec.actor, entity: rec.entity, helper: rec.helper, reason: 'helper vtable mismatch', vtable: hvt ? hvt.toString() : null });
            }
            continue;
          }
          const f40b = rn.add(0x40).readU32();
          const cf0b = helper.add(0xcf0).readU32();
          const f40a = (f40b | 0x10) >>> 0;
          const cf0a = (cf0b & ~0x2000) >>> 0;
          rn.add(0x40).writeU32(f40a);
          helper.add(0xcf0).writeU32(cf0a);
          const rec2 = { actor: rec.actor, rn: rec.rn, helper: rec.helper, ms: now - startedAt };
          patched.set(key, rec2);
          patchedCount++;
          changed = true;
          emit({
            ev: 'shim_patch', actor: rec.actor, entity: rec.entity, comp: rec.comp, rn: rec.rn, helper: rec.helper,
            f40_before: '0x' + f40b.toString(16), f40_after: '0x' + rn.add(0x40).readU32().toString(16),
            cf0_before: '0x' + cf0b.toString(16), cf0_after: '0x' + helper.add(0xcf0).readU32().toString(16),
            ms: now - startedAt,
          });
        }
        if (changed && renderCtx) scanList(DRY_RUN ? 'dry_run' : 'after_patch', true);
      } catch (e) { emit({ ev: 'shim_error', error: String(e) }); }
    }
    function scanList(label, force) {
      if (!renderCtx || renderCtx.isNull()) return;
      try {
        const ctx = renderCtx;
        const lp = rptr(ctx.add(0x10cd0));
        if (!lp) return;
        const cnt = ctx.add(0x10cd8).readU32();
        const cap = ctx.add(0x10cdc).readU32();
        if (cnt <= 0 || cnt >= 4000) return;
        const rnSet = new Set();
        for (const rec of facets.values()) if (rec.rn) rnSet.add(rec.rn);
        let patchedInList = 0;
        for (let i = 0; i < cnt; i++) {
          const p = rptr(lp.add(i * 8));
          if (!p) continue;
          if (rnSet.has(p.toString())) patchedInList++;
        }
        const key = [cnt, cap, patchedInList, rnSet.size].join('|');
        if (!force && key === lastListKey) return;
        lastListKey = key;
        emit({ ev: 'render_list', label: label, listPtr: lp.toString(), count: cnt, capacity: cap, trackedRns: rnSet.size, trackedInList: patchedInList, ms: Date.now() - startedAt });
      } catch (e) { emit({ ev: 'render_list_error', error: String(e) }); }
    }
    function checkedHook(va, name, handler) {
      const addr = at(va);
      const exp = CRITICAL_HEADS[String(va)];
      const got = rhex(addr, 8);
      if (exp && got && !got.startsWith(exp)) {
        emit({ ev: 'va-mismatch', name: name, va: '0x' + va.toString(16), got: got, expected: exp });
        return false;
      }
      try {
        Interceptor.attach(addr, handler);
        hookCounts[name] = 0;
        return true;
      } catch (e) {
        emit({ ev: 'hook-error', name: name, va: '0x' + va.toString(16), error: String(e) });
        return false;
      }
    }

    checkedHook(0x14167c3a0, 'gde_instantiate', {
      onEnter(args) {
        count('gde_instantiate');
        try {
          const g = args[0];
          const actor = actorOfGde(g);
          if (actor) gdes.set(g.toString(), { actor: actor });
        } catch (e) {}
      },
    });
    checkedHook(0x14167c760, 'gde_attach', {
      onEnter(args) {
        count('gde_attach');
        try {
          const c = args[0];
          if (!isAsyncComponent(c)) return;
          pendingComponents.set(c.toString(), c);
          ensureRemote(c, 'gde_attach');
        } catch (e) {}
      },
    });
    checkedHook(0x146ba39e0, 'render_gate_146ba39e0', {
      onEnter(args) {
        try {
          const ctx = args[0];
          if (!ctx || ctx.isNull()) return;
          const lp = rptr(ctx.add(0x10cd0));
          if (!lp) return;
          const cnt = ctx.add(0x10cd8).readU32();
          if (cnt > 0 && cnt < 4000) {
            if (!renderCtx) {
              renderCtx = ctx;
              renderListPtr = lp.toString();
              emit({ ev: 'render_ctx', ctx: ctx.toString(), listPtr: renderListPtr, count: cnt, capacity: ctx.add(0x10cdc).readU32(), ms: Date.now() - startedAt });
            }
          }
        } catch (e) {}
      },
    });

    // Main-thread scheduler: only place where render fields are written.
    checkedHook(0x14486e6f0, 'scheduler_14486e6f0', {
      onEnter(args) { count('scheduler_14486e6f0'); },
      onLeave(ret) {
        try {
          const now = Date.now();
          const ready = readyRemoteCount();
          if (!readyEmitted && ready >= MIN_REMOTES) {
            readyEmitted = true;
            readyWall = now;
            emit({ ev: 'remote_ready', ready: ready, remoteFacets: facets.size, minRemotes: MIN_REMOTES, delayMs: DELAY_MS, dryRun: DRY_RUN, ms: now - startedAt });
          }
          if (readyEmitted && now - readyWall >= DELAY_MS) applyShim();
        } catch (e) { emit({ ev: 'shim_error', where: 'scheduler', error: String(e) }); }
      },
    });

    setInterval(function () {
      pollCount++;
      try {
        const now = Date.now();
        drainPending('poll');
        let remoteFacets = 0;
        for (const rec of facets.values()) {
          remoteFacets++;
          if (rec.gde) {
            const g = gdes.get(rec.gde);
            if (g && g.actor && !rec.actor) rec.actor = g.actor;
          }
          resolveRemote(rec);
        }
        if (remoteFacets > 0 && renderCtx && (now - lastListMs) >= 1500 && listChecks < 30) {
          lastListMs = now;
          const before = lastListKey;
          scanList('poll', false);
          if (lastListKey !== before) listChecks++;
        }
        if (now - lastStatusMs >= 5000) {
          lastStatusMs = now;
          emit({
            ev: 'shim_status', poll: pollCount, remoteFacets: remoteFacets,
            ready: readyRemoteCount(), patched: patchedCount, dryRun: dryRunCount, skipped: skippedCount,
            readyEmitted: readyEmitted, listCount: renderCtx ? (function () { try { return renderCtx.add(0x10cd8).readU32(); } catch (e) { return null; } })() : null,
            hookCounts: hookCounts,
          });
        }
      } catch (e) { emit({ ev: 'poll-error', error: String(e) }); }
    }, 200);

    register('teardown', function () { try { Interceptor.detachAll(); Interceptor.flush(); return true; } catch (e) { return String(e); } });
    emit({ ev: 'ready', base: base.toString(16), path: String(mod.path || ''), dry_run: DRY_RUN, delay_ms: DELAY_MS, min_remotes: MIN_REMOTES });
  }
}
