---
id: pending-reconnect-null-context
title: Check that reconnecting does not lose the client context
area: world-entry
priority: normal
state: open
blocked_by:
system:
sources: [.azoth/NIGHT-PLAN.md:26]
---

Finished when several automatic reconnections show no `clientContext == nullptr`.

## Notes

- One transient clientContext == nullptr was seen after an automatic reconnect. State when collected: state-application.md explains the pre-InGame skip in normal entry; I found no reconnect-specific check. (`.azoth/NIGHT-PLAN.md:26`)

## Progress (2026-12-26)

- Same-process returns after idle (19:02:49Z), menu (19:25:46Z) and the 10 s cut auto-reconnect
  (19:09:04Z, A saw rejoin 19:09:13Z) completed without a stuck null context; the idle and menu
  returns logged `LevelInfoChanged ... changing` and `Calling clientContext->Initialize`, with
  the usual single pre-spawn `ReceiveStateBundle ... clientContext == nullptr` skip.
  Run: [run-20261226-idle-reentry](../runs/run-20261226-idle-reentry.md),
  [run-20261226-network-cuts](../runs/run-20261226-network-cuts.md). Not several automatic
  reconnects; one automatic reconnect only. Still open.
