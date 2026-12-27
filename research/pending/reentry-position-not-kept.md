---
id: pending-reentry-position-not-kept
title: Keep a player's position when they return to the world
area: world-entry
priority: normal
state: open
blocked_by:
system: movement
sources: [run-20261226-idle-reentry, run-20261226-network-cuts]
---

Finished when a player who left and returns appears at the position they left, not at the
captured spawn point.

## Notes

- 2026-12-26: B walked to x=9346.142 y=2781.566 before a cut; after re-entry it appeared at
  9343.642, 2786.733 (the spawn point), world `remote-actor enter ... x=9343.642 y=2786.733`.
  Same on the idle re-entry (19:03:15Z) and on the 30 s cut return (19:26:08Z).

- 2026-12-27: Verified character identity design and observe-only implementation: research/docs/character-identity.md; tracked by research/pending/character-identity.md.

## Not tested

- Whether the client or server should hold the saved position; no implementation yet.
