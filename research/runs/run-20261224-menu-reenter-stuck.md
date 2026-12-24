---
id: run-20261224-menu-reenter-stuck
date: 2026-12-24
title: Can a client that left the world by its 20-minute idle timeout enter again from the menu without a restart?
result: refuted
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server: dd631e4703510e8d1e7b474f904e51f53f3a5d04e190bd1dc72ccb098d9a75f1
folder: .azoth/logs/runs/run-20261224-menu-reenter-stuck
findings: [finding-2026-12-24-menu-reenter-stuck]
---

## Question

A client that had been in the world and returned to the main menu after its idle timeout is told to play again. Does it enter the world?

## Setup

Two manual clients A and B on the same world. A entered at 1798109053407. B (PID 27564) had been in the world earlier, returned to the menu (event at 1798108917185), then at 1798109038733 went In the login queue, 1798109039917 Entering the world. Server received B Connected at 1798109040489, assigned session actor=001122..., answered registration at 1798109040494.

## Result

- **No.** B stayed in entering_world with no position. The server logged no 0x635 input from B after registration.
- B's Game.log repeated `HandleUnexpectedMessage skipping ReceiveStateBundle for bundle message due to clientContext == nullptr` at about 4 lines per second until 1798109058... (tail at 10:45:18).
- A entered and moved normally in the same world.
- Workaround measured earlier (two times): a full process restart enters in about 2-3 minutes.

## Not tested

- A graceful game-menu logout/return path that does not hit the 20-minute idle timer.
- Whether the server can change the post-registration order to let a reused client create its context.
- The fix itself; B was held by a person and was not restarted by the agent.
