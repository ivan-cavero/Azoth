---
id: finding-2026-12-27-remote-enter-differences
date: 2026-12-27
title: Simulated remote entry differs from a retail remote in character identity, standing height updates and gear; entry-alone crash points at the first 0.6 s
status: current
replaced_by:
evidence: [static-data, inference]
builds: []
wires: [0x8, 0xa4]
functions: []
cards: []
runs: [run-20261227-three-players, run-20261227-observer-crash-comparison]
source: origin/main 2008f40f; deterministic RepSession runs and logs in .azoth/logs/runs/run-20261227-leave-crash-isolation (read only)
---

## Measured

### Enter-only trial, bytes sent to observer A (peer 127.0.0.1:27000)

`crash-enteronly-T1-world-slice.log`, A is idle in world, simulated player enters at
`06:21:48.032719Z` (actor `0a1b2c3d4e5f60718293a4b5c6d7e8f9`, x=9343.642 y=2786.733
z=85.861, name `Azoth_Dev`). From the enter to the first crash-handler line
(`probe-enteronly-T1.txt`: `werfault=1` at `06:21:48.606`, +0.573 s) A received:

- `06:21:48.034207Z` datagram 33 B = `0xa4` ClientAddEntry (16-byte actor).
- `06:21:48.037587Z` datagram 678 B = record 90 (first remote state).
- `06:21:48.0606`..`06:21:48.0856` local record-1 burst: six 1114 B chunks + one 587 B.
- `06:21:48.0942Z` 678 B record 90 (remote move, z=85.851); `0.1341` 678 B (z=85.847);
  `0.1944` 678 B (z=85.845); `0.2349` 678 B; `0.2946` 678 B; `0.3101`..`0.3352`
  local burst six 1114 B + one 587 B; `0.3371` 678 B; `0.3943` 678 B; `0.4342` 678 B;
  `0.4943` 678 B; `0.5134` 17 B and `0.5199` 25 B (non-remote local plan/heartbeat);
  `0.5346` 678 B; `0.5606`..`0.5860` local burst; `0.5941` 678 B. No stop list and no
  `0xa8` in this trial.
- `remote-actor move` lines for the sim occur every 40-80 ms while standing; z decreases
  from 85.861 to 85.844 (3-decimal log; actual floats change each input). Real B and A idle
  in the earlier slice have 0 `remote-actor move` lines (measured count, same 60 s file).

### Record 90 rendered fields, sim C vs real B (deterministic template + actual outfits)

Rendered through `PostV3Ladder::remote_actor_chunks` with the committed remote template,
actual wardrobe files from `D:\Dev\Azoth\.azoth\wardrobe` and B/C values from the logs.
Both records have 16 fragments in the captured key/type order, 1 record with record id 90,
same replication sequence spacing. They are valid, finite, unit-quaternion encodings.

| Field | Sim C (`Azoth_Dev`) | Real B (`Azoth_Dev_2`) | Retail capture `0x8a_T0x8_R.bin` |
| --- | --- | --- | --- |
| typed payload | 664 B | 652 B | bundle body 678 B (no VLQ) |
| actor id | `0a1b...e8f9` | `0a1b...e8f9` in two-actor run | `84515ae9...460c0e` |
| character id | `11111111111111111111111111111111` | `0a3b742270d3439f838b90f1e1971e2a` | `19a85603af484733bd66cfe03bfafb41` |
| character name | `Azoth_Dev` | `Azoth_Dev_2` | `C4r1osG` |
| platform account/type | 0 / 1 | 0 / 1 | 842839397579894414 / 14 |
| level | 64 | 64 | 69 |
| player fragment | 57 B (48+9) | 59 B (48+11) | 55 B (48+7) |
| paperdoll fragment | 158 B, 8 visible slots + shield, delta 6 | 142 B, 7 visible slots, delta 6 | 174 B, 9 slots, delta 7; 4 trailing bytes unmodelled |
| paperdoll maps | group 4 member 0x1f, sheathe 0x3f000200 attach 0 active 0x9000000 | same maps | group 4 member 0x1f, same maps |
| ALC fragment | 105 B | 107 B | 108 B |
| position/height | x=9343.642 y=2787.013 h=85.861 in three-player stand; enter-only y=2786.733 h=85.861 | x=9343.642 y=2786.733 h=87.487 | x=9346.524 y=2719.208 h~82.69 |
| rotation/look | yaw 0, flags 110/58, 0 sent bytes each | yaw -2.6885, flags 71/57, 1 byte each | flags 70/17, 1/2 bytes |
| state_id / started / seq | 35059 / 35059 / 0 s in fresh sample | same in synthetic sample; real Body started earlier | 35059 / 30583 / 223.8 s |
| layers | full 30 seq1080, upper 44 none | same | full 30 seq1080, upper 44 none |
| world_pos_rel | [127,127,127] | [127,127,127] | [157,12,130] (0x7f is zero offset per card) |

