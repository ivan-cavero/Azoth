---
id: run-20261219-journal-F
date: 2026-12-19
title: Does unpinning a mission reach the server and change the HUD?
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server: 
folder: .azoth/logs/runs/run-20261219-journal-F
findings: []
---

## Question

Does the server own the tracked list, from the click to the HUD?

## Setup

One private client (SHA-256 `97f17df3...`). Six objective ids. Server hash written down only as `E58DC7C4...E856B`.

## Result

- Six objectives were seeded and accepted.
- Clicking Quitar on "Regar la semilla" sent a `0x5b2` with five ids. The HUD went from six missions to five.
- That gives one mapping: `c44e4b804e09a0fd` is "Regar la semilla".

## Not tested

- The other five ids.
- A stock client, or a second repetition.

## Photos

- shot-journal.small.jpg: Journal before
- shot-journal-after.small.jpg: Journal after
- shot-hud-after.small.jpg: Five missions in the HUD
