---
id: pending-loading-stuck
title: A client sometimes never leaves the loading screen
area: client-manager
priority: next
state: open
blocked_by:
system:
sources: [run-20261225-weapon-animations]
---

Finished when the cause is known and a client enters the world in many starts in a row.

- Seen once, 2026-12-25: client A was still at `loading_world` after more than 5 minutes. After it was closed, the next start worked.
- Meanwhile the client answered, and the server sent the same 22 reliable records again and again (`resent: ... 22 reliable
  record(s) in flight`). So look first at which records the client did not acknowledge, and why.
- `efm capture A` hung too, so there is no picture. Whether the client still drew is not known.
- The entry ladder and the sending again are in `server/crates/everfall-world/src/ladder.rs` and `rep/`.
