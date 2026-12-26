---
id: pending-research-tooling
title: Fewer repeated analysis failures and safe shared records
area: tooling
priority: next
state: open
blocked_by:
system:
sources: [user request 2026-12-26]
---

Finished when JSON and Markdown are checked before a file is replaced, a failed write leaves the old file intact,
retries and time to a valid finding are measured, stale blockers and duplicate records are reviewed, and sensitive
fields are refused before publishing without printing their values.
