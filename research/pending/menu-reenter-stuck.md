---
id: pending-menu-reenter-stuck
title: Let a client that returned to the menu enter the world again without restarting the process
area: world-entry
priority: next
state: open
blocked_by:
system:
sources: [run-20261224-menu-reenter-stuck, finding-2026-12-24-menu-reenter-stuck]
---

Finished when a client that has left the world by the idle timeout can choose Play in the menu
again, complete loading, move, and appear to another client, with a recorded run and no process
restart.

## Notes

- 2026-12-24: B (PID 27564) registered (Connected, session actor, registration answered) but sent
  no 0x635 input; Game.log repeated ReceiveStateBundle skipped because clientContext == nullptr.
  A in the same world entered fine. See finding-2026-12-24-menu-reenter-stuck.
- Workaround: restart the client process (efm restart B after the person releases it).
- Next: capture the server->client records sent between registration answered and the first the
  fresh vs reused client consumes; find the readiness request the fresh client sends that the
  reused one does not.

## Progress (2026-12-25)

- Done (static, build 30fe6461, [finding](../findings/2026-12-25-menu-reenter-dedup-key.md)): Reset 0x146464800
  clears +0x1A0/+0x1A1/+0x1A2 but not dedup key +0x198 or flag +0x190. Handler 0x663 returns early when the
  key matches +0x198; the server replays the captured key.
- Not checked: a different level_context_key in a second connection; another early return by 0x1463e5570.
- Next question: does a fresh key per session restore "LevelInfoChanged ... changing" and
  "Calling clientContext->Initialize" on re-entry? Live: read base+0x198 before/after Reset and 0x663, and verify
  the log and 0x635 after changing the key.