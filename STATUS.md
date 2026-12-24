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
- The client manager (`efm`) starts and drives up to four private clients.
- The login and world list come from the Rust gateway. `efm services start` starts it,
  the world server and Caddy. No Python service is needed to play.

## What does not

- A client left idle leaves the world after 20 minutes. It looks like the client's own idle
  timer: one that walked every 5 minutes stayed for the 25 minutes of the test
  ([finding](research/findings/2026-12-24-afk-idle-disconnect.md)).
- Two players do not see each other. The client now receives, applies and animates the
  other player's states, but keeps the body hidden: its "ready" byte never turns on.
- Everything was measured on a private patched copy, not on the stock client.
- Part of the player's spawn is still captured data.

## Goal now

Two clients that see each other move in real time:
[players-see-each-other](research/pending/players-see-each-other.md).

## Next step

Find what makes a remote body ready to draw:
[remote-render-route](research/pending/remote-render-route.md). It starts at
`0x146e62ec0`, which sets the ready byte for the local body and never runs for the other.

## Rules for this phase

- The server sends only bytes that have a name and a reason in a concept card.
- Never send a datagram because a capture contained it.
- One step at a time. What was measured goes to `research/`, not here.