---
id: finding-2026-12-24-render-visibility-handlers
date: 2026-12-24
title: The remote render bits are written by SkinnedMeshComponent visibility handlers, separate from the GDE metadata listener route
status: corrected
replaced_by:
evidence: [decompile, live, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033, 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: []
functions: [0x140d59030, 0x140d5a0f0, 0x140bbabd0, 0x140bba960, 0x140cd2f30, 0x1409e08c0, 0x1409f7fc0, 0x14485ea40, 0x14485c4d0, 0x14485c420, 0x1448659e0, 0x1448560f0, 0x140d57250, 0x146e5e740, 0x146e0c3c0, 0x1468798b0]
cards: [flow.presence]
runs: [run-20261224-render-route-b, run-20261224-two-actors-default]
source:
---

## What the two bits are

Build addresses are from stock `D:/Games/New World/Bin64/NewWorld.exe`, SHA-256
`30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`; the live run
used the private copy `97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c`
with the same addresses. `renderNode` is the `SkinnedMeshComponentRenderNode` embedded
at `SkinnedMeshComponent+0x1c0` (ctors `0x140b18e80` / `0x140b19050`), and
`CCCharInstance` is `*(renderNode+0x5c0)`.

### Measured static: setters that belong to showing/hiding the character

1. **`0x140d59030` — `vtable_147f677a8::slot_3` (handler on the subobject at
   SkinnedMeshComponent+0xf8), rank 1: the show/hide setter.** Its `rcx` is the
   subobject, so its inner renderNode is `rcx+0xc8` (`rbx` after 0x140d5903c).
   With `dl = 1` it sets `renderNode+0x277 = 1` and `renderNode+0x40 |= 0x10`;
   with `dl = 0` it clears both. Exact instructions: `0x140d59036` compares
   `[rcx+0x33f]` (rn+0x277) with `dl`; `0x140d59050` writes `[rbx+0x277], dl`;
   `0x140d59056/5a/67/6b` compute `(rcx & ~0x10) | (dl ? 0x10 : 0)` and store
   `[rbx+0x40]`. It then registers/unregisters the node with the renderer
   (`g_14a7bb460` vtable +0x130/+0x378) and calls `0x140bbabd0` to recompute the flags.
2. **`0x140bbabd0` — SkinnedMeshComponentRenderNode flag recompute, rank 2 (same
   path).** It rebuilds the whole qword at `renderNode+0x40` from bytes
   `+0x1f8..+0x277`; at `0x140bbacee` it ORs `0x10`, at `0x140bbacf2` it masks
   `~0x10`, tests byte `+0x277` at `0x140bbacf6`, and stores at `0x140bbad89`.
   Callers: `0x140d59030` (slot 3 above), `0x140d54c80` (slot 47, rn+0x1fb),
   `0x140d54dc0` (slot 48, rn+0x1fc), `0x140d5be90` (slot 13, rn+0x1f8),
   `0x140c995b0` (slot 17, rn+0x1fa), `0x140c997e0` (rn+0x1f9), and
   `0x140cd2f30` (slot 7 update). Only `0x140d59030` writes rn+0x277, so it is
   the origin of bit 0x10; `0x140bbabd0` mirrors it.
3. **`0x140d5a0f0` — `vtable_147f677a8::slot_2` (same subobject), rank 1 for
   `CCCharInstance+0xcf0`.** `[rcx+0x688]` is the helper (`rn+0x5c0`). With
   `dl = 1` it calls the helper getter (vtable +0x158), executes `btr eax,13`
   at `0x140d5a117` (clears 0x2000) and calls the setter vtable +0x150; with
   `dl = 0` it executes `bts eax,13` at `0x140d5a123` (sets 0x2000) and calls
   the same setter. The setter is **`0x146e5e740`** (`mov [rcx+0xcf0],edx; ret`),
   the only writer of bit 0x2000. The constructor `0x146e0c3c0` initializes
   `[rbx+0xcf0]=1` at `0x146e0c681`; `0x140cd2f30` uses the same setter at
   `0x140cd36f1` to OR in 0x4 for both local and remote.
4. **Other writers that are not this renderNode (rank excluded).**
   `0x140bba960` (a sibling flag recompute class with byte +0x231 instead of
   +0x277, called from `0x140d590f0` / wrapper methods) sets the same bit layout on
   another render object, not the player SkinnedMeshComponentRenderNode.
   `0x140d54c80`, `0x140d54dc0`, `0x140d5be90`, `0x140c995b0` write the other
   renderNode bytes +0x1f8..+0x1fc, never bit 0x10 directly. `0x146c15380`
   (`or [rdi+0x40],0x10000010` at 0x146c1541d), `0x146c5c020` (0x146c5c34a),
   `0x146ce3ec0` (0x146ce3fda), `0x146954ae2` (0x146954bba) and the RnR
   `0x1410f5ba0`/`0x1411198f0`/`0x14111fb20` (OR/AND 0x18 at +0x40) operate on
   unrelated classes; in run-22 the first four were hooked live and never touched a
   client renderNode.

## Condition and why remote bodies miss it

**Measured live (run-22 trace in the corpus; this run's call-rate):** slot 2 is called
through the event dispatched at the end of `0x140cd2f30` (`vtable_147f672a0::slot_7`),
for the local player with **bool 1** (cf0 0x5 -> 0x5) and for remote bodies with
**bool 0** (cf0 0x5 -> 0x2005); the same function runs for both. On client B in
world, `efm probe call-rate` over 8 s measured **0 calls/s** for
`0x140d59030`, `0x140d5a0f0`, `0x140cd2f30`, `0x140bbabd0`,
`0x1409e08c0`, `0x14485ea40`, `0x1448659e0` and `0x1448560f0`, while the
render gate `0x146ba39e0` ran 300.5/s, the raw setter `0x146e5e740` 680/s
(per-frame 0x4000/0x5 toggles) and the frame counter 20/s. So these setters are
event-driven, not per-frame; steady state has no further bit 0x10 or bit 0x2000
decision.

**Inferred from the static chain:** the bool is computed by the controller-side
handler `0x14485ea40` (`vtable_148388920::slot_1`), reached from the event
dispatcher `0x1409e08c0` -> `0x1448659e0` -> `0x1448560f0` -> `0x1409f7fc0` ->
slot 2/slot 3. `0x14485ea40` does not trust a boolean from the renderNode payload:
it evaluates `0x14485c4d0` / `0x14485c420` and the object found from the payload
IDs (the payload is the 0x39-byte snapshot at renderNode+0x550, supplied to the
event at `0x140cd37d0`; its first two qwords are IDs — local value read live at rn+0x550/558:
`0xb25852ca62b40dff` / `0x8782ba4c999653a7`). For local the lookup yields a live
controller/character and the bool is 1; for a remote renderNode the payload refers
to the remote entity and the same lookup returns 0, so slot 2 sets 0x2000 and slot 3
never publishes rn+0x277=1 / bit 0x10. The exact condition inside `0x14485c4d0`
was not decoded to a named game concept.

**Inferred: separate from the GDE metadata route.** `FUN_1468798b0` installs the
GDE+0x20 listener vtable `0x149f78720` from 0x70-byte metadata records; none of
the setter/recompute/handler functions above reference that listener, and its
remoteplayer callback count was 0 in run-22. The metadata listener may still be
what activates the remote component upstream, but the bit setters themselves are
`SkinnedMeshComponent`/`SkinnedMeshComponentRenderNode` visibility handlers called
by the controller event chain, a separate mechanism from the metadata-owner record
path. The slot 7 (`0x140d57250`) state copy into renderNode+0x550 is also on the
component side, not GDE metadata.

## Server side

No named wire or replicated state currently in the repository writes
`renderNode+0x277`, `renderNode+0x40 bit 0x10`, or `CCCharInstance+0xcf0 bit
0x2000`; they are client-side render/controller state. The 14 untyped fragments of
record 90 and the missing GDE metadata descriptor remain the only candidate
sources; none is named, so the server cannot yet satisfy the condition with a named
state. `StealthInvisibilityComponentReplicatedState` is the only named state in
the client table related to character visibility and was not tied to this bool.

## Not tested / limits

- Slot 3 (`0x140d59030`) was not captured live; its caller and boolean were not
  proven at runtime. Its write to rn+0x277/bit 0x10 and its shared vtable with slot 2
  are decompiled facts.
- No remote entity existed in the current server session (both peers had
  `session actor=(none)`), so remote watch-write/call-rate was not measured live
  and `0x14485ea40` was not observed returning 0 in this run.
- The stock client was not run; all live probes used the private copy, address
  check against the stock build only.
- The exact actor/player lookup in `0x14485c4d0` and the source type of the
  renderNode+0x550 snapshot were not decoded.

## Correction

The inference that the bool comes from a lookup of the IDs in `renderNode+0x550` is wrong.
Read again in the pseudocode on 2026-12-24 (static, not measured live):

- `0x14485ea40` belongs to `ActionListComponentClientFacet` (constructor `0x14482c2b0`; slot 1 of
  its main vtable returns that name). It uses no ID from the render node.
- It decides, in order: the override byte C+0x1cd3 (1 hide, 2 show); `0x14485c4d0` true shows;
  `0x14485c420` true hides; then the objects behind the owner's interface at +0x98, slots
  +0x180 and +0x88. Those objects are not named yet.
- `0x144865e40` is the same decision, asked again by `0x1448728e0`, which shows or hides the body
  when the answer differs from C+0x360.
- The handler of the incoming `ALCReplicatedState` (`0x14485b680`) calls `0x14485bba0`, which hides
  the body once when `0x14485c4d0` is false.

Which step is false for a remote body is not measured.
