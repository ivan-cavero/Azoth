---
id: run-20261224-two-actors-default
date: 2026-12-24
title: Do two clients receive each other when efm starts the services with its default actors?
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server: a6d760c5ffdcaec63512aeb9764d432fe24819071829fc6f9455717c2dcfab55
folder: .azoth/logs/runs/run-20261224-two-actors-default
findings: [finding-2026-12-24-animation-counter-writer, finding-2026-12-24-render-visibility-handlers]
---

## Question

With `efm services start` and no arguments, does each of two clients receive the other, and
does the client draw and animate the remote body?

## Setup

Clients A and B, private copy `97f17df3...`, no memory patches. `efm services start`,
`efm start` and `efm enter` for each, then W for 2 s in B and for 1 s in A.

## Result

- Both entered the world, in 47.2 s and 47.9 s. The log gives each its own
  `session actor=` GUID.
- Each received the other: one `remote-actor enter` per client, then 46 moves of B sent to A
  and 26 moves of A sent to B.
- **A does not draw B.** B stood 5.5 units away, ahead of A (`a.png`), and is not in the
  picture.
- In A the remote body exists: 61 components, `cf0=0x2005` (bit 0x2000 set, hidden),
  `h250=-1` and `helper+0x240=2`. The local body had `cf0=0x5` and `helper+0x240=1556`.
- `watch-write --target remote --offset 0x240` saw 0 writes in 8 s with 204 threads armed.

## Not tested

- Which condition of the visibility decision fails for the remote body.
- B's view of A: its picture does not show A, but A was behind B's camera.
- The watch ran while B stood still.
