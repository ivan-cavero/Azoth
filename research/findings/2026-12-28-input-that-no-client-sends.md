---
id: finding-2026-12-28-input-that-no-client-sends
date: 2026-12-28
title: Finite but absurd angles in 0x635 stopped the server, and a leap after 550 ms of silence was never judged
status: current
replaced_by:
evidence: [inference, live]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x635]
functions: []
cards: [msg.action-list-receive-input-from-client]
runs: [run-20261228-weapon-observer-live2]
source: independent review of local/weapons and tests on 2026-12-28; no client or server ran
---

## Question

What can a client put into its input that harms the server or lets it go where it likes?

## Answer

Two things, both closed now and both tested through our own code only.

1. **A crash.** A yaw of 3e38 and then -3e38 are both finite, so the reader took them. The turn between them is not: the place became
   "not a number" and the next swing of a greatsword panicked in `f32::clamp`. This was new in `local/weapons`, never in main.
2. **Free leaps.** This one is older. The speed check looks at the last 500 ms. After 550 ms without a claim it had no sample left, so a leap of
   45 m passed as the first one. Five of them made 221 m without a violation. Only the 50 m limit for one step held.

## What real clients send

| Value | Furthest recorded | Bound | Why there |
| --- | ---: | ---: | --- |
| yaw | 3.1407 | 3.2 | the client ends it at half a turn |
| pitch | 0.4042 | pi / 2 | straight up or down |
| camera x and y | 9,352.57 and 2,806.94 | 0 to 65,536 | the window of the movement block; the ground of the world ends at 14,336 m |

Yaw and pitch are from 7.7 million logged inputs. **No recording has a player who looks far up or down**, so the bound of the pitch is geometry
and not a measurement. The camera is at the origin while the world loads, so that must stay allowed.

## Server consequence

- `input_frame.rs` refuses such a frame, and with it the whole message, since the frames after it depend on it. The same happens to an input with
  an unknown layout: the body stays where it was, the log gets one line, nothing counts as a violation, and the session goes on. Whoever sends
  these only stops their own player. Real clients repeat five frames in each message, so a single bad one costs up to five messages.
- `Body` skips such frames by itself too, and no clamp in it takes a bound that comes from the client.
- `everfall-sim` keeps the sample before the new one, however old. A silence of 5 s allows what 5 s of running allow, still at most 50 m.

Tests: `a_datagram_with_a_wild_look_or_place_is_refused_and_the_player_stays`, `no_frames_stop_the_sessions_or_leave_a_player_nowhere`,
`no_frame_makes_the_body_panic_or_puts_the_player_nowhere`, `a_look_or_a_place_no_camera_has_is_refused`,
`a_leap_after_a_silence_is_judged_over_the_silence`, `a_leap_after_each_silence_is_refused`, `a_cut_a_return_and_a_slow_client_are_no_violation`.

## Not measured

- A real client that looks straight up or down.
- A player who runs through a cut of 5 s is up to 1.8 m off afterwards in the test, until they move or turn.
- A new session may still begin up to 50 m from the spawn: its first claim has nothing to be judged against but that limit.
