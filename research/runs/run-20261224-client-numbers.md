---
id: run-20261224-client-numbers
date: 2026-12-24
title: Which number does the client give each item and each perk?
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 6269e47c416fa7f5777cd50cb6cca914f91e354d7aca6d279ea7caaa8705b10e
folder: .azoth/logs/runs/run-20261224-client-numbers
findings: [finding-2026-12-24-item-and-perk-numbers]
---

## Question

Which number does the client give each item and each perk?

## Setup

One private client in the world, Easy Anti-Cheat not running. `readvec.ps1` reads the two lists from outside the
process; it writes nothing to it. The keys are compared with the CRC32 of the ids in the game's tables.

## Result

Both lists complete: 46,636 items and 1,821 perks. All ids that can be worn were found. Details in the finding.

## Not tested

An item sent with perks we chose. Whether the order of the perk list is the same after each start.
