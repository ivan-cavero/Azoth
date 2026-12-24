---
id: finding-2026-12-24-rejoin-crash
date: 2026-12-24
title: A crashes with RegisterEntity main-thread assertion 122 ms after a remote actor re-enters
status: current
replaced_by:
evidence: [live, capture, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: []
cards: []
runs: [run-20261224-a-rejoin-crash]
source: run-20261224-a-rejoin-crash
---

## What happens

A client already in the world crashes with `C3DEngine::RegisterEntity should only be called on main
thread` when another player, who had left the world (idle timeout) and reconnected on a fresh
client process, is announced again by `remote-actor enter`.

## Measured (2026-12-24)

- A (PID 32240) was alive in world. B left at 09:40:29Z; server sent remote-actor leave actor=001122...
  to A. B tried re-enter (peer 27002) and was closed at 09:54:02Z. B restarted at 09:55:30Z
  (peer 27000, actor 001122...). At 09:56:41.162Z server sent remote-actor enter actor=001122...
  to A; at 09:56:41.284Z A wrote FATAL ERROR to its Game.log and died (Windows event 1000/1001,
  c0000005 at NewWorld.exe+0x70b1742; WER bucket 1541378576729124891).
- Fresh A + same server + same B entering at 10:02:55Z did not crash.

- B kept seeing A for 74.6 s after the fatal error: the server sent remote-actor leave only when the
  peer closed (Closed: silent for 30 s at 09:57:55.882Z). The crashed process did not send a close
  notify; see pending-peer-close-ghost.

## Not known yet

The client call stack (dump at `C:\ProgramData\Microsoft\Windows\WER\ReportArchive\...`).
The same path may trigger at other remote re-entries. Until fixed, restart both clients if one is
relaunched and the other is in the world, or keep an eye on the server log line.
