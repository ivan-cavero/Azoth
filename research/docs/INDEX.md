# Research index

## Start here

- [Method lessons](LESSONS.md) — how to avoid repeating failed experiments.
- [Development loop](DEVELOPMENT-LOOP.md) — choosing and measuring a decisive
  experiment.
- [Four-day progress review](archive/PROGRESS-REVIEW-2026-10-11.md) — commit trajectory,
  why visible connection/movement did not advance, corrected roadmap gates, and
  durable handoff expectations.
- [Decompilation](DECOMPILATION.md) — tools and static analysis workflow.
- [EAC boundary](EAC.md) — rules for official and private client processes.
- [Session 2026-10-07/08](archive/SESSION-2026-10-07.md) — historical overnight run:
  world entry, transport experiments, protocol mapping, and warning inventory.
- [Archived 1.400 documents](../../docs/archive/1.400/README.md) — retired
  docs measured on client build 1.400; history only, not current evidence.

## Protocol and client

- [Private client runbook](PRIVATE-CLIENT-RUNBOOK.md) — the live run against the Rust server.
- [State application](state-application.md) — what has been seen to change in the client.
- [World debugging loop](WORLD-DEBUGGING.md) — attempts with the Python lab.
- [Interaction decompilation plan](INTERACTION-DECOMP-PLAN.md) — entry messages per game system.
- [Decompilation program](DECOMP-PLAN.md) — coverage and order of work.
- [Captured sessions](SESSIONS.md) — the official sessions of 2026-09-06.
- [After InGame](AFTER-INGAME.md) — what the client asks for once in the world, what keeps
  `InGame` alive, and the order of work for an authoritative server.
- [Client contract](CLIENT_CONTRACT.md) — observed HTTP and client data shapes.
- [Capture](CAPTURE.md) — official passive capture procedure.
- [PAK format](PAK-FORMAT.md) — measured archive and asset formats.
- [Account-link modal](ACCOUNT-LINK-MODAL.md) — how the "Enlazar cuenta"
  dialog is built, where its text lives, and the levers to change or disable it.

## Durable data

- `../KNOWLEDGE.md` — findings, runs, cards, systems and pending items. Search them with
  `tools\blood.ps1 records search`.
- `../atlas/` — endpoint models, errors, observed traffic, levers, and confirmed
  client function names.
- `../fixtures/` — redacted inputs suitable for repeatable offline analysis.
- `../sessions/` — raw local session data; ignored by Git.
- `../derived/` — generated catalogs and summaries; local decompilation output
  is ignored. Do not treat a generated pseudocode file as a verified fact.
