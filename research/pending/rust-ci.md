---
id: pending-rust-ci
title: Run the Rust tests, Clippy and the format check in CI
area: ops
priority: normal
state: done
blocked_by:
system:
sources: [docs/archive/acceleration-plan-2026-12-19/report.md:36]
---

Finished when a pull request fails when any of the three fails, for `server/` and `tools/`.

## Notes

- The check workflow omits Cargo. Add cargo test, clippy and fmt for server/. State when collected: No cargo or clippy line was found under .github. (`docs/archive/acceleration-plan-2026-12-19/report.md:36`)

## Closed

- 2026-12-23: `.github/workflows/check.yml` runs fmt, Clippy and the tests for `server/`, and the Blood tests for `tools/`. Run 51409602163 passed in all jobs, and run 51404943065 had failed at Clippy, so a failure does stop it.
