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
