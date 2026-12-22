---
id: pending-attribute-spend
title: Serve attribute spending (0x5de)
area: inventory
priority: normal
state: open
blocked_by:
system:
sources: [odd/tasks/1.460-frontier.md:97, research/docs/INTERACTION-DECOMP-PLAN.md:140]
---

Finished when a recorded body is a fixture, and spending a point changes the state the client shows.

## Notes

- 0x5de RequestSpendAttributePoints is typed and called measured, but its live log is gone, so no byte fixture verifies the generated codec. Recapture the 26-byte body and add it to the corpus. State when collected: No wire_id 1502 entry in research/fixtures/wire/wire-bodies.json. (`odd/tasks/1.460-frontier.md:97`)
- The Attribute family has no reply message, so the server must apply the spend to attribute replicated state. State when collected: The world dispatcher references five messages and 0x5de is not among them. (`research/docs/INTERACTION-DECOMP-PLAN.md:140`)
