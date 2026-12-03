# Live status

Everfall. Private New World server. Inventory: `research/atlas/meanings.md`.
Command: `python ef.py`. Decision record: `docs/adr/0010-rust-authoritative-python-oracle.md`.

## What exists (checked 2026-12-03)

- **Rust server**, `server/`, four crates: `everfall-wire` (codecs), `everfall-net`
  (DTLS/UDP, binary `everfall-netd`), `everfall-sim` (state and the world clock, no I/O),
  `everfall-world` (dispatcher, ladder, REP). `cargo test`: 165 passed, 0 failed; clippy clean.
- **Python lab** (`python ef.py dev`): gateway, world, Caddy. It replays a capture. It put
  the 1.460 client in the world with a body for 26 min (2026-11-09). It is the oracle we
  compare against, not the game. It gets no new features.
- Client build: 1.460.6033.6024067, private copy `97f17df3…` (= Steam install).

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

## Next

Reliable transport is in (`91871f1e`, measured live: `InGame`, ACKs settle records). What
the client asks for after `InGame` and what keeps it alive is written down in
`research/docs/AFTER-INGAME.md`: 38 request types with names, the per-state timeout and the
`InGame` activity clock (connection vtable `+0xd0`, not yet named).

The step: name vtable `+0xd0` (what activity resets the `InGame` clock), then author time
(`0x1098` -> `0x1096`/`0x1097` from the simulation clock) and the local player's `0x08` stream
from `everfall-sim`. The transport reshape (per-peer sessions, a 20 ms world tick, a
`everfall-worldd` binary) is planned next to it, not mixed into it.

## Next

The server now answers the time sync from its own clock (`38e10005`): the client's
`0x1098` teaches the `TimeComponent` facet id, and `0x1096`/`0x1097` are authored by
`everfall_sim::WorldClock` and resent until acknowledged. Not yet measured live.

The step: run it once against the client and record whether `time reply sent` appears and
whether the `InGame` timeouts change. Then the local player's `0x08` stream from
`everfall-sim`, which is what actually stops the 30 s `InGame` timeout. The transport
reshape (per-peer sessions, a 20 ms tick, `everfall-worldd`) has a written plan in
`docs/plans/worldd-restructure.md` and waits its turn.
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
