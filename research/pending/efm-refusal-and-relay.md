---
id: pending-efm-refusal-and-relay
title: efm: misleading restart hint while a refused client retries, and no character through a relay
area: client-manager
priority: normal
state: open
blocked_by:
system:
sources: [run-20261227-one-session-per-character, run-20261227-login-order-live]
---

Finished when a refused but auto-retrying client gets an accurate message/hint, efm reports its
registered character through a relay (world peer port differs from client port), and entering_world
shows its character when known.

## Notes

- 2026-12-27 live ([run](../runs/run-20261227-one-session-per-character.md)): while sim held A's
  character, efm enter A timed out after 30 s as disconnected and printed
  "Client A lost the server. Run `efm restart A`" though A was in the retry popup (retry every
  ~2.1 s) and entered by itself when the holder left. Hint should wait/retry, not suggest restart.
- Relay character ([same run](../runs/run-20261227-one-session-per-character.md), 1c*):
  efm enter/reporting could not tell A's character: "character: cannot tell what character client A
  entered as: no registration answered line for peer port 27000" because worldd's peer is the relay
  upstream port and status lagged.
- Minor ([login-order-live](../runs/run-20261227-login-order-live.md)): efm status at stage
  entering_world leaves character empty until in_world.
