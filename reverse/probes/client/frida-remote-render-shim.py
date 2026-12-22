#!/usr/bin/env python3
"""Temporary render-visibility shim for remote actors (private 1.460 copy only).

WHAT THIS DOES
  Applies two raw client-field writes, once per remote entity, so the 1.460
  renderer draws the already-created remote bodies:
    1. *(u32*)(renderNode + 0x40) |= 0x10
    2. *(u32*)(CCCharInstance + 0xcf0) &= ~0x2000
  where renderNode = SkinnedMeshComponent + 0x1c0 and
  CCCharInstance = *(renderNode + 0x5c0).

WHAT THIS IS NOT
  This is a temporary runtime shim, NOT the real remoteplayer activation route.
  It does not add pose/animation, nameplates or movement. The real route is
  missing the GDE+0x20 listener metadata descriptor (+0x30) for the
  remoteplayer slice. Offsets and VAs are raw 1.460 observations with no
  promoted field meaning.

SAFETY
  Private copy only (SHA-256 97f17df3..., installed stock 30fe6461... untouched);
  EAC must be STOPPED and no EasyAntiCheat process may be present. Runtime only,
  no disk changes. Hot hooks: the client is deliberately killed on shutdown.
  --dry-run only reads and reports the planned writes.

USAGE
  python reverse/probes/client/frida-remote-render-shim.py --dry-run
  python reverse/probes/client/frida-remote-render-shim.py --min-remotes 12 --timeout 180
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import subprocess
import time
from pathlib import Path

import frida

from _paths import REPO_ROOT, require_build, safe_shutdown

PROBE_BUILD_SHA256 = "97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c"
STOCK_BUILD_SHA256 = "30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033"
DEFAULT_OUT = REPO_ROOT / ".azoth" / "logs" / "runs" / "run-remote-render-shim" / "shim.jsonl"

CRITICAL_HEADS = {
    0x14167c3a0: "48895c240848896c",
    0x14167c760: "48895c241048896c",
    0x14486e6f0: "40534883ec70488b",
}

JS = r"""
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
    try {
      Interceptor.attach(at(0x146ba39e0), {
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
      hookCounts['render_gate_146ba39e0'] = 0;
    } catch (e) { emit({ ev: 'hook-error', name: 'render_gate_146ba39e0', error: String(e) }); }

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

    rpc.exports = {
      teardown() { try { Interceptor.detachAll(); return true; } catch (e) { return String(e); } },
    };
    emit({ ev: 'ready', base: base.toString(16), path: String(mod.path || ''), dry_run: DRY_RUN, delay_ms: DELAY_MS, min_remotes: MIN_REMOTES });
  }
}
"""


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


def private_exe_path() -> Path:
    pointer = REPO_ROOT / ".azoth" / "private-install.json"
    root = None
    if pointer.is_file():
        try:
            data = json.loads(pointer.read_text(encoding="utf-8"))
            if isinstance(data, dict) and data.get("root"):
                root = Path(str(data["root"]))
        except Exception:
            root = None
    if root is None:
        root = REPO_ROOT / "private-client"
    return root / "runtime" / "Bin64" / "NewWorld.exe"


def eac_is_stopped() -> bool:
    try:
        out = subprocess.run(["sc.exe", "query", "EasyAntiCheat_EOS"], capture_output=True, text=True, timeout=15, check=False)
        return "STOPPED" in (out.stdout or "").upper()
    except Exception:
        return False


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--wait", type=int, default=180)
    ap.add_argument("--timeout", type=int, default=120)
    ap.add_argument("--delay-ms", type=int, default=5000)
    ap.add_argument("--min-remotes", type=int, default=1)
    ap.add_argument("--dry-run", action="store_true", help="read and report planned writes without writing")
    ap.add_argument("--out", default=os.environ.get("AZOTH_SHIM_OUT") or str(DEFAULT_OUT))
    ap.add_argument("--poll", type=float, default=1.0)
    ap.add_argument("--attach-delay", type=float, default=0.0)
    args = ap.parse_args()

    out_path = Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    require_build(PROBE_BUILD_SHA256, "frida-remote-render-shim")
    private_exe = private_exe_path()
    if not private_exe.is_file():
        print(f"[shim] FAIL: private exe not found: {private_exe}", flush=True)
        return 1
    actual = sha256_file(private_exe)
    if actual != PROBE_BUILD_SHA256:
        print(f"[shim] FAIL: private exe hash mismatch expected={PROBE_BUILD_SHA256} actual={actual} path={private_exe}", flush=True)
        return 1
    if not eac_is_stopped():
        print("[shim] FAIL: EasyAntiCheat_EOS is not STOPPED; refusing to attach", flush=True)
        return 1
    device = frida.get_local_device()
    for proc in device.enumerate_processes():
        low = (proc.name or "").lower()
        if "easyanticheat" in low or "easy anti-cheat" in low or low.startswith("eac_"):
            print(f"[shim] FAIL: EAC process present ({proc.name}); refusing to attach", flush=True)
            return 1

    def find_pids():
        return [p.pid for p in device.enumerate_processes() if (p.name or "").lower() == "newworld.exe"]

    deadline = time.time() + args.wait
    pids = find_pids()
    while not pids and time.time() < deadline:
        time.sleep(0.3)
        pids = find_pids()
    if not pids:
        print("[shim] no NewWorld.exe before --wait expired", flush=True)
        return 1
    if len(pids) > 1:
        print(f"[shim] FAIL: multiple NewWorld.exe {pids}", flush=True)
        return 1
    if args.attach_delay > 0:
        time.sleep(args.attach_delay)
    pid = pids[0]
    if pid not in find_pids():
        print("[shim] NewWorld.exe exited before attach", flush=True)
        return 1
    session = device.attach(pid)
    src = (
        JS.replace("%EXPECTED_PATH%", json.dumps(str(private_exe)))
        .replace("%CRITICAL_HEADS%", json.dumps({str(k): v for k, v in CRITICAL_HEADS.items()}))
        .replace("%DRY_RUN%", "true" if args.dry_run else "false")
        .replace("%DELAY_MS%", str(int(args.delay_ms)))
        .replace("%MIN_REMOTES%", str(int(args.min_remotes)))
    )
    script = session.create_script(src)
    fh = out_path.open("a", encoding="utf-8")
    counters = {"events": 0, "facets": 0, "patches": 0, "dry_runs": 0, "skipped": 0, "list_count": None}

    def on_message(message, _data):
        if message.get("type") != "send":
            err = {"ev": "script-error", "t": int(time.time() * 1000), "error": str(message)[:700]}
            fh.write(json.dumps(err, ensure_ascii=False) + "\n")
            fh.flush()
            print(f"[shim] script error: {str(message)[:700]}", flush=True)
            return
        p = message.get("payload")
        if not isinstance(p, dict):
            return
        counters["events"] += 1
        p.setdefault("recv_ms", int(time.time() * 1000))
        fh.write(json.dumps(p, ensure_ascii=False) + "\n")
        fh.flush()
        ev = p.get("ev")
        if ev == "facet_seen":
            counters["facets"] += 1
        elif ev == "shim_patch":
            counters["patches"] += 1
        elif ev == "shim_dry_run":
            counters["dry_runs"] += 1
        elif ev == "shim_skip":
            counters["skipped"] += 1
        elif ev == "render_list":
            counters["list_count"] = p.get("count")
        if ev in ("ready", "error", "va-mismatch", "hook-error", "remote_handles", "remote_ready", "shim_patch", "shim_dry_run", "shim_skip", "render_ctx", "render_list", "shim_error"):
            print(f"[shim] {ev}: {json.dumps(p, ensure_ascii=False)[:900]}", flush=True)
        elif ev == "shim_status":
            print(
                f"[shim] status remotes={p.get('remoteFacets')} ready={p.get('ready')} "
                f"patched={p.get('patched')} dry_run={p.get('dryRun')} skipped={p.get('skipped')} list={p.get('listCount')}",
                flush=True,
            )

    script.on("message", on_message)
    script.load()
    print(f"[shim] attached pid={pid} exe={private_exe} dry_run={args.dry_run} out={out_path}", flush=True)
    end = time.time() + args.timeout
    try:
        while time.time() < end:
            if session.is_detached:
                break
            time.sleep(args.poll)
    except KeyboardInterrupt:
        pass
    finally:
        try:
            if not session.is_detached:
                try:
                    script.exports_sync.teardown()
                except Exception:
                    pass
                safe_shutdown(session, script, kill=True, device=device)
        except Exception as exc:
            print(f"[shim] shutdown error: {exc}", flush=True)
        fh.close()
        print(f"[shim] summary: events={counters['events']} facets={counters['facets']} patches={counters['patches']} dry_runs={counters['dry_runs']} skipped={counters['skipped']} list_count={counters['list_count']}", flush=True)
        print("[shim] detached", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
