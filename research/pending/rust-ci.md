---
id: pending-rust-ci
title: Run the Rust tests, Clippy and the format check in CI
area: ops
priority: normal
state: open
blocked_by:
system:
sources: [reports/Plan para acelerar Everfall.md:36]
---

Finished when a pull request fails when any of the three fails, for `server/` and `tools/`.

## Notes

- The check workflow omits Cargo. Add cargo test, clippy and fmt for server/. State when collected: No cargo or clippy line was found under .github. (`reports/Plan para acelerar Everfall.md:36`)
