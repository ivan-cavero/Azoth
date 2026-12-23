---
id: run-20261219-f1e-variants
date: 2026-12-19
title: Can the player walk while the server rotates four state records?
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server: 26d857c6cb797b8a0897ab529c7b9fcbff0e6e66f2c4b33d3391cdcea40de445
folder: .azoth/logs/runs/run-20261219-f1e-variants
findings: []
---

## Question

Does the client accept the four record-1 variants at 4 Hz and let the player walk?

## Setup

One private client (SHA-256 `97f17df3...`). 70-record ladder, `EVERFALL_INPUT_VERBOSE=1`, no objective catalog.

## Result

- `InGame`, and no unmarshal or validation errors.
- W held for 4.5 s moved the player from (9341.4336, 2790.1025) to (9351.5010, 2769.4297): 22.9939 u.

## Not tested

- Movement was decided by the client: server checks came later.
- A stock client, or a second repetition.

## Photos

- shot-before.small.jpg: Before walking
- shot-during.small.jpg: Walking
- shot-after.small.jpg: After walking
