# 0011. One record per fact, and progress computed from the records

Date: 2026-12-22
Status: proposed

## Context

Knowledge lives in `research/atlas/meanings.md` (4,798 lines), `STATUS.md`,
`docs/ROADMAP.md`, `odd/tasks/` and `client-functions.json`, which mixes functions
with session results. The same pending item appears in several of them, old claims
sit beside the text that corrects them, and nothing can say how much of the game
is understood or served.

## Decision

Use six kinds of record with one home each, described in
[`research/KNOWLEDGE.md`](../../research/KNOWLEDGE.md): card, finding, run, system,
pending item and function. Text records are Markdown with a small front matter, one
file each, so that two agents rarely edit the same file. A Rust tool,
`tools/crates/everfall-knowledge`, validates them and computes every percentage.

Knowledge of the game and server coverage are measured separately. Capabilities have
no weights.

## Consequences

- `meanings.md`, `odd/tasks/` and the pending parts of `STATUS.md` and
  `ROADMAP.md` are migrated and then removed, each in its own approved phase.
- The migration must prove that no source line was lost.
- Percentages can fall when the map of the game grows.
- Raw logs and photos stay local, so a fresh clone has the text but not the images.

## Alternatives considered

- **A database.** Easy to query, but it does not diff, merge or review in git. The
  search command and the web can build one from these files.
- **Keep one large file.** Nothing to migrate, but it cannot be measured, and stale
  claims stay beside current ones.
- **Weighted percentages.** They look more precise, but the weights would be invented.
