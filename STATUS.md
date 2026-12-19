# Live status

Everfall. Private New World server. Inventory: `research/atlas/meanings.md`.
Command: `python ef.py`. Decision record: `docs/adr/0010-rust-authoritative-python-oracle.md`.

## What exists (checked 2026-12-19)

- **Rust server**, `server/`, five crates: `everfall-wire` (codecs), `everfall-net` (DTLS/UDP transport, no `everfall-world` dependency), `everfall-sim` (state and world clock, no I/O), `everfall-world` (dispatcher, ladder, REP emitter, `RepSession`), `everfall-worldd` (binary: per-peer sessions, socket outside OpenSSL, fixed 20 ms tick, `Closed`/`ConnectionReset` isolation). Workspace tests 256 passed, 0 failed (2026-12-19; `everfall-net` lib 8, handshake 4, `everfall-worldd` 23); clippy clean; `test-build-trial.ps1` PASS.
- **Python lab** (`python ef.py dev`): gateway, world, Caddy; replays a capture and put the 1.460 client in the world with a body for 26 min (2026-11-09). Frozen replay documents one run; no expected gameplay values or semantic proof.
- Client build: 1.460.6033.6024067, [distinct installed and runtime hashes](research/atlas/builds.json).

## Milestone, 2026-12-03: the Rust server takes the client into the world

Measured (`odd/tasks/carrier-inbound.md` L16, `.azoth/logs/runs/run-20261203-envelope-ahead/`): against `everfall-netd` the client goes `WaitingForActorGameConnection` -> `WaitingForSpawnPoint` -> `WaitingForPlayerSpawn` -> `InGame` (`OnConnectionSucceed`); `0x65c` and `0x663` run (`65c=1 setter=1 663=1`, as with Python). Three causes, each fixed today:

| Cause | Fix |
| --- | --- |
| `0x3` token was a stub; the reference echoes the client's session uuid | `df6635cc` (correct, not the blocker) |
| ping waited 300 ms, from the reference's switched-off `POST_V3_ENABLED` path | `12e7fe8f` |
| **ACK/data envelope collision**: ACKs echo the client envelope, data reused those numbers | `e84731d0`, `transport.carrier.outbound-envelope` |

## Milestone, 2026-12-19: private trials render UI, take input and move the player

Run F (`.azoth/logs/runs/run-20261219-journal-F/`, `everfall-netd` `E58DC7C4...E856B`, args `9000 <actor> <six ids>`, catalog = six IDs from `wire_id` 1458 in `research/fixtures/wire/wire-bodies.json`): 70-record ladder (`0xa4/0x14f/0x18a6` + sealed 46,407 B spawn `0x08` + stream) seeded six tracked objectives (`Accepted`); client sent three `0x5b2` (two empty, one with six IDs); periodic last chunk 635 B over 852 bursts. A real `Quitar` click on `REGAR LA SEMILLA` at 16:35:13 retained five IDs (missing `c44e4b804e09a0fd`); next 566 bursts ended at 627 B; HUD 5 missions ↔ card `Fijar`. Other five IDs unmapped; `StateReplication`/`Unmarshal`/`ValidationError`/`GetTypeIdForIndex` = 0.

Run A1 (`.azoth/logs/runs/run-20261219-f1e-variants/`): installed build `30fe6461...`, private DTLS-patched copy `97f17df3...` (**not stock**); `everfall-netd` SHA-256 `26D857C6...E445`, args `9000 1a954abc4b3185bfbe37c3d8592618e0` (no catalog), `EVERFALL_INPUT_VERBOSE=1`; clean environment (BG3 closed, foreground `New World`, no XInput contamination). 70-record ladder; periodic stream rotates the four record-1 variants `0x98/0x9a/0x9c/0x9e` at 4 Hz with fresh seq; last chunk 584 B×4 → 587 B (598 in window, 601 in full log) after the client's empty `0x5b2` (`journal: Accepted/Corrected ... retained=[]`); 635/627 B = 0. InGame 20:47:36.472Z, `[GDERenderManager] Init()` 20:47:36.806Z, `Player Name: Mixed Nuts`, Actor `1A954ABC4B3185BFBE37C3D8592618E0`; 0 Unmarshal/ValidationError/GetTypeIdForIndex; one known benign pre-spawn ERROR (`RMIDispatch GridTrackingComponentClientFacet_UpdatePhasing`).
**Observed movement (client-side):** at rest, channel-1 `0x635` goes 94 B → 232 B (marker 89, samples 1) → 311 B (body 283, marker 91, samples 1, x=9341.4336 y=2790.1025) at 20:47:48.056Z, ~11.6 s after InGame, no input. Clean 4.5 s W hold (20:48:58.7–20:49:03.2, focus verified): first numeric change 20:48:58.754Z, first `state=moving` 20:48:59.488Z (`len=409 body=381 marker=101 samples=5 x=9343.0186 y=2786.8442 dx=0.0801 dy=-0.1646`), last moving 20:49:04.157Z, post-W idle `len=351 body=323 marker=91 samples=5` from 20:49:04.191Z. Moving forms 401–409 B (`samples=5`, marker 101) plus 395/385 and braking 351/341; 94 verbose `moving` lines, 0 malformed, yaw/pitch unchanged (`-2.6885/0`). Position `(9341.4336, 2790.1025)` → `(9351.5010, 2769.4297)`: net dx=+10.0674, dy=-20.6728, **22.9939 u**; screenshots show the character walking the street to the "TABLERO DE GUERRA" sign; no bursts outside W. Causal finding: rotating the four variants unlocks 1.460 simulation/movement; with only `0x9e` (F1b/F1c/F1d) the client stayed compact 121 B (121→120 B) and W did not move. Full Python replay was not needed for WASD; A1 sufficed. Limits: private DTLS-patched copy, not stock; movement is client-side until the server validates position authority; `[WARNING] Slice:` stays 0 in log despite rendered town/HUD/player (known `private-run.py` false negative); clean environment required.

