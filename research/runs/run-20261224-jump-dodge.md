---
id: run-20261224-jump-dodge
date: 2026-12-24
title: Why does the client not jump or dodge, and do others see both?
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: b617de89ad918095d59fd11fe1b1935f0d407c75099fb7932e4fa0e5733e015b
folder: .azoth/logs/runs/run-20261224-jump-dodge
findings: [finding-2026-12-24-encumbered-players-cannot-jump, finding-2026-12-24-jump-and-dodge-measured, finding-2026-12-24-inventory-turns-the-player, finding-2026-12-24-client-delay-follows-the-longest-gap]
---

## Question

Does a lighter backpack let the player jump and dodge, which states, sequences and paths follow, and
does another client show them?

## Setup

- Two private clients on one PC, 1280x720, all Low, 20 fps cap. Easy Anti-Cheat not running.
- The server gives the captured backpack without its 211 stacks with a durability.
- Probe `everfall-probe input-timeline` on both clients. Keys on A from `efm`.

## Result

| Recording | What | Result |
| --- | --- | --- |
| jd1 | first jumps and dodges | both work, the red weight warning is gone |
| jd2 | all directions | started with the A key stuck from an interrupted script; the player had run 94 s alone |
| jd3 | all directions, clean | the tables of the finding, sheathed and first weapon |
| jd4 | both weapons, five dodges in a row | the tables, and the fourth dodge fails |
| jd5 | landings and stamina recovery | lost: stopped by hand, the probe saves only at the end |

`jd1` to `jd4` ran with server build `184a389e…`, which showed neither to others.

### As the other client shows them

A runs, dodges, jumps and opens the inventory in all directions; B watches. The error is A's own place
against the place B draws, after taking out the delay.

| Recording | Server | Frames per second | Delay | Place p50 / p95 / max | Height p95 / max | Same full-body animation |
| --- | --- | --- | --- | --- | --- | --- |
| live1 | `c08bf32f…` | about 5 | 340 to 480 ms | 0.01 / 1.69 / 1.88 u | 0.26 / 0.80 u | not kept |
| live2 | first slow-client fix, hash not kept | 6 to 20 | 190 to 210 ms | 0.21 / 1.00 / 4.11 u | not kept | not kept |
| live3 | `fac8885f…` | 4 to 8 | 410 to 430 ms | 0.41 / 0.62 / 1.64 u | 0.88 / 1.90 u | 86 % |
| live4 | `24f5991f…` | 20, steady | 90 to 180 ms | 0.19 / 0.76 / 1.02 u | 0.27 / 1.06 u | 94 % |
| live5 | `b617de89…` | 20, steady | 100 to 190 ms | 0.20 / 0.66 / 0.98 u | 0.25 / 1.19 u | 91 % |

- Another game was running on the PC in live1 to live5. It explains the low frame rate, and the
  delay goes with the frame rate.
- **live1:** a client that draws less than 20 times per second repeats the same camera in several input
  frames (148 of 232 moving steps). The server took that for a player who stands. Fixed: while the
  camera stays the same the player goes on at the same pace. Replayed, p95 went from 1.69 to 0.67 u.
- **live2:** one leap of 3.74 u. The same input replayed without the client has none, and B had stopped
  drawing for 511 ms then. Not seen in live3 or live4.
- **live3:** the player dodged off a crate, fell 1.9 u, and B showed them in the air for 2.8 s. Fixed:
  a rest no longer hides a drop of more than 0.4 u. A replay of the scene is now a test.
- **inv1, inv2:** the inventory, see its finding.
- live4 has p95 0.76 u because of two places: jumping onto things on the way right, and dodging back with
  the camera against a wall. Running, dodging and jumping ahead, back and left stay within 0.2 u.
- **live5:** the server passes a step on when it arrives. `delay1-B` and `delay2-B` hold the delay B wanted
  before and after.

## Not tested

- The delay at more than 20 frames per second.
- Build `9bd8c442…`: live5 plus the split of `animation.rs` and `body.rs` and the limit of one step per
  20 ms. Only the automatic tests ran on it.
- How fast stamina comes back. Diagonal dodges, dodges out of an attack, a guard or a crouch.
- Falls (state 12, sequence 2582, then 11 / 2375) and climbing over things (state 10): seen, not
  shown to others. B shows the player standing while they fall.
- The first weapon's dodge to the right and most of its landings.
- live4 and live5 without another game running.
