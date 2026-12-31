---
id: pending-body-module-split
title: Split body.rs, which holds how a player goes, stands and is seen in one file
area: server-core
priority: later
state: dropped
blocked_by:
system: remote-players
sources: [finding-2026-12-28-owner-path-in-moves]
---

`server/crates/everfall-world/src/body.rs` has about 1,090 lines and one struct with 30 fields. The paths, the clock, the
posture and the view already have files of their own. What is left mixes three things: a player whose steps are known, one whom only the
camera shows, and one who stands.

Finished when each of them can be read and tested alone, and the replay of all scenes gives the same bytes as before.

Left alone on purpose on 2026-12-28: a split beside changes of behavior would hide them.

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
