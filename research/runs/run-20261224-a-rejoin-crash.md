---
id: run-20261224-a-rejoin-crash
date: 2026-12-24
title: Does A stay alive when B re-enters the world after its idle disconnect?
result: refuted
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server: dd631e4703510e8d1e7b474f904e51f53f3a5d04e190bd1dc72ccb098d9a75f1
folder: .azoth/logs/runs/run-20261224-a-rejoin-crash
findings: [finding-2026-12-24-rejoin-crash]
---

## Question

A was in the world. B had left it by its idle timeout and came back on a fresh process. Does A stay alive?

## Setup

Clients A (PID 32240) and B, private copy 97f17df3..., same world process. B left the world at 09:40:29Z (the server sent remote-actor leave actor=001122... to A). B's first return at 09:51:31Z got peer 27002 and was closed 09:54:02Z. B was restarted at 09:55:30Z (peer 27000, actor 001122...). The server sent remote-actor enter actor=001122... to A at 09:56:41.162Z.

## Result

- A crashed at 09:56:41.284Z, 122 ms after that enter:
  `C3DEngine::RegisterEntity should only be called on main thread.` then `FATAL ERROR`.
- Windows Application log: event 1000 at 10:57:12 local, NewWorld.exe 0x70b1742,
  c0000005; WER event 1001.
- A fresh start of A at 10:01:43Z then both clients lived and saw each other (remote-actor enter at 10:02:55Z).
- B kept drawing A after the crash: the server logged `Closed: silent for 30 s (peer 127.0.0.1:27001)`
  and sent `remote-actor leave actor=0a1b...` to B at 09:57:55.882Z, 74.6 s after A's fatal
  error. Until then B still showed A's body.
- So the crash needs B returning while A was already in the world. The candidate cause is the
  client registering the returning remote actor off the main thread, not the server's enter itself:
  the same server did the same enter to a fresh A without a crash.

## Not tested

- Whether every rejoin crashes A or only sometimes.
- The client stack of NewWorld.exe+0x70b1742.
- Whether a newer Windows/private copy differs.
