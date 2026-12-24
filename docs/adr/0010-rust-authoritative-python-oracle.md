# 0010. Rust is the authoritative server; Python is a frozen replay

Date: 2026-12-03
Status: accepted; point 2 replaced by [0014](0014-replay-world-deleted.md)

## Context

The Python world reaches `InGame` and lets the player move, but it does so by
replaying a capture. It does not decide anything: it cannot own position, items,
or combat, and every new feature there grows a replay rig (`rep.py` is 5,019
lines). The Rust workspace in `server/` (four crates, 150 tests) is where the
game has to live, and it is blocked at rung 15.

## Decision

1. The game server is Rust, authoritative: the simulation decides, the client
   proposes.
2. The Python lab stays frozen (clarified 2026-12-19). It records one way to
   reach a client state. Its order, timings and values can suggest experiments;
   matching them establishes replay compatibility only. They cannot establish
   field semantics, game rules or client application. Bug fixes that keep the
   lab measuring are allowed; new features are not.
3. Understanding comes first. Every field the Rust server sends has a name, a
   reason, and evidence in `research/atlas/meanings.md` (now `research/findings/`). "The client accepts it"
   is not an explanation.
4. To claim authority, hold the request constant, vary server-owned state and
   assert the resulting value. Verify its mapping to a named output separately.
   A client application claim also requires a direct, repeatable observation
   of that value. Keep the claim open if any link is missing.

## Consequences

- Work that would have gone into `services/world` goes into `server/`.
- Progress is measured by what Rust sends with a meaning, not by how far a replay
  gets.
- The lab's replay knobs are kept only while they answer an open comparison.

## Alternatives considered

- Keep extending the Python world until it is a real server: rejected; it would
  need rewriting for the 20 ms tick and authority anyway.
- Delete the Python lab: rejected; it is the only working control for the
  client-side probes.
