# Status

Everfall is a private New World server. This page says where it stands and the one
next step. Numbers: `tools\blood.ps1 records report`. Everything left to do:
`tools\blood.ps1 records pending`.

## What works (checked 2026-12-24)

- The Rust server (`server/`, binary `everfall-worldd`) takes a 1.460 client from
  character select into the world, with a fixed 20 ms tick.
- The player walks, and the server checks speed and teleports.
- Two clients play at once, each with its own actor. One can be frozen without
  touching the other, and they draw each other where they stand.
- **Remote bodies animate**: state, sequence, start, time and rotation come from the
  server; running, stopping and backing away play on the other client
  ([run](research/runs/run-20261224-remote-run.md), [finding](research/findings/2026-12-24-slayer-state-chooses-the-motion.md)).
- Each player shows its own name, level and gear.
- **Everfall Console** (`efm`): Clients, Preview (all clients), Map, Server and Sessions; service control.
- **Internal web** (`platform/intranet/`): progress, stability/error-rate charts, dictionary, records,
  search and JSON endpoints for AI.
- The gateway and world list come from the Rust gateway; no Python service is needed.

## What does not

- Remote gait is wrong for slow walking and small steps (shows run/hops), attacks and dodges are
  missing, the body bobs/climbs off the ground and position flickers: see
  [remote-motion-actions-gaps](research/pending/remote-motion-actions-gaps.md).
- Remote height/position is derived from the camera, not real feet; camera collision and inventory
  still move it ([camera-distance](research/pending/camera-distance.md)).
- A client crashed 122 ms after another player rejoined; a client back at the menu after its AFK
  timeout cannot re-enter until restarted; clean `efm close` now closes the verified world session
  generation after real exit (simulated tests only, live A/B run still pending); crashes still
  leave a 30 s silence ghost
  ([client-rejoin-crash](research/pending/client-rejoin-crash.md),
  [menu-reenter-stuck](research/pending/menu-reenter-stuck.md),
  [peer-close-ghost](research/pending/peer-close-ghost.md)).
- All players look the same: they spawn from one captured baseline.
- Everything was measured on a private patched copy, not on the stock client.

## Goal now

Two clients that see each other move and act as one:
[players-see-each-other](research/pending/players-see-each-other.md).

## Next step

Find the player's real position and height (ground) from the input/client state, then carry the
real gait and actions: [camera-distance](research/pending/camera-distance.md) and
[remote-motion-actions-gaps](research/pending/remote-motion-actions-gaps.md).

## Rules for this phase

- The server sends only bytes that have a name and a reason in a concept card.
- Never send a datagram because a capture contained it.
- One step at a time. What was measured goes to `research/`, not here.
