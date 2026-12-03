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

**Offline diff done (2026-12-03, `odd/tasks/carrier-inbound.md` L11).** Framing and the
post-V3 payloads are byte-identical to what the client ingested from Python. The one content
difference is in the only message the client ingests from Rust, the `0x3` response, field f3:
Python echoes the client's own `session_uuid` (32 hex chars from its V3 request), Rust sends
the stub `AZOTH-stub-session-token-32bytes`. Inferred, not measured: the stub keeps the client
from binding the actor connection.

The step: name the V3 request's session id in `meanings.md` (wire `0x13`), decode it in
`everfall-wire`, echo it in f3, then one live run with the ingress probe. Ingress rising and
`0x65c` dispatching confirms it; otherwise the next suspect is volume (105 messages vs 6).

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
