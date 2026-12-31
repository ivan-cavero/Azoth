---
id: pending-duplicate-envelopes
title: See the client drop a duplicate envelope
area: protocol
priority: later
state: dropped
blocked_by:
system:
sources: [docs/archive/logs/carrier-inbound.md:266, research/atlas/meanings.md:80]
---

Finished when a hook on the receive path shows the drop.

## Notes

- L16: the claim that the client drops data whose envelope number was already used by an ACK is inferred; no hook on the duplicate filter exists. State when collected: The live fix supports it, but no direct observation of the filter was found. Low priority. (`docs/archive/logs/carrier-inbound.md:266`)
- transport.carrier.outbound-envelope: the numbering rule is measured, but the client dropping a duplicate envelope is inferred from behaviour. Hook the client's Carrier receive path to confirm. State when collected: The fix e84731d0 works; the drop mechanism is still marked inferred, not hooked. (`research/atlas/meanings.md:80`)

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
