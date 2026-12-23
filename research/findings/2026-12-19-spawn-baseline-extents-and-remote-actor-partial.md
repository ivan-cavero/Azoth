---
id: finding-2026-12-19-spawn-baseline-extents-and-remote-actor-partial
date: 2026-12-19
title: The spawn baseline extents and two write spans are measured; remote rendering stays blocked
status: current
replaced_by:
evidence: [live, capture, decompile, static-data, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x8]
functions: [0x1407c8d90, 0x1407ec920, 0x1408787b0, 0x140b19050, 0x143e99f40, 0x143eafd10, 0x143ee4d80, 0x146741930, 0x1468798b0, 0x146ba39e0, 0x146c01800, 0x146e0c3c0, 0x146e33ce0, 0x146e3d040, 0x146e5ac20]
cards: [flow.world-entry, flow.world-entry.rung.spawn]
runs: []
source: research/atlas/meanings.md:687-905
---

### The spawn baseline extents and its two write spans

Measured again 2026-12-19 on build `30fe6461`, from the committed bytes:
`research/fixtures/wire/wire-bodies.json` carries wire `0x8` from
`corpus:0x2a_T0x8_R.bin`: 46,407 B total = 3-byte typed header `00 01 08` +
an 11-byte bundle prologue + the 46,393-byte record payload (2-byte `[01 30]`
head + 48 fragments). `0x25_T0x8_R.bin` is **not** the baseline source: its
16-byte datagram preamble leaves `0x0d` at bundle offset 15 where the typed
marker's `0x00` belongs, so no offset gives a body `bundle::decode` accepts;
`0x2a` is the same bundle with an intact marker at offset 0. The byte-only walk
for boundaries remains negative, but the live-measured `off_in_payload` table
pins them.

`scripts/export/export-spawn-fragments.py` derives and checks each fragment's
`header_size` and `payload_length` in `research/derived/spawn-fragments.json`.
Every header is `[prefix-varint key][prefix-varint type_index]` and decodes to
the stored key and type index: 45 headers are 3 B and 3 are 2 B (141 B total);
payload lengths come from the next boundary and sum to 46,250 B, so
141 + 46,250 = 46,391 B of fragments plus the 2-byte record head = 46,393 B.

- **`local_player_uuid`**: fragment 17 (key 9, type 3935
  `PlayerComponentReplicatedState`), **fragment payload offset 33**,
  length 16, type `guid16`: record payload **11,783..11,798** (wire-bodies
  body offsets **11,794..11,809** inclusive). The capture redacted it to zeros;
  it is immediately followed by the prefixed display name
  `0a "Mixed Nuts"` at payload 11,799. The client gate at `0x14683c8d0`
  (`client-functions.json` `local_player_facet_uuid_field`) compares that
  UUID with the character UUID in its local option store, and
  `AZOTH_REPLAY_LOCAL_PLAYER_UUID=character` (`levers.md`,
  `test_local_player_uuid.py`) fills exactly this span and turns the black
  screen into the rendered, possessed world.
- **`actor_id`**: fragment 23 (key 0, type 10 `GdeMetadataReplicatedState`),
  **fragment payload offset 22**, length 16, type `guid16`: record payload
  29,731 (wire-bodies body 29,742), bytes `1a 95 4a bc ... 26 18 e0`,
  preceded by the `00 00 00 02` anchor at record payload 29,727.

