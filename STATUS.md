# Live status

Everfall. Private New World server. Inventory: `research/atlas/meanings.md`.
Command: `python ef.py`. Decision record: `docs/adr/0010-rust-authoritative-python-oracle.md`.

## What exists (checked 2026-12-03)

- **Rust server**, `server/`, four crates: `everfall-wire` (codecs), `everfall-net`
  (DTLS/UDP, binary `everfall-netd`), `everfall-sim` (state and the world clock, no I/O),
  `everfall-world` (dispatcher, ladder, REP). `cargo test`: 162 passed, 0 failed; clippy clean.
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

The local player's `0x08` stream is now authored in Rust and its tests are green: after the
post-registration plan drains, `RepSession` re-emits the same typed bundle (record 1, nine
typed fragments) every 250 ms, chunked at the measured 1100-byte cut, with only the
replication counter re-encoded as a prefix varint. 162 tests pass and clippy is clean, but
**its effect on the client is not measured**: nothing has been run live since the stream
landed.

The next step is therefore one measured session: does the client pass `Slice:` = 0, and does
it send `0x1098`? If it does, the time reply (`38e10005`) finally gets exercised. Everything
else (the world stream of other entities, the `InGame` watchdog) stays behind that result.

The transport reshape (per-peer sessions, a 20 ms tick, `everfall-worldd`) has a written plan
in `docs/plans/worldd-restructure.md` and waits its turn.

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
