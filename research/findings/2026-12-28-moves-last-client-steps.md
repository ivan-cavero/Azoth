---
id: finding-2026-12-28-moves-last-client-steps
date: 2026-12-28
title: A client steps exactly every 50 ms, so moves must be timed by its step numbers and not by when messages arrive
status: current
replaced_by:
evidence: [live, inference]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x635]
functions: []
cards: [msg.action-list-receive-input-from-client]
runs: [run-20261228-weapon-observer-live, run-20261228-weapon-observer-live2]
source: offline replay of recorded scenes with made-up arrival times on 2026-12-28; no client or server ran
---

## Question

Why does 20 ms of network jitter put a player elsewhere for others, and which clock avoids it?

## Answer

Frames are 49.98 to 50.001 ms apart by number in five recordings. A dodge or a swing lasts a whole number of them. The server's clock followed the
arrival instead, so a move could end a step early or late, and the player ended elsewhere. Counting the client's steps removes that.

## Rule

- Each frame adds 50 ms for each step its number went on.
- The clock never runs more than 250 ms ahead of the server's time. A step that cannot have happened yet is not taken, so a client that counts twice
  as fast, or leaves numbers out, gains at most those 250 ms.
- It is set only by whole steps: when a second of messages is two steps early or late, or at once when a message is over 1 s late.

## Replay

Part of the time, in percent, in which a standing player is over 0.5 m from the owner. Mean of three seeds, scenes alone and one after another, and
in brackets the worst of these. Base is `0c50ddde`, reviewed `94d7f1ec`, now `48015b80`. Client B was held back, except where
[the path](2026-12-28-owner-path-in-moves.md) says otherwise.

