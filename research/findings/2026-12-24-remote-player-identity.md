---
id: finding-2026-12-24-remote-player-identity
date: 2026-12-24
title: What gives another player its name, level and look
status: current
replaced_by:
evidence: [decompile, capture, live, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033, 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x8]
functions: [0x146713160, 0x1417b5080, 0x14087ac50, 0x14087a570, 0x14087af30, 0x1417b4c20]
cards: [codec.remote-player-identity, codec.remote-player-level, codec.remote-player-paperdoll, codec.player-component-replicated-state, codec.player-account-in-probation]
runs: [run-20261224-remote-identity]
source: run-20261224-remote-identity
---

## The rule

A state sorts its members into groups. One group goes only to the player itself and another
goes to everybody. A remote player (record 90) carries the public groups:

| Fragment | Key / type | What it gives |
| --- | --- | --- |
| `PlayerComponentReplicatedState`, group 2 | 9 / 3935 | character id, name, home world, connected, platform account |
| `ProgressionComponentReplicatedState`, group 0 member 0 | 70 / 899 | the level minus one, u32 |
| `PlayerAppearanceComponentReplicatedState` | 12 / 1195 | the body: 25 bytes, not decoded |
| `PaperdollComponentReplicatedState`, group 2 | 62 / 3183 | the visible gear, not decoded |

The name above the head comes from `characterName`. No `PlayerNameTagComponent` state (type 100)
is needed.

The mask of a group has one byte per seven members. When its top bit is set, the next mask byte
comes after the members of this one, not before them.

## Measured

- Capture: the 55 bytes of key 9 in `0x8a_T0x8_R.bin` parse field by field with this order.
- Live: with our own values in those four fragments, two clients draw each other with the right
  name, level 65 and the gear each one sees on itself.
- Live: with the captured values they drew the captured player: another name, level 70, a coat.

## Read in the pseudocode only

- The ctor `0x146713160` creates group 1 and group 2 and registers their members in this order.

## Corrected here

- The state-stream body `02 08 00` is `accountInProbation` (group 1 member 3), not
  `lookingThroughLoadout` (group 2 member 4). See `finding-2026-11-04-six-replayed-fragments-resolved`.

## Not known

- The members inside the appearance and the paperdoll. The server copies them whole from our spawn
  baseline, so every player looks the same.
- The other fragments of record 90 (health, status effects, guild, mount and more) are still the
  captured player's.
