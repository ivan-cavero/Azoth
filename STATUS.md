# Status

Everfall is a private New World server. This page says where it stands and the one
next step. Numbers: `tools\blood.ps1 records report`. Everything left to do:
`tools\blood.ps1 records pending`.

## What works (checked 2026-12-24)

- The Rust server (`server/`, binary `everfall-worldd`) takes a 1.460 client from
  character select into the world, with a fixed 20 ms tick.
- The player walks, and the server checks speed and teleports.
- Two clients play at once, each with its own actor. One can be frozen without
  touching the other.
- Two clients draw each other, each body where its player really stands
  ([run](research/runs/run-20261224-remote-drawn.md)). No client memory is written.
- Each one shows its own name, level and gear
  ([run](research/runs/run-20261224-remote-identity.md)).
- The client manager (`efm`) starts and drives up to four private clients.
- The login and world list come from the Rust gateway. `efm services start` starts it,
  the world server and Caddy. No Python service is needed to play.

## What does not

- A client left idle leaves the world after 20 minutes. It looks like the client's own idle
  timer: one that walked every 5 minutes stayed for the 25 minutes of the test
  ([finding](research/findings/2026-12-24-afk-idle-disconnect.md)).
- The other player slides without moving the legs
  ([run](research/runs/run-20261224-remote-walk.md)). Jumping and facing are not checked.
- All players look the same: they spawn from one captured baseline. On its own screen a
  player still reads the captured name.
- The movement check measures the camera, not the player
  ([pending](research/pending/movement-check-uses-camera.md)).
- Everything was measured on a private patched copy, not on the stock client.
- Part of the player's spawn is still captured data.

## Goal now

Two clients that see each other move in real time:
[players-see-each-other](research/pending/players-see-each-other.md).

## Next step

Find which fields of the state make the other player's legs walk, and send them:
[remote-animation](research/pending/remote-animation.md).

## Rules for this phase

- The server sends only bytes that have a name and a reason in a concept card.
- Never send a datagram because a capture contained it.
- One step at a time. What was measured goes to `research/`, not here.