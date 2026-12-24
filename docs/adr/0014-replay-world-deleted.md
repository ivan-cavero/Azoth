# 0014. The Python replay world is deleted

Date: 2026-12-24
Status: accepted

## Context

ADR 0010 kept `services/world` as a frozen control because the client-side probes had no
other world to run against. That reason is gone: the Rust server takes the client into the
world, two clients at a time, and the probes run against it. The Python world was 16,000
lines and needed its own runtime and packages.

It was not shown that the Rust server repeats every experiment the replay was used for. The
project owner asked for a repository without Python, and the source stays in git.

## Decision

1. `services/world`, `scripts/` and the last Python fixture generator are deleted. The
   repository has no Python.
2. The captured session stays in `research/fixtures/replay/`, because cards and findings cite
   it. The Rust tests that compare with it stay too.
3. What the Python code had measured is in `docs/archive/replay-world/MEASURED.md`.
4. A path under `services/world/` or `scripts/` in a card, a finding or a comment refers to
   an older commit. For `services/world/`: `git show 8900382c:<path>`.

This replaces point 2 of ADR 0010. Its other points stay.

## Consequences

- To repeat an old comparison, check out `8900382c` in a separate worktree.
- `everfall-world` keeps a fixed table that Python produced. It can no longer be regenerated
  from this tree.

## Alternatives considered

- Keep it until every experiment is repeated in Rust: rejected; it kept a second language
  and its tools alive.
