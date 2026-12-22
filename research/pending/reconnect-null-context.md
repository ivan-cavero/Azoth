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
