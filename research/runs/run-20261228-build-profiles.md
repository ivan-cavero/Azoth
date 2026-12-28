---
id: run-20261228-build-profiles
date: 2026-12-28
title: Development builds use line tables, no dependency debug info, opt-level 0 with three measured exceptions, and rust-lld
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: stock
server:
folder: .azoth/logs/runs/run-20261228-build-profiles
findings: []
---

## Question

Can development builds of all eight workspaces be faster and smaller with line tables, opt-level 0,
and rust-lld without making the debug server or tools unusable, and can one check list leftover
worktrees and target folders without deleting anything?

## Setup

- Clean build, one-line rebuild, cargo test --no-run and target size measured in a scratch
  CARGO_TARGET_DIR under %TEMP%/opencode, one workspace at a time, deleted after each run.
- HEAD 40b276a4 plus the user's uncommitted files; no live client or server run.
- No other cargo/rustc running before a measurement; cargo clean state was not used, scratch was
  fresh. Rebuild touched a clean source file and restored its bytes exactly.

## Result

Baseline (default dev: own opt 0 with full debug, dependencies full debug) -> final: clean = build
seconds, rebuild = one-line rebuild seconds, tests = cargo test --no-run seconds, MB = target size
after test build.

| Workspace | Clean | Rebuild | Tests | MB before -> after |
| --- | --- | --- | --- | --- |
| server | 16.77 -> 13.62 s | 3.65 -> 3.41 s | 16.93 -> 12.51 s | 1555 -> 882 MB |
| platform/client-manager | 336.92 -> 97.93 s | 15.95 -> 6.93 s | 12.19 -> 10.11 s | 1339 -> 1819 MB |
| platform/intranet | 20.28 -> 11.63 s | 2.18 -> 1.94 s | 8.19 -> 6.67 s | 494 -> 282 MB |
| reverse/everfall-capture | 22.58 -> 10.26 s | 1.57 -> 1.30 s | 2.61 -> 1.77 s | 147 -> 140 MB |
| reverse/everfall-ghidra | 16.00 -> 7.27 s | 1.36 -> 1.14 s | 2.38 -> 1.62 s | 104 -> 102 MB |
| reverse/everfall-pak | 14.34 -> 9.92 s | 2.05 -> 1.91 s | 7.26 -> 5.63 s | 166 -> 162 MB |
| reverse/everfall-probe | 103.13 -> 44.80 s | 3.55 -> 3.01 s | 5.31 -> 3.39 s | 1462 -> 1523 MB |
| reverse/everfall-re | 31.30 -> 19.74 s | 3.06 -> 2.89 s | 9.46 -> 8.45 s | 263 -> 266 MB |

- Server debug info change alone: line tables for own crates and none for dependencies made
  clean 16.77 -> 13.62 s, tests 16.93 -> 12.51 s, target 1555 -> 882 MB (PDB 580 -> 275 MB).
- rust-lld alone on intranet (before profiles): clean 20.28 -> 19.50 s, rebuild 2.18 -> 2.20 s,
  tests 8.19 -> 8.38 s. Kept in one root .cargo/config.toml for all workspaces.
- Client-manager target grew because opt-level 2 code is smaller than opt 0; it keeps own
  opt-level 1 (old measured live view: 40 pictures/s took two whole cores at opt 0), deps opt 0.
- pak-index selftest (1.4 M entries) warm: opt 2 0.43 s, opt 0 2.22 s, opt 1 0.87 s. Keeps opt 1.
- re pe info on 171 MB client warm: opt 2 0.18 s, opt 1 3.32 s, opt 0 3.57 s. Keeps opt 2.
- Other crates stay opt 0 with line tables and no dep debug.
- Debug server tick: 23 everfall-worldd movement/tick unit tests passed in 0.43 s with line tables
  vs 0.47 s with full debug (CARGO_PROFILE_DEV_DEBUG=2); codegen opt-level 0 unchanged. No live
  tick measurement was made.

## Not tested

- No live clients and no live server run; the 20 ms tick under live load was not measured.
- No shared target folder adopted: cargo holds its lock while a workspace builds, so parallel agents
  in different workspaces would wait. Each workspace keeps target/.
- Existing target folders were not cleaned: after checks server/target 2848 MB, client-manager/target 5205 MB,
  probe 3827 MB (old profile artifacts, release and incremental data).
- Intranet cargo test fails pre-existing site::tests::the_first_page_shows_the_counted_totals
  (STATUS.md heading "## Next step, in this order" != rendered "<h2>Next step</h2>"); server clippy
  fails pre-existing on user-uncommitted input_action.rs doc_markdown; blood test has 2 pre-existing
  ontology generator failures (43 != 38).
