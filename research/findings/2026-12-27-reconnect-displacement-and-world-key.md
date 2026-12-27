---
id: finding-2026-12-27-reconnect-displacement-and-world-key
date: 2026-12-27
title: The living session stays; a silent session is replaced, keyed by character alone
status: current
replaced_by:
evidence: [static-data, inference]
builds: []
wires: [0x3, 0xfe, 0x10f]
functions: []
cards: [endpoint.queue-login, flow.world-entry.rung.registration]
runs: [run-20261227-identity-ticket-match]
source: D:\\Dev\\Azoth\\research\\runs\\run-20261227-leave-crash-fix-validation.md (kick1-kick5 and A Game.log), world logs in its .azoth folder, and the server/client source; no live clients in this worktree.
---

## Measured

### Automatic reconnect after a duplicate close

- In kick2, kick4 and kick5 a real client closed as duplicate reconnects by itself after 2.07-2.14 s
  without returning to the menu. Its Game.log shows Disconnected -> QueryGameUpdateCheck ->
  QueueGameLogin -> WaitingForQueuedLogin, then a new ticket and refresh, then StartREPConnection.
  The queue is not skipped.
- The local UDP peer port changes on each automatic reconnect: 27000 -> 27001 -> 27002 -> 27003 ->
  27004 in kick4. The simulator reconnects in 65-66 ms from a new ephemeral port with a fresh
  session UUID per call.
- The identity ticket run measured V3 `client_signature` equal to the refreshed queue ticket id.
  Each automatic reconnect receives a new ticket id, so its session UUID changes too. A displaced
  session UUID does not repeat, which is why the rule below uses no session UUID records. No UUID
  values are reproduced here.
- Healthy real clients were silent at most 275 ms (122 ms while loading); an automatic return after
  a cut takes at least 2.07 s. The threshold is therefore 1500 ms: healthy clients are alive, a cut
  or crashed client is dead, and the auto-return is on the live side.

### Different declared worlds

- kick1 had real A on world 002 and the simulator on world 001; kick3 had A on 005 and the
  simulator on 001. The old `(world, character)` duplicate key closed nothing: both stayed live,
  hid each other through the own-character guard, and logged 5958 and 2472 own-character lines in a
  minute. A did not crash.
- One worldd has one `WorldState`, one tick, one actor list and one AOI: V3 `world_id` is only
  carried by the session for identity/ticket checks and the verified cache. Today sharing the
  simulation despite different declared worlds is harmless for the single-world test setup (same
  spawn, same terrain, same state), apart from the duplicate-key bug fixed here.
- With several real worlds, sharing one process would put different worlds' players in one
  visibility and movement simulation, and one character could not be in two worlds at once. If
  separate worldd processes exist, a client can reach any process because all gateway rep
  addresses point to one address and worldd does not validate the declared world; a client could
  land in the wrong world or have its restored `(world, character)` identity disagree with the
  process. This is not changed here; the verified cache and identity/saved-data keep
  `(world, character)`.

### Refusal search

- Records name `KickClientFromRepMsg` (wire 0xfe), `KickClientMsg` (wire 0x10f) and the client
  error string `r_kicked_duplicate_session`/`UIError_kicked_duplicate_session`, but no concept
  card gives a proven layout or handler and no capture exercises them. `Popup_OnConnectionFail`
  is the retryable in-world disconnect path, not a proven refusal message.
- Chosen refusal (least load, no unnamed bytes): answer V3 normally (send its replies), send no
  ladder, send the existing DTLS `close_notify`, and log one short line:
  `Closed: duplicate-refused new_peer=... transport_closed=...`. No other registration report is
  printed for a refusal.

## Rule implemented

1. One worldd keys duplicates by character alone; `world_id` stays in verified identity, the
   verified cache and saved-data keying.
2. A registered session that sent a datagram within the last 1500 ms (`LIVE_SILENCE_MS`, existing
   `RepSession.last_inbound_at_ms`, compared with wrapping subtraction) is alive: the newcomer is
   refused after its V3 replies with DTLS `close_notify`, the live session stays.
3. A session silent for longer than 1500 ms is dead: it is removed (others receive its leave first)
   and the newcomer enters at once.
4. Enforce has no separate yield: a living session (verified or unverified) stays and refuses the
   newcomer at V3; an unverified winner's late ticket result still attaches to it. Letting a verified
   newcomer replace an unverified living session only after its check is a condition blocking
   enforce (see pending/character-identity.md).
5. The own-character guard logs once per observer/actor pair and logs the total count at close;
   the simulator defaults to world 002 (captured real client) with `--world UUID`.

## Case table (simulated times in tests)

| Case | Result |
| --- | --- |
| Living A, B retries every 2 s for 60 s | A kept alive by datagrams; 30 retries all refused; A stays |
| Cut, reconnect 2.07 s later | A silent 2070 ms > 1500 ms: A replaced at once |
| Cut, retry at 1.0 s then 3.0 s | 1.0 s retry refused; at 3.0 s total (2.0 s after refusal) old is dead and retry enters |
| Clean close, immediate entry | old removed; newcomer enters at once |
| Two registrations in one tick | first stays; second refused (0 ms silence) |
| Old session still loading at +500 ms | alive; newcomer refused; old stays |
| Frozen 2 s, replaced, wakes every 2 s | replaced at 2 s; waking retries refused while replacement is touched/healthy; no loop |
| Different declared worlds | living same character refused; silent same character replaced across worlds |
| Wrap | 1500 ms across u32 wrap is alive; 1501 ms is dead |
| Distinct characters | solo and paired registration reply bytes identical |
| Enforce, unverified A, newcomer B | living A stays; B refused; A's pending result attaches later |
| Enforce, verified A, newcomer B | living A refuses B |

## Not tested / live test needed

- No real client was run. Live test: build this worldd, run real A (default world 002) and a sim
  forced to A's character with `--world 002 --reconnects 3`, or two real clients on one character,
  for 20 s. Check world log: one `Closed: duplicate-character` only when A was silent; for a living
  A each 2 s retry is one short `Closed: duplicate-refused` line and A stays; close A (or make it
  silent >1.5 s) and a new entry wins at once. Check A's Game.log/screenshot for what `close_notify`
  after V3 shows. Repeat with a network cut inside 10 s, a new entry after 1.6 s silence, and
  different declared worlds. Confirm own-character lines are one per pair plus the close count line.
