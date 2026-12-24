---
id: run-20261224-remote-pose-disk-lost
date: 2026-12-24
title: Do the other player's legs walk when the server sends the pose?
result: failed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server: 5ed7f80085c2f1bd37db75d9e017872d7cb1c9fb7a3887792e07a6990e0fa361
folder: .azoth/logs/runs/run-20261224-remote-pose-disk-lost
findings: []
---

## Question

The server now sends state, sequence, start, sequence time and rotation for the other player.
Does the remote body play the run?

## Setup

A and B started together on the new server, private copy `97f17df3...` on the external drive `D:`.

## Result

- **No answer.** Both clients closed while loading the world, before any remote state was logged.
- Windows reported `c0000006` (a page could not be read from disk) in both. The System log has
  retried reads on Disk 2 at 09:41:17 and paging errors at 09:42:09, and `D:` was gone afterwards.
- So the cause was the drive, not the server's change. The change itself is still untested live.

## Not tested

- Everything in the question. Repeat it when `D:` is back.
