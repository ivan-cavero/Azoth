---
id: pending-attribute-spend
title: Serve attribute spending (0x5de)
area: inventory
priority: later
state: dropped
blocked_by:
system:
sources: [docs/archive/logs/1.460-frontier.md:97, research/docs/INTERACTION-DECOMP-PLAN.md:140, research/findings/2026-10-26-keys-arrive-ui-works.md, research/findings/2026-10-28-0x5de-attribute-spend-layout.md]
---

Finished when a recorded body is a fixture, and spending a point changes the state the client shows.

## Notes

- 0x5de RequestSpendAttributePoints is typed and called measured, but its live log is gone, so no byte fixture verifies the generated codec. Recapture the 26-byte body and add it to the corpus. State when collected: No wire_id 1502 entry in research/fixtures/wire/wire-bodies.json. (`docs/archive/logs/1.460-frontier.md:97`)
- The Attribute family has no reply message, so the server must apply the spend to attribute replicated state. State when collected: The world dispatcher references five messages and 0x5de is not among them. (`research/docs/INTERACTION-DECOMP-PLAN.md:140`)
- Open question from `finding-2026-10-26-keys-arrive-ui-works`: Did the click land on the `+` control? The attribute result is recorded as partial, not measured.
- Open question from `finding-2026-10-26-keys-arrive-ui-works`: Are equipping and attribute spending server-confirmed? The text calls that "the **hypothesis**, not the measurement".
- Open question from `finding-2026-10-28-0x5de-attribute-spend-layout`: Are attribute indices 0, 1, 3 and 4 (Constitution, Focus, Dexterity, Intelligence) proven, or only inferred from the name-table order around measured Strength = 2?

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
