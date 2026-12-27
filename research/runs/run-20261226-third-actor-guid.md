---
id: run-20261226-third-actor-guid
date: 2026-12-26
title: Is actor GUID 1b2c3d4e5f60718293a4b5c6d7e8f90a itself what stalls a client at WaitingForPlayerSpawn?
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 9c0699b19858df50c6d2bef0136e6e923eec7fe675a15b1d33095ce1c466f4a8
folder: .azoth/logs/runs/run-20261226-third-actor-guid
findings: []
---

## Question

Does the actor GUID 1b2c3d4e5f60718293a4b5c6d7e8f90a itself stop a client at
WaitingForPlayerSpawn, or was it client B / its instance?

## Setup

- Same private-patched client 97f17df3... and worldd 9c0699b1... (rebuilt from server/).
  EAC absent. EFM_AGENT=live-tarka. All times UTC. That worldd build had uncommitted
  changes and is not in origin/main; finding-2026-12-26-three-actor-ladder-identity-diff
  is not in origin/main either.
- Read pending actor-guid-black-load.md and third-actor-entry-stuck.md.
- Services gateway 7064, caddy 3824 kept; world restarted per round with
  EVERFALL_PEER_ACTORS in the efm shell environment. Round 1 world PID 11888.

## Result

### Round 1: actor list 1b2c,0011; A enters first, then B

- World restarted with EVERFALL_PEER_ACTORS=1b2c3d4e5f60718293a4b5c6d7e8f90a,001122...;
  world log armed ladders for both actors; world PID 11888, hash 9c0699b1....
- **A:** started 22:35:50.151Z fresh PID 12044; `efm enter A` called 22:35:53.140Z.
  World `22:36:24.9668092Z session actor=1b2c3d4e5f60718293a4b5c6d7e8f90a (peer 127.0.0.1:27000)`.
  A Game.log: `22:36:25.326 LevelInfoChanged`, `22:36:25.476 Calling clientContext->Initialize`,
  `22:36:25.497 WaitingForPlayerSpawn`, `22:36:26.087` GridTracking facade RMI error; no
  GDERenderManager Init/Player Actor/spawn. Client timeout
  `22:38:25.759 State(WaitingForPlayerSpawn) is timeout`, `connection_player_timeout`,
  state Disconnected. Enter call returned at 22:38:25.850Z after 152.7 s (45.2 s launch +
  world load + 120 s timeout). Last state: stage disconnected (error 52 popup). Picture
  `r1-A.png` (loading logo at timeout), log `r1-A-Game.log`, outputs r1-A-*.txt.
- **B:** started 22:42:11.012Z fresh PID 20204 (A still running at disconnected); enter
  called 22:42:13.639Z. World `22:42:45.8547155Z session actor=00112233445566778899aabbccddeeff
  (peer 127.0.0.1:27000)`. B Game.log `22:42:46.219 LevelInfoChanged`,
  `22:42:47.971 GDERenderManager Init()`, `22:42:47.993 Player Actor: 0011...`,
  `22:42:48.026 player spawn succeeds, in game`. InGame in 45.2 s after launch (45.6 s
  enter call); last state in_world at (9343.196, 2787.624). Picture `r1-B.png`, log
  `r1-B-Game.log`. A got 1b2c and stalled; B got 0011 and entered. 1b2c is not safe for A.

### Round 2: same actor list 1b2c,0011; entry order reversed (B first, then A)

- Closed both, restarted world with same EVERFALL_PEER_ACTORS (world PID 21704, same binary
  and hash); armed ladders for 1b2c and 0011.
- **B:** fresh PID 15976 started 23:00:31.738Z, enter called 23:00:35.284Z. World
  `23:01:05.6244283Z session actor=1b2c3d4e5f60718293a4b5c6d7e8f90a (peer 27000)`.
  B Game.log: `23:01:05.983 LevelInfoChanged`, `23:01:06.134 Calling clientContext->Initialize`,
  `23:01:06.152 WaitingForPlayerSpawn`, no GDERenderManager Init/Player Actor/spawn;
  `23:03:06.373 State(WaitingForPlayerSpawn) is timeout`, `connection_player_timeout`.
  Enter returned 23:03:06.565Z after 151.3 s; stage disconnected (error 52 popup). Picture
  `r2-B.png`, log `r2-B-Game.log`. B with 1b2c stalled.
- **A:** fresh PID 24512 started 23:11:17.485Z, enter called 23:11:19.566Z. World
  `23:11:46.9671216Z session actor=00112233445566778899aabbccddeeff (peer 27000)`.
  A Game.log `23:11:47.331 LevelInfoChanged`, `23:11:48.279 GDERenderManager Init()`,
  `23:11:48.298 Player Actor: 0011...`, `23:11:48.325 player spawn succeeds, in game`.
  InGame in 37.5 s after launch (38.6 s enter call); last state in_world at
  (9343.984, 2786.006). Picture `r2-A.png`, log `r2-A-Game.log`. A with 0011 entered.
- Both clients stalled when holding 1b2c and entered when holding 0011, so the GUID value
  matters, not client B's instance. Round 3 narrows the byte.

### Round 3: single-property GUIDs from working 0011 (fresh A, one entry each; 4 entries)

| Variant | GUID | Change from working 001122...eeff | A PID | Result | Last state |
| --- | --- | --- | --- | --- | --- |
| V1 | 00112233445576778899aabbccddeeff | version nibble byte6 high 6->7 only | 2992 | InGame 38.9 s; session 23:14:49.417Z | in_world (9343.984,2786.006), `r3v1-A.png` |
| V2 | 00112233445566778899aabbccddee0f | last byte high nibble f->0 only (ff->0f) | 16952 | InGame 38.7 s; session 23:17:18.851Z | in_world, `r3v2-A.png` |
| V3 | 00112233445576778899aabbccddee0f | version nibble 6->7 AND last byte ff->0f | 21768 | InGame 39.1 s; session 23:23:04.856Z | in_world, `r3v3-A.png` |
| V4 | 00112233445566778899aabbccddee0a | last byte value ff->0a (low nibble f->a after V2) | 8884 | InGame 39.0 s; session 23:28:12.286Z | in_world, `r3v4-A.png` |

All four entered with GDERenderManager Init, Player Actor and spawn (logs
`r3v1-A-Game.log`..`r3v4-A-Game.log`, outputs r3v*-A-enter.txt; world restarted per
variant, PIDs 9056, 1964, 15984, 22988). None reproduced the stall. Neither the suspected
odd version nibble, nor last byte high nibble 0, nor both together, nor last byte 0a is
enough to stall. The property inside 1b2c is another byte/combination, or a GUID property
not yet tested.

### Restore and final state

- Closed A and B; unset EVERFALL_PEER_ACTORS; restarted world default (armed 0011 and
  0a1b); then stopped gateway (7064), world (17688), caddy (3824) to match the initial
  state found (services stopped, clients closed). Final efm status: A-D all running false,
  no probe, no NewWorld/everfall processes. Worldd hash 9c0699b1...; client 97f17df3....

## Not tested

- Which remaining byte or combination of 1b2c causes the stall; all 4 single-property
  variants entered. Variants were entered with fresh A only; 1b2c itself was seen in both
  A and B in rounds 1-2. Stock client, other GUIDs, no code changed and no probe used.
