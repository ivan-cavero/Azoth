---
id: finding-2026-12-25-level-context-key-per-connection
date: 2026-12-25
title: The server sends a fresh 0x663 level_context_key on a re-entry while the first entry keeps the captured key
status: current
replaced_by:
evidence: [decompile, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x663]
functions: [0x146464800, 0x146447ac0]
cards: [flow.world-entry.rung.level-info]
runs: [run-20261225-world-entry-fixes]
source: implementation for pending-menu-reenter-stuck
---

## Measured

- From the existing static findings ([menu-reenter-dedup-key](2026-12-25-menu-reenter-dedup-key.md)):
  `GameMessagePort::Reset` (`0x146464800`) does not clear the cached `level_context_key` at `+0x198`;
  the `0x663` handler (`0x146447ac0`) returns early when body `0x62..0x6a` (`level_context_key`,
  `u64be`) equals that cached key. The captured body carries `000000c17f9be48f`.
- Concept card `flow.world-entry.rung.level-info` names this field `level_context_key`; all other
  fields stay unchanged when the server re-encodes the card.

## Implemented

- `server/crates/everfall-world/src/ladder.rs`: `PostV3Ladder` now keeps the decoded `0x663` card.
  `set_level_context_key(key)` re-encodes only that card (changing only the final 8 body bytes, the
  dedup key) and replaces its one planned record in place; `level_context_key()` reads it back.
  The ladder's level name, path, bounds, request fields and rung position are unchanged.
- `server/crates/everfall-worldd/src/sessions.rs`: the first ladder-connected session in the server
  process keeps the captured key byte-for-byte (first entry unchanged). Every later connection
  gets a fresh key from a time-seeded wrapping counter, so the same actor's menu re-entry differs.
- Tests: `ladder::tests::a_fresh_level_context_key_changes_only_the_dedup_key_so_reentry_is_not_ignored`,
  `ladder::tests::the_first_entry_keeps_the_captured_level_context_key_unchanged`, and
  `sessions::tests::a_menu_reentry_gets_a_fresh_level_context_key_after_the_first_entry`.

## Inferred

- The client accepts any `level_context_key` on a fresh process because its cache starts unset, so
  replacing only the key does not change a first entry's accepted path and makes a later `0x663`
  bypass the `+0x198` early return.

## Not tested

- No live menu re-entry was run; the client's `"LevelInfoChanged ... changing"` and
  `"Calling clientContext->Initialize"` logs and the first `0x635` after the fresh key remain to be seen.
- The other early-return condition at `0x1463e5570` is still not closed.
- A still-open client that cached the captured key from a first entry and then meets a restarted
  server whose first session again sends the captured key was not tested; the time-seeded counter
  only covers later sessions in one server process.
