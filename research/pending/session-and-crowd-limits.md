---
id: pending-session-and-crowd-limits
title: Server edges: idle places, full-server return, crowd fairness and per-observer actor sets
area: server-core
priority: normal
state: open
blocked_by:
system: world-entry
sources: [run-20261227-actor-guid-review, run-20261227-one-session-per-character, run-20261227-actor-guid-parity]
---

Finished when idle unregistered connections release their place promptly, a full server does not
block a returning cut client behind its own dead session, crowds over 39 have a stated priority or
fairness rule, and per-observer actor history is bounded or justified.

## Notes

- Idle connection places: default EVERFALL_MAX_SESSIONS is 50 and Sessions counts by_peer at DTLS
  Connected, before V3. A connected client that never registers holds a place until transport
  silence closes it after 10 s without any datagram; one that keeps sending datagrams can hold a
  place indefinitely. 50 idle completed handshakes can lock everyone out for ~10 s; incomplete
  handshakes do not consume a Sessions place yet.
- Full server and cut return: at the limit, a reconnect from a new UDP port is refused at Connected
  before V3 can apply the 1.5 s duplicate-character replacement, so the returning player's own dead
  session can block them for the rest of the 10 s silence. Reusing the same address replaces the old
  peer first via ClientHello and does not block.
- Crowd over 39: observer shows at most 38 remote actors (record slots 90..=127). Waiting actors are
  ordered by actor GUID, with no distance priority, and can starve while lower-GUID actors leave and
  re-enter. Two-byte record ids are not implemented.
- Per-observer history: seen_actors and own_character_logged are BTreeSets that grow per distinct
  actor seen and are never pruned. With generated GUIDs unique per session this grows under churn
  (about 116 B per actor per observer; 49 observers amplify one actor's churn).
