---
id: run-20261226-live-stop-removal
date: 2026-12-26
title: Does the observer drop the remote body, name and slot on leave and get it back once on return?
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 1dc90a245c6b3a77ef90b77b1444c00ac70a548ae404cbf542293e46ec219a46
folder: .azoth/logs/runs/run-20261226-live-stop-removal
findings: [finding-2026-12-26-stop-list-removes-the-remote-player]
---

## Question

When a remote player leaves by distance or by closing, does the other client stop drawing its body and name
and free its entity, and does the player come back once, complete, on return? It would be wrong if the body, the name or
the slot stayed, or if a second one appeared.

## Setup

- Debug `everfall-worldd` with the stop list in the state bundle and one interest id per remote actor.
  Clients A and B, Easy Anti-Cheat stopped, all times UTC.
- New read-only probe `everfall-probe actor-slots`: counts the state bundle handler `0x14175dbe0`, stop handler
  `0x141734880`, GDE removal `0x14178fbc0`, record dispatcher `0x141718de0` and, as a control, a frame function
  `0x14486e6f0`. Every 200 ms it reads which slots (1 and 90 to 127) hold an actor. It compares the live bytes with the
  file before each hook. Measured rates: 24 to 30 calls per second.
- Last test only: a server that starts at id 127 instead of 90,
  `d917e50ccff1e09b9e37b54dad0f6fc641dadfaf46310f0636bca16164e3f9f6`. The code was then restored and built again as
  `8974d5049f3fcd530332ecc8ed05210a0581688e17d8d5b629a86890ad4ae7e6`; that last binary passed the tests and was not run live.

## Result

17 departures, 17 returns, no ghost and no copy. In the 15 departures with a probe, the slot was empty after the
leave and held the same actor after the return. The other two were checked only in pictures.

| Observer | Leave | Server leave | Stop in the client | Returned | Notes |
| --- | --- | --- | --- | --- | --- |
| A | distance R1 | 14:08:02.797 | slot empty | 14:11:02.943 | 180 s outside |
| A | distance R4 | 14:25:06.388 | slot empty | 14:25:14.367 | A was walking and was not moved back |
| A | distance R5 | 14:25:55.629 | slot empty | 14:26:03.269 | |
| A | distance R6 | 14:34:09.180 | no probe | 14:40:31.969 | 383 s outside |
| A | distance R8 | 14:43:17.972 | 14:43:18.004 | 14:43:22.372 | 4.4 s outside |
| A | silence, B back at the menu | 14:46:43.636 | 14:46:43.674 | 14:54:23.344 | `Closed: silent for 10 s` |
| A | `efm close` C2 | 15:01:25.972 | 15:01:25.995 | 15:02:14.233 | |
| A | `efm close`, near | 16:26:55.908 | 16:26:55.927 | 16:27:47.988 | |
| A | `efm close`, id 127 | 16:30:55.399 | 16:30:55.434 | 16:31:46.419 | |
| B | `efm close` C1 | 16:03:07.435 | 16:03:07.465 | 16:04:00.236 | |
| B | `efm close` C2 | 16:04:19.076 | 16:04:19.117 | 16:05:12.876 | |
| B | distance R1 | 16:12:56.980 | 16:12:57.020 | 16:14:17.421 | 80 s outside; B was walking in all five |
| B | distance R2 | 16:15:11.621 | 16:15:11.672 | 16:15:19.582 | |
| B | distance R3 | 16:16:13.682 | 16:16:13.722 | 16:16:21.922 | |
| B | distance R4 | 16:17:16.123 | 16:17:16.173 | 16:17:24.723 | |
| B | distance R5 | 16:18:18.783 | 16:18:18.824 | 16:18:27.823 | |
| B | `efm close`, near | 16:25:10.246 | no probe | 16:26:07.407 | |

- The stop reached the client 19 to 51 ms after the server's leave line. The GDE removal followed in the same or the
  next millisecond, always called from the stop handler. No hook errors.
- Pictures from a still camera: B draws A 21 ms before the leave line and not 0.6 s later (`close-near-out0`, `-out1`).
  A does not draw B 0.9 s after the leave (`close2-A-out2`).
- The slot id is used again after a return, and the occupied slots did not grow: 1 and 90 at the end of each direction.
- After the last returns the other player has its name, shield and weapon, and an attack shows in both clients.
- The observer kept its gear and place. No client crashed. Game.log has no error about the stop.
- Before the change the same exits left the body at +38.75 s and +161.25 s
  ([close](run-20261226-live-close-rejoin.md), [distance](run-20261226-live-range-exit.md)).

Read these with care: the first rounds of each direction never left the radius (blocked by street props) and are not
counted. In the distance pictures of B the small figure at the gate is a guard, present also while A is in range.
A went to the menu once from inactivity; its session closed by silence.

## Photos

- close-near-out0.png, close-near-out1.png: B's view, before and after A closes, same camera.
- close-near-back.png: the old place is empty after A came back elsewhere.
- close2-A-before.png, close2-A-out2.png, close2-A-back.png: A's view of B.
- close2-attack.png: the same attack in both clients after a return.
- id127-before.png, id127-out.png, id127-back.png: the same with interest id 127.
- A-R1-f11.png, A-R1-f12.png: B leaves by distance, 0.3 s apart.

## Not tested

- Three players at once in the game. A unit test covers two remote actors for one observer; live, ids 90 and 127 work alone.
- A process killed by force and a network cut. The silence path was seen once, with the client at the menu.
- The jump picture after a return does not show whether both were in the air.
- Client memory was not measured from cycle to cycle, only the occupied slots.
- The stock client, and what the official server did.
