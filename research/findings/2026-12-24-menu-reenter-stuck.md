---
id: finding-2026-12-24-menu-reenter-stuck
date: 2026-12-24
title: A client back at the menu after the idle timeout can no longer enter the world without a restart
status: current
replaced_by:
evidence: [live, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x635]
functions: []
cards: []
runs: [run-20261224-menu-reenter-stuck]
source: run-20261224-menu-reenter-stuck
---

## What happens

After a client has been in the world and returns to the main menu (its own 20-minute idle timeout,
finding-2026-12-24-afk-idle-disconnect), choosing to play again connects to the server and completes
registration, but the client stays on the loading screen and never enters the world.

## Measured (2026-12-24)

- B PID 27564: Connected at 1798109040489, session actor=001122..., registration answered at
  1798109040494; then no 0x635 input from B. B's Game.log repeated
  `ReceiveStateBundle ... clientContext == nullptr` while A entered and moved fine.
- Earlier (10:53 local) the same state after a long menu idle was fixed by `efm restart B`;
  a fresh process entered the world.

## Server consequence

The server must not assume registration answered means the client is ready for ladder/state
bundles. After a re-login from the same process the client's ClientContext is still null and it
silently discards state bundles. Either wait for the client's first request / readiness signal
before starting the ladder, or identify why the fresh client creates a context and the reused one
does not. Pending: pending-menu-reenter-stuck.

## Not known yet

Which packet the client needs before it creates its ClientContext, and whether the server can wait
or resend without breaking a fresh client entry.
