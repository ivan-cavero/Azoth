---
id: finding-2026-12-24-slayer-state-chooses-the-motion
date: 2026-12-24
title: The slayer state and sequence of layer 0 follow what the player does
status: current
replaced_by:
evidence: [decompile, live, capture, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033, 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: []
functions: [0x142a2bc70, 0x142a2cbc0, 0x146083e80, 0x14608b2b0, 0x14608c480, 0x14608d770, 0x14087b030, 0x14087aa70]
cards: [codec.alc-replicated-state]
runs: [run-20261224-local-pose-timeline, run-20261224-remote-run]
source: run-20261224-local-pose-timeline
---

## What it means

The client runs a script called `player` with four layers. Each layer has a state (what the
player is doing) and a sequence (which animation plays). Layer 0 is `FullBody`, the whole body.
`ALCReplicatedState` carries the four layers, so it can tell another client which animation to play.

We kept sending the captured standing layer, and the body slid. With the state, sequence, start,
time and rotation of a run, a remote body runs (`run-20261224-remote-run`).

## Measured live, local player

| Motion | State | Sequence |
| --- | --- | --- |
| Standing | 30 `StateIdle` | 1080 `Idle` |
| Starts to run, about 1.35 s | 25 `StateSprint` | 2793 `Sprint_Start` |
| Runs | 25 `StateSprint` | 3049 `Sprint` |
| Stops running, about 1.35 s | 26 `StateNav` | 1404, no name |
| Moves backwards | 26 `StateNav` | 2421 `Strafe` |
| Stops moving backwards, about 0.35 s | 26 `StateNav` | 1373, no name |

Names come from the CRC32 of the lowercase name, held in the client's memory, matched against
the client's strings and the fragment names in its game files. 31 of the 46 states match a name.
Only 25, 26, 30 and 44 (`StateUpperBody`, layer 1) were seen in use.

## The fields

- `slayerStateId`, `slayerSequenceId`: the number plus 1. 0 means none (pseudocode, and the live
  numbers agree with the captured bytes).
- `slayerStateIdStarted`: the state id (`idAbs * 256 + idRel`) at which the script state began.
  In `0x8a_T0x8_R.bin`: 35059 - 30583 = 4476 states, 223.8 s at 20 per second, and the sequence
  time there is 223.8 s.
- `slayerSeqTimeAbs`: seconds since the sequence began, a big-endian half float. Read in the
  instructions of `0x14087b030`.
- `slayerSeqTimeRel`: a small correction to it; 127 is zero. One step is about 1/64 s. This is
  inferred from two captured states, and the exact scale was not read.
- `rotation`, `lookDir`: a quaternion in 1 to 4 bytes, `0x14087aa70`. Flag byte: bit 0 means the
  omitted component is negative; bits 1 to 4 mean x, y, z, w is zero and not sent; bits 5 and 6
  give the omitted, largest component. Each sent byte is `v * sqrt(2) / 255 - 1 / sqrt(2)`.
- Forward for the body is `(-sin yaw, cos yaw)`. Inferred: one capture agrees within 0.2 degrees.

## Read in the pseudocode only

- `0x142a2bc70` decodes the layers and `0x142a2cbc0` applies them to the actor.
- `0x146083e80` sets them in the script: `0x14608c480` changes the state and `0x14608d770` the
  sequence. With the same sequence it only writes the time.
- `0x14608b2b0` updates the script instance.

## Not known

- The names of 1404, 1373 and 15 states, and the states of jumping, dodging and fighting live.