**F2 / `everfall-worldd` + live gate (2026-12-19):** S1–S6 committed (`2096f615` socket outside OpenSSL + FIFO inbox; `3139a696` DTLS session per peer; `e7fba843` binary moved to `everfall-worldd`, `time` authorized, `everfall-netd` retired; `0ac855c8` one `RepSession` per peer; `f2938b79` fixed 20 ms `TickSchedule`/overruns/summary; `8d7354bf` per-peer `Milestone::Closed` + `ConnectionReset` as no datagram + fatal write retires peer). Binary `server/target/debug/everfall-worldd.exe` SHA-256 `F8775660D754F24DED8362EDB1979AB49A92DB84C0E6A4AB445B3996A4865EC4`; CLI `everfall-worldd [port] <32-hex actor GUID> <objective ids...>`, env `EVERFALL_NET_PORT`, `EVERFALL_INPUT_VERBOSE=1`. Gate live `.azoth/logs/runs/run-20261219-worldd-gate/`: seed `initial tracked objectives seeded by the server: Accepted`; banner `everfall-worldd listening on 127.0.0.1:9000`; 70-record ladder rotating `0x98/0x9a/0x9c/0x9e`; `Connected (peer 127.0.0.1:27000)` ×1; `registration answered` ×1; `ladder sent` 2370 (last chunk 635 B); journal `retained=[... six IDs]` and `Accepted` `retained=[]`; 0 `Closed`/`fatal`/`panic`/`rep error`/`NOT PARSED`/`ladder error`; `worldd.err` 0 B. Client: `Player Name: Mixed Nuts`, actor `1A954ABC4B3185BFBE37C3D8592618E0`, `WaitingForPlayerSpawn -> InGame`, `player spawn succeeds`, `[GDERenderManager] Init()`, 0 `StateReplication`/`Unmarshal`/`ValidationError`/`GetTypeIdForIndex`; one known pre-spawn `RMIDispatch GridTracking...` ERROR; screenshot shows world/HUD. `private-run.py` still false-negatives (`0 [WARNING] Slice:`; absent in this build despite rendered UI). Limits: `world tick summary` ticks 3000/6000/9000 `overruns=0` but `schedule_overruns=3000/6000/9000` (Windows ~15.6 ms timer granularity; `TickSchedule` has no logical drift, OS granularity open); `world_tick` is a skeleton until F3+; client is private DTLS-patched copy, not stock; forced kill (`Stop-Process`) left worldd resending in-flight without `Closed`/fatal until stopped (no clean `close_notify`).

## Next

F3: position authority in `everfall-sim` — port the movement policy/validator offset/desync `HOLD`/`FREEZE`, fed by decoded `0x635`; `FREEZE` means stop sending record 1; tests pinned to measured figures. Then own spawn/config + stock/world queue. Still unmeasured: **stock** client, independent A/B repetitions (unchanged run), individual ID-to-mission mapping, and direct application of the state stream/fragments (first-write-wins). The trial still replaces only `trackedObjectives` in periodic bundles (entry snapshot fixed); `emit` still refuses count-based corrections. [State application](research/docs/state-application.md) and [meanings](research/atlas/meanings.md) carry the observed chain and open gaps; [plan](docs/plans/worldd-restructure.md).

## Named, 2026-10-26 (kept)

| Wire | Name |
| --- | --- |
| `0x651` | `ReceivePlayerSpawnPointMsg` (no body) |
| `0x18a6` | `GridTrackingComponentClientFacet_UpdatePhasing` (40 B, fields unnamed) |

The type table is one name per wire (3,390 types). The spawn's 48 fragments are 47 `*ReplicatedState` types; position is fragment 36, `ALCReplicatedState`. Fragment boundaries were measured live; the bytes carry no length. Interaction layouts are mostly `partial` (writer and reader agree, no live record); plan: `research/docs/INTERACTION-DECOMP-PLAN.md`.

## Rules for this phase

- Every byte the Rust server sends has a name and an explanation in `meanings.md`. A byte we cannot explain is a bug, even if the client accepts it.
- Never send a datagram because a capture contained it. Replay belongs to the lab.
- Never add a crate or field the atlas does not name. A raw run is an `Opaque` with its id.
- Do not rename the resource Azoth. Do not read `docs/archive/` or `docs/journal/raw/` whole.
