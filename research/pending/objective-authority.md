---
id: pending-objective-authority
title: Prove that the objective list follows the server and not the click
area: objectives
priority: later
state: dropped
blocked_by:
system:
sources: [docs/archive/logs/status.md:63, research/docs/state-application.md:156, docs/archive/acceleration-plan-2026-12-19/report.md:36]
---

Finished when with the same request, changing only the server value changes the list, and an unchanged run does not.

## Notes

- Repeat with only the server value changed (same request, build and window), plus an unchanged run. The UI must follow the server value, since the click alone could explain the change. State when collected: Listed as still open in STATUS Next and research/docs/state-application.md. (`docs/archive/logs/status.md:63`)
- Change only the server value with the same request, build and window, plus an unchanged run. The readout must follow the server value, since the click may update the UI locally. State when collected: STATUS still lists independent unchanged/A-B repetitions as open. (`research/docs/state-application.md:156`)
- Priority 2: vary the initial objective state and require the client to show the expected result in each case. State when collected: Run F showed one 6-to-5 change after a click; independent A/B cases are still open in STATUS. (`docs/archive/acceleration-plan-2026-12-19/report.md:36`)

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
