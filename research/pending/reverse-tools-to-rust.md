---
id: pending-reverse-tools-to-rust
title: Move the analysis tools and Frida probes from Python to Rust
area: reverse
priority: later
state: dropped
blocked_by:
system:
sources: [user request 2026-12-22, docs/adr/0012-rust-only.md]
---

Finished when `reverse/` has no Python, and what each deleted tool measured is recorded.

## Notes

- Last group of ADR 0012. Move only what is still used. Many probes answered one question, so recording the answer and deleting them is enough.
- 2026-12-24: the scanners, the Ghidra driver, the PAK readers and the capture kit are Rust. The three probes still used are `reverse/everfall-probe`. `common.py` and `build-audit.py` are gone: `check-builds` (Blood) checks the build of each record, and `everfall-re <command> --check` regenerates them. Left in `reverse/`: `tools/tests/test_wire_fixtures.py`, which goes with the Python fixture exporters.

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