Quaternions are unit after the packer's omitted-component reconstruction: C rotation
`[0,0,0,1]` (flags 0x6e), look `[0,1,0,0]` (0x3a); B rotation `[0,0,-0.974,0.225]`
(0x47, one byte), look `[0.437,-0.899,0,0]` (0x39, one byte). The ALC length differences
are exactly the 1-3 zero-component quaternion bytes not sent.

### Reliable records around a leave, deterministic RepSession

Observed with `RepSession::with_journal`, periodic local stream paused, B/C queued as
`Present`, then `Absent` (deterministic test; encoded record payload sizes in parentheses):

- A+B, B leaves: `0xa4` B -> record 90 slot 90 (652 B) -> stop-list state bundle
  (record 1, `stops=[90]`, 18 chunks with captured journal) -> `0xa8` B. Later record 90
  has record id 90? No, after leave only local/heartbeat until no remote; in three-actor case
  below the remaining actor refreshes.
- A+B+C, C leaves: B slot 90, C slot 91; `stops=[91]`, record 1 before `0xa8` C;
  later record 90 of B stays record id 90 (no C).
- A+B+C, B leaves: B slot 90, C slot 91; `stops=[90]` before `0xa8` B; later only C
  refreshes record id 91.
- C leaves and returns (two actors): `stops=[90]` state bundle (18 chunks) -> `0xa8` C
  -> `0xa4` C -> record 90 slot 90 (reuses freed slot); no stop list names B or local
  A; slots 90/91 are unique; stop bundle precedes `0xa8` by one chunk gap (4 ms).
- After a leave, no record 90 carries the removed actor; the surviving actor's record id
  and sizes stay unchanged; heartbeat record payload is 13 B; periodic record-1 burst stays
  7 chunks (6 x 1100 + last 570), independent of actor count; stop lists are empty again.
- In live worldd logs the stop-list datagram size differs by observer (A 867 B / B 825 B),
  because it carries the observer's own paperdoll/backpack, not the removed actor's.

## Differences ranked by suspicion for the enter-only crash

1. **Duplicate character identity between C and A (measured).** Sim C declares the fixed
   `11111111-...` character UUID; A is also `Azoth_Dev` / `11111111-...` (Game.log
   `Player Name: Azoth_Dev`). Real B is `Azoth_Dev_2` / different UUID. Thus C's record 90
   has A's own character UUID and name, and the same gear outfit; a real distinct client
   would have a different character UUID/name/outfit. Experiment: give sim a distinct
   character UUID (seed2/B-like) and repeat enter-only; or make B use A's UUID in a real
   A+B pair and compare. Also check one-active-character rule (not yet enforced).
2. **Standing height changes cause repeated record 90 updates, real idle B had none
   (measured).** Sim C's first input frames have increasing IDs and a fixed camera height;
   Body settles height over the first 40 steps, so worldd logs `remote-actor move` and sends
   a fresh record 90 every ~50 ms (8 updates in 0.57 s). Real B's idle logs show 0 moves and
   one record 90 only. Experiment: make sim repeat the same frame id (or hold height) while
   standing and repeat enter-only; count updates and crashes.
3. **Height/pose/position values differ from real B (measured).** C z starts 85.861
   (settling to 85.844) vs B 87.487; C camera yaw 0 vs B -2.6885; C camera x/y
   (9344.1416, 2783.7327) vs B (9341.4336, 2790.1025); record 90 rotation/look flags and
   position y differ. Quaternions are unit; no non-finite values seen. Experiment: replay
   real B camera frame values/yaw into sim and repeat.
4. **Gear/paperdoll arrays differ from real B (measured).** C has 8 visible slots
   (including shield slot 27, numbers 17898,25734,17660,18114,12470,25731,25729,25725);
   B has 7 (16563..16579,16291,25325). Both are valid local wardrobe outfits, but C's is
   A's outfit. Experiment: set sim's character/outfit to B's and repeat.
5. **Retail-vs-server fields common to B and C (measured, lower suspicion).** platform
   account 0/type1 vs retail 842839.../14; level 64 vs69; capture paperdoll has 9 slots and
   4 trailing bytes not in `CodecRemotePlayerPaperdoll`; player/gear packet lengths differ
   from retail; `worldPosRel` is zero offset [127;3] vs capture [157,12,130]. Since real B
   enters cleanly with the same fields, these are not sufficient by themselves.
6. **Leave records (measured; now lower priority).** When a leave happens, stop list names
   exactly the leaving actor's slot, precedes `0xa8`, and surviving actors keep their ids;
   no wrong actor/B/local alias was found in the byte path. Entry-only crash shows leave is
   not required.

## Inferred

- The first 0.6 s after C's enter contains a valid 0xa4 + record 90 plus repeated record 90
  updates. The strongest controllable difference from clean real-B entry is duplicate
  `character_id`/`Azoth_Dev` identity (C == A); the strongest wire-volume difference is the
  20 Hz stream of idle height updates caused by sim frame IDs. A client crash in this window
  is consistent with either; the duplicate character UUID is the first experiment because a
  real third client in this setup would not duplicate A's character.

## Not tested

- No live client, no LLDB debugger or dump parsing here. No experiment with a distinct
  character UUID or held frames yet; ranked experiments above are for the live agent.
