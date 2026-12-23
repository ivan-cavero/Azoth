---
name: everfall-server
description: >-
  Create or extend the Everfall Rust server after a meaning card names the
  fields. Use when adding server crates, the world tick, DTLS, or authoritative
  gameplay. Refuses the work while fields are unknown.
---

# Server

Load `rust`, `protocols`, and `security` before writing code.

If the message has no concept card in `research/atlas/ontology/concepts/`, or its card still marks the fields unknown, stop and use `everfall-meaning`. Never send a captured byte ladder: an earlier server did, and was deleted for it.

## Shape

- `everfall-sim`: state and rules. No sockets, no files, no capture import.
- `everfall-wire`: encode and decode named fields only.
- `everfall-net`: DTLS and UDP. OpenSSL stays here. Handshake off the 50 Hz tick.
- One world binary calls sim, then wire, then the socket.
- Channel and region HTTP stay in Python until their bodies are named the same way.

## Rules

- The server rejects what the client claims about position, items or currency unless the simulation accepts it.
- Decide who can see an actor before building a packet about it.
- Tickets expire. No admin command is accepted on the game port. No session token is logged.
- A test states the meaning ("this message tells the client which territory it enters"), not only equal bytes.
- Measure tick time and bytes per player before changing a data structure.

Unnamed bytes live only in a transformer crate. Each one has an id from `research/UNNAMED.md`. Sim does not depend on that crate.

The stock client is the acceptance test. A patched client is a second explicit protocol, not a way around an unknown field.
