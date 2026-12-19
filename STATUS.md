# Live status

Everfall. Private New World server. Inventory: `research/atlas/meanings.md`.
Command: `python ef.py`. Decision record: `docs/adr/0010-rust-authoritative-python-oracle.md`.

## What exists (checked 2026-12-03)

- **Rust server**, `server/`, four crates: `everfall-wire` (codecs), `everfall-net`
  (DTLS/UDP, binary `everfall-netd`), `everfall-sim` (state and the world clock, no I/O),
  `everfall-world` (dispatcher, ladder, REP). `cargo test`: 172 passed (2026-12-19), 0 failed; clippy clean.
- **Python lab** (`python ef.py dev`): gateway, world, Caddy. It replays a capture. It put
  the 1.460 client in the world with a body for 26 min (2026-11-09). This frozen replay documents one run.
  It provides no expected gameplay values or semantic proof.
- Client build: 1.460.6033.6024067, [distinct installed and runtime hashes](research/atlas/builds.json).

## Milestone, 2026-12-03: the Rust server takes the client into the world

Measured (`odd/tasks/carrier-inbound.md` L16, `.azoth/logs/runs/run-20261203-envelope-ahead/`):
against `everfall-netd` the client goes `WaitingForActorGameConnection` -> `WaitingForSpawnPoint`
-> `WaitingForPlayerSpawn` -> `InGame` (`OnConnectionSucceed`); the `0x65c` and `0x663` handlers
run (`65c=1 setter=1 663=1`, as with Python). Three causes, each named and fixed today:

| Cause | Fix |
| --- | --- |
| `0x3` token was a stub; the reference echoes the client's session uuid | `df6635cc` (correct, not the blocker) |
| ping waited 300 ms, from the reference's switched-off `POST_V3_ENABLED` path | `12e7fe8f` |
| **ACK/data envelope collision**: ACKs echo the client envelope, data reused those numbers | `e84731d0`, `transport.carrier.outbound-envelope` |

## Milestone, 2026-12-19: tracked objectives rendered in a private trial

Measured in `.azoth/logs/runs/run-20261219-journal-F/` against `everfall-netd`
SHA-256 `E58DC7C4BDDECA9AC6F30AE4644B3DEB3210737C641D6E02D214D772B95E856B`
(args `9000 <actor> <six ids>`, catalog = six IDs decoded from `wire_id` 1458 in
`research/fixtures/wire/wire-bodies.json`). Client: installed build
`30fe6461...`, private DTLS-patched copy `97f17df3...` plus launcher world
patches; **not a stock-client proof**. The 70-record ladder (`0xa4/0x14f/0x18a6`
+ sealed 46,407 B spawn `0x08` + stream) seeded six tracked objectives
(`Accepted`); client sent three `0x5b2` (two empty, one with six IDs). Periodic
bundle last chunk 635 B over 852 bursts. A real click on `Quitar` for `REGAR LA
SEMILLA` at 16:35:13 sent `0x5b2` retaining five IDs (missing
`c44e4b804e09a0fd`); next 566 bursts ended at 627 B. Observed chain: server
retained 5 IDs ↔ HUD 5 missions without Regar la semilla ↔ journal card
`Fijar`. Other five IDs not individually mapped (only global count/order and
`c44e4b804e09a0fd = Regar la semilla` by elimination). `StateReplication`/
`Unmarshal`/`ValidationError`/`GetTypeIdForIndex` = 0. Honest limits:
`Slice:` log is still 0 (runner verdict also still says "never started
streaming") although the world UI rendered and accepted input; no commit made.

## Next

Still unmeasured: **stock** client, an independent repetition (with unchanged
run), and individual ID-to-mission mapping. The trial still replaces only
`trackedObjectives` in periodic bundles (entry snapshot fixed); `emit` still
refuses count-based corrections. [State application](research/docs/state-application.md)
and [meanings](research/atlas/meanings.md) carry the observed chain and open
gaps. [Actor checks](server/README.md) are tested in memory only. The transport
reshape (per-peer sessions, 20 ms tick, `everfall-worldd`) waits in
`docs/plans/worldd-restructure.md`.

## Named, 2026-10-26 (kept)

| Wire | Name |
| --- | --- |
| `0x651` | `ReceivePlayerSpawnPointMsg` (no body) |
| `0x18a6` | `GridTrackingComponentClientFacet_UpdatePhasing` (40 B, fields unnamed) |

The type table is one name per wire (3,390 types). The spawn's 48 fragments are 47
`*ReplicatedState` types; position is fragment 36, `ALCReplicatedState`. Fragment
boundaries were measured live; the bytes carry no length.

Interaction layouts are mostly `partial` (writer and reader agree, no live record). Plan:
`research/docs/INTERACTION-DECOMP-PLAN.md`.

## Rules for this phase

- Every byte the Rust server sends has a name and an explanation in `meanings.md`. A byte
  we cannot explain is a bug, even if the client accepts it.
- Never send a datagram because a capture contained it. Replay belongs to the lab.
- Never add a crate or field the atlas does not name. A raw run is an `Opaque` with its id.
- Do not rename the resource Azoth. Do not read `docs/archive/` or `docs/journal/raw/` whole.
