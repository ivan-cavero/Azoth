---
id: finding-2026-12-24-remote-state-clock
date: 2026-12-24
title: The client drops remote ALC states whose time is behind its world clock, which TimeSynchMsg 0x14f sets
status: current
replaced_by:
evidence: [decompile, live, capture, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033, 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x14f]
functions: [0x142a28270, 0x142a2bc70, 0x14485b680, 0x144874170, 0x144873bf0, 0x144872150, 0x144871ad0, 0x144873260, 0x14485c420]
cards: [codec.alc-replicated-state, msg.time-synch-0x14f]
runs: [run-20261224-two-actors-default, run-20261224-remote-state-clock]
source: run-20261224-remote-state-clock
---

## The rule

A remote actor's `ALCReplicatedState` carries a number and a time:

- state id = `idAbs * 256 + idRel` (u16).
- state time in microseconds = `timeAnchor + (timeOffsetAbs * 256 + timeOffsetRel) * 1000`.

The time is on the client's world clock. `TimeSynchMsg` (`0x14f`) sets that clock with one
u64 big endian in nanoseconds. The client plays remote states 350 ms in the past. A state
that is too old goes to `0x144873260` and is never applied.

## Measured

- Live, before the fix: the client held id 35059 and time 831069619905075 for the remote
  actor. Both are the sums above over the bytes of `0x8a_T0x8_R.bin`.
- Live: the client's clock (`0x142a28270`) was 330.85 s ahead of that time, and 6.9 s of wall
  time later it was 6.9 s further ahead. `0x144873260` ran 40 times in 2 s, once per playback.
- Live: that clock equalled the `0x14f` value the server had sent plus the 339.5 s since the
  session began. So each of our clients runs on its own clock, not on a shared one.
- Capture: `0x8a` and `0xac` carry the same actor with id +5, time +246 ms and the same
  anchor: about 20 states per second.
- Live, with the server writing a fresh id and time: `0x144873260` ran 0 times in 4 s, the
  applied id advanced (35149, then 35150), and the remote animation counter `helper+0x240`
  counted (420 in A, 546 in B; before it stayed at 2).

## Read in the pseudocode only

- `0x142a2bc70` builds the id and time; `0x144873bf0` queues the state and drops one older than
  the newest; `0x144871ad0` interpolates between two states or takes the stale path. The limit
  is read from a config object (+0x15c); its value was not read.
- `timeAnchor` is member 40 and `idAbs` is member 25 by the card's numbering. The bit table in
  `finding-2026-10-26-alc-delta-format-measured` is one lower from member 11 on.

## Still hidden

The body is still not drawn: `cf0` keeps bit 0x2000. `0x14485c420` returns 1 for it. Of its two
inputs, bit 14 of the word at state+0x450 is 0, and the ready byte `CCCharInstance+0xd50` is 0,
which is the one that hides it. Only `0x146e62ec0` sets that byte, and it does not run for the
remote body.

## Not known

- The epoch of the world clock, and how it relates to `time_of_day` in `0x1096`.
- What the other ALC times (`slayerSeqTimeRel/Abs`) mean. We still send them as captured.
