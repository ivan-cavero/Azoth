---
id: pending-blood-on-windows
title: Use Blood natively on Windows when a release includes it
area: ops
priority: later
state: dropped
blocked_by:
system:
sources: [user request 2026-12-23, docs/adr/0013-blood-trial.md]
---

Finished when `tools/blood.ps1` runs a Windows compiler from an official release and WSL is
not needed.

## Notes

- Releases 0.0.19 and 0.0.20 have no `blood-<version>-windows-x86_64.zip`. Look for that file in https://github.com/anomalyco/blood/releases.
- Blood's Windows guide says its CI already built the compiler on Windows and installed the package on 2026-12-22.
- Building the compiler here was tried and stopped: it was killed after using 15 GB of memory.

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
