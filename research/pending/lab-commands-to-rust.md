---
id: pending-lab-commands-to-rust
title: Replace ef.py and lab/ with Rust commands
area: ops
priority: normal
state: open
blocked_by:
system:
sources: [user request 2026-12-22, docs/adr/0012-rust-only.md]
---

Finished when every command still in use has a Rust equivalent, and `ef.py` and `lab/` are deleted.

## Notes

- Client and server control already belong to `efm` (`efm services`). List what remains before writing anything, and drop unused commands.
- 2026-12-24: `ef.py` keeps `setup` (Python and its packages), `run` and `probe`. They go with the last script and the last probe.
