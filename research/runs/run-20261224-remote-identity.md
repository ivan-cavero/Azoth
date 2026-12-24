---
id: run-20261224-remote-identity
date: 2026-12-24
title: Does each client see the other with its own name, level and gear?
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server: 9b401bd1c39a330fe7ac3cc9ea26d5922594d6284505744325cc88c36e7fdd3d
folder: .azoth/logs/runs/run-20261224-remote-identity
findings: [finding-2026-12-24-remote-player-identity]
---

## Question

Does a remote player show its own name, level and gear when the server fills the public fragments
with its data?

## Setup

Clients A and B, private copy `97f17df3...`, no memory writes. Three times: close both, start A,
enter, start B, enter, walk B a little, wait 20 s, take a picture from each.

## Result

- **Yes.** A sees `Azoth_Dev_2` and B sees `Azoth_Dev`, both level 65, with the skull mask, antlers,
  gauntlets and great sword each one sees on itself (`r3-a.png`, `r3-b-turned.png`).
- No client closed in the three rounds.
- Those rounds ran server `d1b73006...`. A fourth, with the final build named above, gave the
  same picture (`r4-a.png`).
- The gateway gave A number 1 and B number 2 in all three.

## The attempt before it

- Both clients got the same character: they share one saved login, and the gateway read the
  number from it. `efm` now tells the gateway which client it launches.
- Client B crashed once, 3 s after entering: access violation at `NewWorld.exe+0x69df5b0`, in
  `0x1469df050`, which walks a tree of areas by distance. Not explained. That offset is not in the
  Windows crash log before, and did not come back in the three rounds. Both players had the same
  character id then; whether that matters is not known.

## Not tested

- Two players with different gear: every player spawns from the same captured baseline.
- A client's own name on its own screen is still the captured `Mixed Nuts`.
- Walking: the body still slides (`run-20261224-remote-walk`).
