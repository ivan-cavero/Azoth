---
id: pending-manager-worlds-test
title: Prove that two worlds stay separate
area: client-manager
priority: later
state: blocked
blocked_by: pending-several-worlds and pending-client-character
system:
sources: [docs/plans/client-manager.md:234]
---

Finished when A and B meet in one world, C is alone in another, and restarting the second does not affect the first.

## Notes

- A and B must see each other in alpha, C stays isolated in beta, and restarting beta leaves alfa running. Reject duplicate identities. State when collected: Depends on per-session world assignment and distinct identities, both still open. (`docs/plans/client-manager.md:234`)
