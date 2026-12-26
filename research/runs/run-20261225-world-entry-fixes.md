---
id: run-20261225-world-entry-fixes
date: 2026-12-25
title: Fresh level_context_key and reliable-stall diagnostics compile, pass tests and clippy
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: stock
server:
folder: .azoth/logs/runs/run-20261225-world-entry-fixes
findings: [finding-2026-12-25-level-context-key-per-connection, finding-2026-12-25-reliable-stall-path-and-diagnostics]
---

## Question

Do the 0x663 fresh-key change and the one-shot reliable-stall diagnostic build cleanly, keep the
first entry's captured bytes, and report a stuck record once without flooding?

## Setup

- Source and unit/integration tests only; no live client, service or server process was touched.
- `cargo test -p everfall-world -p everfall-worldd` and
  `cargo clippy -p everfall-world -p everfall-worldd --all-targets --all-features -- -D warnings`
  from `server/`; output saved in `.azoth/logs/runs/run-20261225-world-entry-fixes/cargo-test-clippy.txt`.
- Client build references the static build named in the linked findings; no client binary was run.

## Result

- `cargo test -p everfall-world -p everfall-worldd`: 243 tests passed, 0 failed (world lib 92,
  worldd 62, all integration suites green). Includes the new tests:
  - `a_fresh_level_context_key_changes_only_the_dedup_key_so_reentry_is_not_ignored`
  - `the_first_entry_keeps_the_captured_level_context_key_unchanged`
  - `a_menu_reentry_gets_a_fresh_level_context_key_after_the_first_entry`
  - `a_stalled_reliable_record_is_reported_once_at_the_resend_threshold`
  - `every_stuck_record_gets_its_own_one_shot_report`
- `cargo clippy ... -- -D warnings`: clean; `rustfmt --check` clean on all touched files.
- Existing `the_level_info_datagram_re_encodes_the_captured_card` still passes, proving the ladder
  template and first entry bytes stay unchanged before any re-entry key is applied.

## Not tested

- No live entry or menu re-entry: the re-entering client logs (`LevelInfoChanged ... changing`,
  `Calling clientContext->Initialize`), its first `0x635`, and movement after re-entry are unmeasured.
- No live stuck-loading capture: the first `reliable stalled:` lines and the exact 22 records remain
  to be collected on the next stuck event.
- No deliberate packet-loss or delayed-ACK run against the server.