| Arrival | Version | Run 1 A | Run 1 B | Run 2 A | Run 2 B |
| --- | --- | ---: | ---: | ---: | ---: |
| none | base | 3.8 (6.0) | 2.0 (2.0) | 41.1 (56.6) | 36.1 (57.2) |
| none | reviewed | 0.4 (0.4) | 0.0 (0.0) | 0.0 (0.0) | 0.2 (0.2) |
| none | now | 0.4 (0.4) | 0.0 (0.0) | 0.0 (0.0) | 0.2 (0.2) |
| 0-16 ms | base | 4.0 (6.6) | 2.1 (2.2) | 41.2 (56.7) | 34.5 (59.3) |
| 0-16 ms | reviewed | 0.7 (0.8) | 0.1 (0.2) | 4.4 (17.0) | 9.0 (37.7) |
| 0-16 ms | now | 0.4 (0.4) | 0.0 (0.0) | 0.0 (0.0) | 0.2 (0.2) |
| 0-20 ms | base | 4.7 (7.7) | 2.2 (2.4) | 36.2 (56.0) | 36.5 (57.2) |
| 0-20 ms | reviewed | 1.3 (1.5) | 0.5 (0.7) | 9.4 (34.8) | 24.8 (54.0) |
| 0-20 ms | now | 0.4 (0.4) | 0.0 (0.0) | 0.0 (0.0) | 0.2 (0.2) |
| 0-40 ms | base | 6.0 (11.4) | 2.4 (2.8) | 31.7 (47.0) | 35.4 (57.9) |
| 0-40 ms | reviewed | 3.4 (7.6) | 5.2 (26.2) | 20.2 (31.7) | 21.0 (49.1) |
| 0-40 ms | now | 0.4 (0.4) | 0.0 (0.0) | 0.0 (0.0) | 0.2 (0.2) |
| 0-60 ms | base | 5.6 (8.5) | 2.4 (2.6) | 36.1 (55.3) | 38.9 (57.8) |
| 0-60 ms | reviewed | 3.2 (6.7) | 5.4 (27.2) | 14.4 (24.4) | 20.2 (41.5) |
| 0-60 ms | now | 0.4 (0.4) | 0.0 (0.0) | 0.0 (0.0) | 0.2 (0.2) |
| 0-100 ms | base | 5.0 (8.3) | 2.3 (2.4) | 37.4 (58.7) | 37.3 (58.7) |
| 0-100 ms | reviewed | 3.3 (7.0) | 0.7 (0.8) | 20.5 (36.9) | 21.2 (57.2) |
| 0-100 ms | now | 0.4 (0.4) | 0.0 (0.0) | 0.0 (0.0) | 0.2 (0.2) |
| 2 % late by 100-200 ms | base | 3.8 (6.0) | 2.0 (2.0) | 41.1 (56.6) | 36.5 (57.2) |
| 2 % late by 100-200 ms | reviewed | 0.4 (0.4) | 0.0 (0.0) | 0.0 (0.0) | 0.2 (0.2) |
| 2 % late by 100-200 ms | now | 0.4 (0.4) | 0.0 (0.0) | 0.0 (0.0) | 0.2 (0.2) |
| the same, and all behind them wait | base | 4.0 (6.4) | 2.0 (2.0) | 41.2 (56.7) | 34.7 (59.3) |
| the same, and all behind them wait | reviewed | 1.3 (5.2) | 0.0 (0.0) | 1.4 (4.4) | 0.2 (0.2) |
| the same, and all behind them wait | now | 0.4 (0.4) | 0.0 (0.0) | 0.0 (0.0) | 0.2 (0.2) |
| as before, 100-600 ms | base | 5.0 (7.6) | 3.6 (5.5) | 41.7 (62.6) | 33.4 (56.5) |
| as before, 100-600 ms | reviewed | 3.8 (6.7) | 3.0 (5.6) | 24.6 (56.2) | 29.3 (43.7) |
| as before, 100-600 ms | now | 0.4 (0.4) | 0.0 (0.0) | 0.0 (0.0) | 0.2 (0.2) |
| 1 % lost | base | 3.8 (6.0) | 2.0 (2.1) | 40.8 (56.6) | 36.5 (57.3) |
| 1 % lost | reviewed | 0.4 (0.5) | 0.0 (0.1) | 0.0 (0.0) | 0.2 (0.2) |
| 1 % lost | now | 0.4 (0.4) | 0.0 (0.0) | 0.0 (0.0) | 0.2 (0.2) |
| 10 pictures a second | base | 6.7 (7.1) | 6.9 (8.2) | 27.4 (35.5) | 41.5 (59.9) |
| 10 pictures a second | reviewed | 3.0 (5.2) | 13.6 (26.4) | 11.5 (11.5) | 40.8 (55.7) |
| 10 pictures a second | now | 3.0 (5.2) | 13.6 (26.4) | 11.5 (11.5) | 40.8 (55.7) |
| 5 pictures a second | base | 6.8 (7.2) | 7.3 (8.6) | 26.9 (42.8) | 44.4 (62.7) |
| 5 pictures a second | reviewed | 2.2 (2.8) | 0.5 (0.5) | 11.9 (11.9) | 34.9 (49.7) |
| 5 pictures a second | now | 2.2 (2.8) | 0.5 (0.5) | 11.9 (11.9) | 34.9 (49.7) |

Two jumps back are left, both at 0-100 ms in run 1 A.

**The slow clients are another matter.** They are as far off without jitter, and the new clock does not change them. Run 1 B at 10 pictures a second is
worse than the base (13.6 %, was 6.9). See [pending](../pending/slow-client-place.md).

## Server consequence

`server/crates/everfall-world/src/body/clock.rs`. Tests: `a_move_goes_as_far_and_as_long_however_late_its_frames_come`,
`a_client_that_counts_faster_gains_no_time`, `a_pause_and_a_leap_in_the_numbers_do_not_stop_the_player`.

## Not measured

- Real jitter: the arrival times are made up, evenly spread.
- What the other client shows when a step arrives before its time. It is sent as just happened.
