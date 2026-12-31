---
id: pending-fragment-codecs
title: Decode the payload of each kind of spawn fragment
area: reverse
priority: later
state: dropped
blocked_by:
system:
sources: [docs/archive/logs/roadmap.md:492, research/findings/2026-10-25-carrier-flags-move-three-rungs.md]
---

Finished when each of the 48 fragments has a codec taken from the client's reader.

## Notes

- Per-component fragment payload codecs are undecoded, and type_index to component name via typeindex.json named only 1 of 48. Derive the codecs from the client's readers. State when collected: Partly advanced: 47 types named (docs/archive/logs/status.md:72) and several codec cards exist, but not all payloads are decoded. (`docs/archive/logs/roadmap.md:492`)
- Open question from `finding-2026-10-25-carrier-flags-move-three-rungs`: What the state stream body contains remains unknown.

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
