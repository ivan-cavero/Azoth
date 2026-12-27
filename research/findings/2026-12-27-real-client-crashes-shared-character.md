---
id: finding-2026-12-27-real-client-crashes-shared-character
date: 2026-12-27
title: All five real-client crashes shared one character UUID and name; clean cycles used two distinct characters
status: current
replaced_by:
evidence: [static-data, inference]
builds: []
wires: []
functions: []
cards: []
runs: [run-20261226-forced-kill-returns, run-20261227-observer-crash-comparison, run-20261227-three-players]
source: world slices and Game.logs under .azoth/logs/runs/run-20261226-forced-kill-returns and run-20261227-observer-crash-comparison; event files of the 20 clean cycles
---

## A. History of the first five real-client crashes

Identity map: `11111111-1111-1111-1111-111111111111` -> `Azoth_Dev`;
`0a3b742270d3439f838b90f1e1971e2a` -> `Azoth_Dev_2` (everfall-identity).

| Event | Peer A registration | Peer B registration | Remote identity delivered | Same? | Evidence |
| --- | --- | --- | --- | --- | --- |
| crash 1: A 21:10:57 (1a) | `1111...` / Azoth_Dev | `1111...` / Azoth_Dev | actor `0a1b...`, Azoth_Dev | yes | Game.log both last name Azoth_Dev; slice has remote leave actor 0a1b to peer27000; registration lines predate slice (inferred) |
| crash 2: A 21:16:56 (1a2) | `1111...` / Azoth_Dev | `1111...` / Azoth_Dev | actor `0a1b...`, Azoth_Dev | yes | slice: registration answered 1111 for peer27000 and peer27001; enter 0a1b name Azoth_Dev to peer27000 |
| crash 3: B 21:21:57 (1a2-B) | `1111...` / Azoth_Dev | `1111...` / Azoth_Dev | actor `0011...`, Azoth_Dev | yes | slice-B: registration answered 1111 for peer27000; remote rejoin/enter actor0011 name Azoth_Dev to peer27001; B Game.log Azoth_Dev |
| crash 4: setup A (PID 6164) | `1111...` / Azoth_Dev | `1111...` / Azoth_Dev | actor `0a1b...`, Azoth_Dev | yes | setup slice both registration answered 1111; enters name Azoth_Dev to both |
| crash 5: setup B (PID 18728) | `1111...` / Azoth_Dev | `1111...` / Azoth_Dev | actor `0011...`, Azoth_Dev | yes | same setup slice and Game.logs |
| 20 clean cycles (M1/M2/B1/B2) | `1111...` / Azoth_Dev | `0a3b...` / Azoth_Dev_2 | distinct actors/names | no | every cycle event file contains names Azoth_Dev and Azoth_Dev_2; UUIDs inferred from the immutable name map (event filter omitted registration lines) |

- A and B **did share a character** in all five real-client crashes: both registered the same seed1 UUID
  `11111111-1111-1111-1111-111111111111` with name `Azoth_Dev`. In all 20 clean cycles they had distinct
  characters `Azoth_Dev` and `Azoth_Dev_2`.
- The server did not invent a default or wrong identity: where registration lines are present both V3s
  literally declared 1111; the remote actor delivered to each observer carried actor GUID 0a1b/0011 and
  name Azoth_Dev, matching the peer's registration. In the duplicated cases it was also the observer's own
  character id/name. No previous-slot-owner identity was found.
- Real crashes share with the simulated crashes: the observer and remote have the same character UUID
  `1111...` and name `Azoth_Dev` and the same outfit. They do **not** share repeated record-90 updates:
  `1a2-world-slice.log`, `1a2-world-slice-B.log` and the setup slice have 0 `remote-actor move` lines,
  while the simulated stand emits 8 record-90 updates in the first 0.57 s. Observer time since its own
  entry was ~25.7 s (A) / ~9.8 s (B) in setup and ~30 s / ~11 s in 1a2, unlike the long-idle simulated
  observer; positions were the same spawn in crashes and clean cycles. Duplicate identity/outfit is the
  only observed crash/clean separator; repeated updates remain a sim-only difference.

## B. Duplicate-character rule implemented in this worktree

> Later duplicate rule (same day): `finding-2026-12-27-reconnect-displacement-and-world-key`.
> The latest-V3-wins choice below records 08d88527 before the kick-loop fix; the crash history above stands.

- **Choice:** latest V3 registration wins for the same `(world_id, character_id)` key. A second session
  registering that key removes the existing session from `Sessions::by_peer` at once, so a reconnect inside
  the 10 s silence window wins immediately and old session close later is harmless. The world id comes from
  V3 (retained on the session from 214bf094): one worldd process serves one world today, but comparing the
  pair keeps the identity key the same as the verified cache and the future restored place, so the same
  character UUID in another world is not treated as the same live session. **Known limit with verification
  off:** the character id is declared, so any client that declares a live character's UUID can displace and
  close its owner. With ticket identity on (enforce), a session that already has a verified ticket is not
  displaced by a new unverified V3; our merged rule checks `verified.is_none()` on the loser, and the
  origin identity tests that keep the old verified owner while an unverified replay registers pass. A
  verified newcomer joining a still-live verified owner is left for the verified-session policy before
  enforce is switched on (the verified old session stays until close/silence).
- The old session is removed before the new peer is visible; the next refresh queues its `Absent` before
  any new `Present` for each observer. Inbound calls `Server::close_notify` (DTLS close_notify), removes
  the old input log, and logs `Closed: duplicate-character new_peer=<peer> transport_closed=<bool>`.
- Last replication guard in `sessions/remote.rs` `PeerState::show`: a remote player whose `character_id`
  equals `session.character_id()` is not queued; each skip increments `own_character_skips` and returns
  `remote-actor own-character actor=<hex> count=<n>`.
- Sim client: default character is the third local character
  (`character_for_instance(Some(3))`), distinct from real clients A/B; `--character UUID` chooses any
  lower-case dashed UUID (e.g. seed4 for a second sim). Config test covers default/override/invalid; the
  20 clean comparison used distinct names; integ test duplicate replacement starts two sims on the same
  default character and verifies the old closes cleanly while the new enters.

### Tests added / changed

Added worldd tests:
`duplicate_character_replacement_handles_reconnect_inside_silence_and_both_orders` (old live, new V3
inside 10 s silence with no close; both V3 arrival orders; old close before new; new first then old close),
`duplicate_registration_shows_old_leave_before_new_enter` (observer log order leave < enter; pending
queue 2), `own_character_remote_is_skipped_and_counted` (count 1 then 2; no remote view/queue), sim-client
`default_character_is_own_and_character_is_selectable`, and integration
`duplicate_character_replaces_old_session_and_closes_it`. Existing exact-byte expectations were not
changed; multi-peer test setup now registers distinct characters where two peers are meant to coexist.

## Not tested

- Live client crash after this server rule; no claim yet that B fixes the crash.
- Verified-ticket behavior beyond the unverified-newcomer guard: a verified newcomer joining a still-live
  verified owner and the ticket-replay one-active-session policy are a recorded condition before enforce is
  switched on; default off mode uses the declared V3 character id.
- Kick loop risk: if two clients on one character both auto-reconnect after server `close_notify`, latest
  V3 wins would let them displace each other repeatedly. Auto-reconnect after a ~10 s network cut is
  measured, but the client's reaction to server close_notify was not measured in these runs. Smallest
  limit if seen live: do not let a recently displaced session (or a V3 inside a short cooldown) displace
  the current winner while it is active/silent below the 10 s close.
