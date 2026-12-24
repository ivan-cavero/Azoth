---
id: run-20261224-remote-walk
date: 2026-12-24
title: Do the other player's legs walk while they walk?
result: refuted
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server: 450b9ce668f393ebf0f234a2acd41d8b0c50a16bf38517be6c00091b37e94ca7
folder: .azoth/logs/runs/run-20261224-remote-walk
findings: [finding-2026-12-24-remote-state-clock]
---

## Question

A draws B in the right place. Does B's body play a walk while B moves?

## Setup

Clients A and B, private copy `97f17df3...`, no memory writes. S held for 3.5 s in B. A took six
pictures in 0.8 s, then one after B stopped. `legs.png` puts B's body from the seven side by side.

## Result

- **No walk.** The body moves across the six pictures with the same standing pose: it slides.
- B also draws A (`b-view.png`), so each client draws the other.
- The body does not look like its player. B is bare-chested with antlers, level 65; A draws a hat,
  a long coat and level 70. Gear, name and level come from the captured spawn template.

## Not tested

- Walking forward, running and jumping.
- Which state fields choose the walk. The server changes only id, time and position; the rest of
  the state is the captured one, which would explain a standing pose (inferred).
