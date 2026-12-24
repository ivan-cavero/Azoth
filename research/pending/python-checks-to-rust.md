---
id: pending-python-checks-to-rust
title: Move the repository checks from Python to Rust
area: ops
priority: normal
state: open
blocked_by:
system:
sources: [user request 2026-12-22, docs/adr/0012-rust-only.md]
---

Finished when CI runs without Python for the checks and the old scripts are deleted.

## Notes

- First group of ADR 0012: `scripts/check/`, `reverse/tools/atlas/` and their tests. They need no client, so they are the safest start.
- Each check moves with a test that fails on the same bad input.
- 2026-12-23: the seven checks of `scripts/check/` are now Blood, in `tools/everfall-checks/`, run with `tools\blood.ps1 checks all`. Same output as Python on this repository. Left: `reverse/tools/atlas/` and its tests.
- 2026-12-24: `reverse/tools/atlas/` is Blood too (`ontology-validate`, `ontology-gen`, OpenAPI). CI still uses Python for the tests of `scripts/ops/build-audit.py` and of the probes.
