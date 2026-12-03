# 0010. Rust is the authoritative server; Python is a frozen oracle

Date: 2026-12-03
Status: accepted

## Context

The Python world reaches `InGame` and lets the player move, but it does so by
replaying a capture. It does not decide anything: it cannot own position, items,
or combat, and every new feature there grows a replay rig (`rep.py` is 5,019
lines). The Rust workspace in `server/` (four crates, 150 tests) is where the
game has to live, and it is blocked at rung 15.

## Decision

1. The game server is Rust, authoritative: the simulation decides, the client
   proposes.
2. The Python lab is frozen. It stays runnable as the reference the Rust server
   is compared against (same client, same probe, two servers). Bug fixes that keep
   it measuring are allowed; new features are not.
3. Understanding comes first. Every field the Rust server sends has a name, a
   reason, and evidence in `research/atlas/meanings.md`. "The client accepts it"
   is not an explanation.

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
