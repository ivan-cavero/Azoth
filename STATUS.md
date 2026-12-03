# Live status

Everfall. Private New World server. Inventory: `research/atlas/meanings.md`.
Command: `python ef.py`. Decision record: `docs/adr/0010-rust-authoritative-python-oracle.md`.

## What exists (checked 2026-12-03)

- **Rust server**, `server/`, four crates: `everfall-wire` (codecs), `everfall-net`
  (DTLS/UDP, binary `everfall-netd`), `everfall-sim` (state, no I/O), `everfall-world`
  (dispatcher, ladder, REP emitter). `cargo test`: 150 passed, 0 failed.
- **Python lab** (`python ef.py dev`): gateway, world, Caddy. It replays a capture. It put
  the 1.460 client in the world with a body for 26 min (2026-11-09). It is the oracle we
  compare against, not the game. It gets no new features.
- Client build: 1.460.6033.6024067, private copy `97f17df3…` (= Steam install).

## The blocker: the client ACKs Rust's ladder but never ingests it

Source: `odd/tasks/carrier-inbound.md` L10, evidence `.azoth/logs/ingress-{python,rust}.log`,
`world-python-arm.log`, `netd-rust-arm.log` (2026-11-09).

| | Python world | `everfall-netd` |
| --- | --- | --- |
| Records sent | 3,943 replay + 5,103 resends | 465, zero resends |
| Client app-data ingress `FUN_146AF3310` | 847, rising | **1, frozen** |
| Client ACKs | yes | yes, 457 envelopes `0x6`..`0x1d4` |
| Rung reached | 17 → `InGame` | 15 `WaitingForActorGameConnection` |

Measured: the client receives and Carrier-ACKs our datagrams, but they never reach the
Carrier app-data ingress, so the `0x65c` self-ident never dispatches. The bodies match the
reference byte for byte, so the defect is in the envelope/record context, not a body.

Not yet separated: "Rust's datagrams are shaped wrong" versus "Rust sends too little"
(one state-bundle record vs hundreds; no resends).

## Next

**First post-registration message ingested from Rust (2026-12-03, L13, measured live).**
The reference sends the `0x15d` in the same burst as the `0x3`; Rust waited 300 ms because
it ported the reference's switched-off `POST_V3_ENABLED` path. With the ping sent at once the
client answers it (pong, ch0 `65 c5 0b 2b`), the first message it has ever taken from Rust
after the `0x3`. It still times out in rung 15; Python leaves rung 15 165 ms after the `0x3`.
The token echo (L12) stays: correct, but not the blocker.

Correction (L14): the ingress probe (`FUN_146AF3310`) read 0 for a whole session in which the
client did consume the `0x3` and the ping, so it is not a general ingest counter.

Measured (L15): the L38 handler probe reads `65c=0 setter=0 663=0` against Rust (Python: 1/1/1),
while the same client answers the ping. The cut is between the ping and `0x40a`..`0x663`.

The step: millisecond timestamps in the Python world log, then a time-aligned diff of the pong -> `0x40a` -> `0x65c` stretch against
`.azoth/logs/runs/run-20261203-python-raw/python-stream.jsonl` (Python gates `0x40a` on the
pong and sends `0xa4`, `0x14f`, `0x18a6` between `0x651` and `0x663`; Rust does not).

Still open after that: terrain does not stream (0 `Slice:` lines, gate 6).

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
