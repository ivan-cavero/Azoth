---
id: pending-request-families
title: Handle more of the requests we already decode
area: server-core
priority: normal
state: open
blocked_by:
system:
sources: [docs/archive/logs/1.460-frontier.md:63]
---

Finished when every decoded request reaches a rule or is refused for a stated reason.

## Notes

- T22: extend everfall-world dispatcher with further decoded C2S families, naming the fields each simulation rule needs. For example 0x5de RequestSpendAttributePoints has a generated codec but no dispatch arm. State when collected: dispatcher.rs maps only five families: tracked objectives, auto-pinning, equip item, open UI screen, territory unlock; everything else returns UnsupportedWireId. (`docs/archive/logs/1.460-frontier.md:63`)
