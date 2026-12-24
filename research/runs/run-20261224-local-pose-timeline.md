---
id: run-20261224-local-pose-timeline
date: 2026-12-24
title: Which script state and sequence does the local player hold while standing, moving and stopping?
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server:
folder: .azoth/logs/runs/run-20261224-local-pose-timeline
findings: [finding-2026-12-24-slayer-state-chooses-the-motion]
---

## Question

Do the slayer state and sequence of layer 0 change when the player moves? If they stayed the
same while running, they could not be what chooses the walk.

## Setup

Client A, private copy `97f17df3...`. Reads only, no memory writes. `everfall-probe call-values
0x14608b2b0 --every 60` read the four layers every 60 ms while `efm key` held a key. The last
output is `tl-A.json`; earlier ones were overwritten.

## Result

Numbers are state / sequence, counted from zero. The wire carries each one plus 1.

| Input | Layer 0 |
| --- | --- |
| Standing | 30 / 1080 |
| W, A or D pressed | 25 / 2793 for about 1.35 s, then 25 / 3049 while held |
| W, A or D released | 26 / 1404 for about 1.35 s, then 30 / 1080 |
| S pressed | 26 / 2421 while held |
| S released | 26 / 1373 for about 0.35 s, then 30 / 1080 |

- Layer 1 was always state 44 without a sequence. Layers 2 and 3 were empty.
- The sequence time restarts at 0 with each sequence and grows in seconds.
- `slayerStateIdStarted` changes only when the state changes, and grows about 20 per second.
- The remote body stayed at 30 / 1080 with its time stuck near 223.82, the captured values.

## Not tested

- Jump: space was pressed, but no jump state was seen. The key may not have reached the client.
- Walking slowly, dodging, crouching, weapons and turning in place.
- The server's hash was not taken: the program was replaced first.