**Remote actor, partial (`envelope.state-bundle.remote-actor`, 2026-12-20).**
The redacted replay's `0x8a_T0x8_R.bin` contains record 90, 665 payload bytes.
Its 16 header candidates match distinct key/type pairs in `spawn-fragments.json`
(registry build `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`;
the replay's executable hash is unknown). Key 0/type 10 at payload 432 has
the same 22-byte prefix as the local spawn, followed by `actor_id` at 456..472.
This identifies the actor for the recipient. Key 16/type 11 at 322 has a
108-byte body with a candidate absolute X/Y at payload 374..382. Its group-0
mask differs from the local stream. The other bodies, including the rest of
type 11, remain `envelope.state-bundle.fragment.payload`. The first 665 bytes
of `0xac_T0x8_R.bin` differ only at offsets 333..335 and 373 inside type 11;
297 more bytes follow. The final audio fragment width agrees with the spawn.
Across 22 first-record remote samples (12 distinct actors), group-0 mask
`0x21ff3fafffffff` is constant. Candidate walk for this mask only: after
the mask skip 22 bytes (`remote_prefix`, unsplit), read four triples of
prefix varint, u16, prefix varint, then skip two bytes (`remote_before_xy`).
The result matches the lab position search at +50 (14 samples) or +51 (8).
For record 88, `0x84` to `0xa8`, the second triple's final varint grows by
one byte while the same XY pair moves from +50 to +51. The scan is a
cross-check against a heuristic, not client-side evidence. The generated
local stream codec does not cover this mask. Keep this walk in tests.
**Field `worldPosAbs` at group-0 mask bit 27 (independent second signal):**
the local spawn ALC body (record 1, key 16/type 11 at payload 38310) has group
mask `0x03` and group-0 mask `0x20ff3fae001c03` (bits 0,1,10,11,12,25,26,27,29,31..);
the already-measured spawn X/Y `46 11 fe 91 45 2e 2b b9` sits at its field start
(payload 38332, see `flow.world-entry.rung.spawn.body`) after the bits 0..12
fields. The remote record-90 body has the same bit 27 selected and the candidate
X/Y at body offset 50..57 (`payload 374..382`). Therefore the field is named
`worldPosAbs`, encoded as two big-endian f32 (`x`, `y`) with no z/delta/scale on
the wire; the field is 8 bytes in both fixtures. The 41 bytes before it (including
variable-width bit 11/12 fields, the four slayer triples and the two bytes at
bits 25/26) are opaque under id
`envelope.state-bundle.remote-actor.before-position`; the 50 bytes after it are
opaque under `envelope.state-bundle.remote-actor.after-position`. The other
fourteen record-90 fragments stay `envelope.state-bundle.fragment.payload`. The
remote mask has more selected bits than the local card; a separate remote
codec/fixture template is partial, not a general ALC card. Client-side reader
trace and visible remote rendering remain unverified; this row permits only a
partial, fixture-specific emission with the measured mask and opaque runs, not
a general encoder. Live 1.460 two-client test (2026-12-20,
`.azoth/logs/runs/run-20261220-124242-multiplayer/`): the Rust worldd sends
`ClientAddEntryMsg` (wire 0xa4, 16-byte `actor_id`) when a remote actor first
becomes present to an observer, then record 90 one 4 ms chunk gap later, and
re-registers after a removal; moves send record 90 only. On leaving
AOI/disconnect it sends `ClientRemoveEntryMsg` (wire 0xa8, 16-byte `actor_id`).
With 0xa4 + record 90 the 1.460 client instantiates the remote slice and logs
exactly 26 `Slice: Couldn't get Transform component on the slice!` warnings for
`slices/remoteplayer.dynamicslice` at the remote-enter instant (0 warnings
before the peer arrives) and draws no remote body; A's screen stayed unchanged
when B moved 16.5 units. Before 0xa4 emission was added (attempt 1) record 90
alone drew no remote body; its post-join Game.log was not preserved, so its
warning count is not claimed. Verified OpenSSL peers received 0xa4 + record 90 on
enter, 0xa8 on close, and 0xa4 + record 90 on reconnect
(`verified-conn-and-move.json`, `verified-remove-reconnect.json`). Remote
client rendering therefore remains unverified/blocked on this client build;
no claim of visibility is made. Static evidence for 0xa8: descriptor record function `FUN_1407ec920`
installs vtable `0x147f45d88` whose slot 5 `FUN_1407c8d90` reads 16 raw bytes
with `FUN_1408787b0(..., 0x10)`, matching `ClientAddEntryMsg`'s 16-byte `actor_id`
shape on the same trait. See `everfall-wire/tests/remote_actor.rs` and
`envelope.state-bundle.remote-actor`.

**Remote render-side block, live log 2026-12-20 (`envelope.state-bundle.remote-actor`,
continuation).** On the private 1.460 client (installed build
`30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`, private copy
`97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c`, not stock)
the normal `remoteplayer.dynamicslice` swap for remote actors creates 12 remote
entities of 61 components with plausible X/Y/Z transforms (Z 82-88) alongside
the 126-component local player entities. The 26 `Slice: Couldn't get Transform
component ... remoteplayer.dynamicslice` warnings are empty prefab entities
with 0 components and are not the cause; the entity loop continues. Synthetic
Transforms attached to those empty entities only produce "more than one root"
errors. The 61-component set is a strict subset of the 126-component local
player (Character, PlayerAppearance, SkinnedMeshComponent,
AsyncRenderTransformComponent, Transform `484ae67d`, PlayerPositionTracking,
Interest and others are present; no remote-only component type). Render-side
payloads differ from the visible local player: the remote
`AsyncRenderTransformComponent` client facet (`component+0x80`) is largely
zero (`f+0x48,0x50,0x58,0x60,0x68` = 0; `f+0x30` = 0x64 vs 0 local;
`f+0x78` = 0x3e8 vs 0x3e7; body `+0x130/+0x1d0/+0x1d8` zero vs nonzero local),
`SkinnedMeshComponent` fields `+0x17c` (differs from local `0xc9`), `+0x1b8`
(`0xf`), `+0x1c8/+0x1d0/+0x1e0` zero vs nonzero local, while `+0x178` matches
(`0x3e8`/1000); `PlayerAppearanceComponent` does carry a distinct nonempty
payload per actor. These offsets are raw client-memory observations only; no
field is named or promoted, and they do not establish semantics. Discarded:
the slice Transform warnings; no-swap (removes warnings and loads
`player.dynamicslice` but creates no remote 61-component entities); GDE flags
`+0x15e`/`+0x15d`; injected `0xa4`; duplicating spawn record `0x2a` under slot
95 (crash at fault offset `0x165b917`); record-90 bytes/UUID/slice GUID/subasset;
forcing position in the record; `AsyncRenderTransform` as world position (it
does not contain it); and `SkinnedMeshComponentRenderNode` (not an entity
component on either side). Remote entities are created but not rendered; the
block is client render-side initialization/attachment or portrayal, not more
record-90 bytes. Next lever is a temporal local-vs-remote render-side probe, not
more record-90 bytes. Evidence (outside repo, read-only):
`D:\Dev\Azoth\.azoth\logs\runs\run-20261220-wrapup\summary.md`,
`D:\Dev\Azoth\.azoth\logs\runs\run-20261220-2110-components\` (`components.jsonl`,
`comps-dump.jsonl`, `components.jsonl.txt`),
`D:\Dev\Azoth\.azoth\logs\runs\run-20261220-1500-remote-gde-investigation\summary.md`,
and `D:\Dev\Azoth\.azoth\logs\runs\run-20261220-124242-multiplayer\summary.md`. See
also the correction in `research/docs/state-application.md`.

**Remote visible bodies, live 2026-12-22 (`envelope.state-bundle.remote-actor`,
continuation).** On the same private 1.460 copy (`97f17df3...`; installed stock
`30fe6461...` untouched, EAC Stopped), a two-field runtime shim draws the
already-created remote bodies: `*(u32*)(renderNode + 0x40) |= 0x10` lets the
render node enter the render-list gate `FUN_146ba39e0`, and
`*(u32*)(CCCharInstance + 0xcf0) &= ~0x2000` makes `FUN_146e5ac20` take the
part-drawing branch `FUN_146e33ce0` instead of `FUN_146e3d040`. Raw handles and
offsets for this build: renderNode = `SkinnedMeshComponent + 0x1c0` (ctor
`0x140b19050`), CCCharInstance = `*(renderNode + 0x5c0)` (ctor `0x146e0c3c0`,
vtable `0x1485c2850`). The two-bit differential (run-22) leaves `rn+0x1fb=1`,
`rn+0x277=1`, `helper+0x250=0` redundant; run-23 applies the shim to 11 of 12
remote entities (one E-only control stays out), the renderNode list rises
2005 -> 2016 and screenshots show 3 remote bodies in the street. These offsets,
VAs and bit numbers are raw client-memory observations only; no client field or
wire field is named or promoted.
The real initialization route is still missing: all 12 `remoteplayer` GDEs
return NULL for the `GDE+0x20` listener lookup, while the two `other-8` GDEs
carry a listener (vtable `0x149f78720`, thunk `0x14698e490 -> 0x146741930`)
installed once by `FUN_1468798b0` from metadata-owner/component records (0x70
bytes each) whose descriptor `+0x30` is non-null. `GdeMetadataReplicatedState`
(key 0/type 10, 38 B) for remoteplayer carries only the
`slices/remoteplayer.dynamicslice` slice instance and `actor_id`; the client
creates no metadata records for that slice and the server cannot put the
descriptor list in the 38-byte payload. Borrowing the other-8 context corrupts
the client (P0g) and a hand-forged listener was not tested.
Pose and nameplate remain open: with the shim the remote `helper+0x240` stays at
2 while local advances 353 -> 714, the 43 part matrices stay in bind/T-pose,
part `+0x10` is 0 vs `0x4000` local, helper vectors `+0x2f0/+0x920/+0xd18` stay
null and `rn+0x480` rotation stays identity (position is correct).
`PlayerNameTagComponentClientFacet` is never called (0 calls) and remote record
90 carries no type 100 `PlayerNameTagComponentReplicatedState` (GUID
`1774c5d5-...`); the remote roster is 61 components vs 126 local with 0
remote-only. Remote positions did not move in the static replay. Evidence
(gitignored): `.azoth/logs/runs/run-20261222-render-init-21..27/` summaries
`summary12.md`..`summary15.md`, trace JSONL and `view-after*.png` captures;
probe `reverse/probes/client/frida-remote-render-shim.py` (temporary shim, not
the real route).

**Remote draw matrix, all-12 sampling, run-32 forensic, h240/nameplate statics
(live 2026-12-22, after `4234bff6`; same private copy `97f17df3...`, stock
`30fe6461...` untouched, EAC Stopped).** Continuation of the raw-observation
chain; still no client or wire field named or promoted. The remote body draw
consumes `renderNode+0x480` (3x4 row-major matrix, indices 3/7/11 = X/Y/Z),
not the Transform component: writing index 3 (+X), 7 (+Y) or 11 (+Z) moved the
shim-drawn body on screen, +2.5 in X/Z put it on the roof, and restoring it
returned the body to the street (`view-p0y53b-*`, `view-p0y53-*` captures in
run-53). The Transform component offsets `+0x14c/+0x15c/+0x16c` are resynced by
the game in <50 ms and do not move the draw. A+E after world-visible draws the
body (T-pose, run-53). All-12 sampling in 4 fresh sessions (runs 49/51/52/53):
fe77 and 3c757 always in position A (`[9351.7939,2751.8801,87.4733]` /
`[9345.2646,2781.7849,87.5133]`) with base flags (`rn40=0x902004` /
`0x4090200c`, `cf0=0x2005`, `h240=2/1`, `inList=false`); never native B or
native A/E. Facet `+0x30/+0x78` garbage is intermittent also in A, so it is
not a run-32 signature. A repeated-hooks bug in probes 51/52 crashed
frida-agent; fixed in probe53. Run-32 forensic: fe77 was already drawn in
T-pose in run-32's own frames (view-before 15:39:11, view-after-late
15:39:32) before part1/direct and without A/E, at position B
`[9350.46,2752.1614]` and with camera 156.47 deg that moved it out from behind
the ramp; run-46 replicated probe32 and failed, and the native run-32
condition was not reproduced in 4 fresh sessions. User captures show T-pose +
nameplate, not remote animation; the new blob `7e70` is a T-pose close-up
without nameplate taken after the client closed (not run-32). `helper+0x240`:
static writer candidate `FUN_146c01800` (`*(param_1+0x240)=*(param_2+0x19)`),
no direct callers (virtual/indirect), no runtime VA captured (watchpoint
failed). Nameplate: factory `0x143e99f40` has 0 calls and only an indirect
vtable reference `0x1482d31f0`; `record_fn 0x143ee4d80` in lambda
`0x143eafd10` and thunk `0x143ef26a0`; type 100 absent in record 90/spawn;
layout undecoded; no safe cap=1. Evidence (gitignored):
`.azoth/logs/runs/run-20261222-render-init-53/summary24.md`,
`...-49/summary23.md`, `...-9/forensic-run32.md`.

**Fixture sources for the re-encoded rungs.** `export-wire-bodies.py` now
also extracts `0xa4` (`corpus:0x8_T0xa4_R.bin`), `0x14f`
(`corpus:0x27_T0x14f_R.bin`), `0x18a6` (`corpus:0x38_T0x18a6_R.bin`),
`0x8e6` (`corpus:0x43_T0x8e6_R.bin`), `0x1096`
(`corpus:0x75_T0x1096_R.bin`) and `0x1097` (`corpus:0x76_T0x1097_R.bin`).
All six decode and re-encode byte-for-byte with their existing cards. The
Python render run re-encodes `0xa4` (`MsgClientAddEntry`),
`0x14f` (`MsgTimeSynch0x14f`) and `0x18a6`
(`MsgGridTrackingUpdatePhasing`) from their cards; the fixture holds captured
bodies only as the byte-for-byte verification source, not as raw bytes to send.
