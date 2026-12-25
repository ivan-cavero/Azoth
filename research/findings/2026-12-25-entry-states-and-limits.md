---
id: finding-2026-12-25-entry-states-and-limits
date: 2026-12-25
title: The entry state machine has states 0 to 14, 120 s spawn timeout, about 30 s InGame activity, and a 2-45 s load screen
status: current
replaced_by:
evidence: [decompile, live]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x65c, 0x651, 0x663, 0x8, 0x15d, 0x13, 0x3]
functions: [0x14644b330, 0x146467910, 0x14643f760, 0x1464470d0, 0x146442f30, 0x14100fbc0, 0x14642eb40, 0x146447ac0, 0x146449f90]
cards: [flow.world-entry.rung.level-info, flow.world-entry.rung.self-identification]
runs: [run-20261225-normal-entry, run-20261224-menu-reenter-stuck]
source: .azoth/tmp/prioridad/entrada.md (static analysis of build 30fe6461)
---

## Measured

GameConnectionWrapper stores its state at +0x1530, numbered 0 Disconnected through 14 InGame (the older 4..18
numbering was shifted). 11 WaitingForActorGameConnection leaves when carrier+0xA0 becomes 2, written by the 0x65c
handler (0x146455ec0); 12 WaitingForSpawnPoint leaves when carrier+0xBC8 is set (writer 0x145aa0b30 from
0x14645d920); 13 WaitingForPlayerSpawn leaves when carrier+0x252 is set (exact writer still open). The 0x3
RegistrationResponse only makes the REP object ready; the client context is created later when a state bundle
arrives after 0x65c and accepted 0x663.

Limits: 0x1464470d0 enforces per-state timeouts; observed 120 s for WaitingForPlayerSpawn. InGame has a ~30 s
activity timer refreshed by incoming messages other than PingMsg 0x15d and keepalive; the 0x08 state stream
refreshes it. The load screen uses g_minLoadScreenTime 2.0 s, g_maxLoadScreenTime 45.0 s and g_ignoreLoadTimeout;
dismissal logs "Loading screen dismissed." and does not mean the level loaded. Silence on transport for 10 s
causes transportError 4.

Live normal entry (run-20261225-normal-entry): InGame comes about 1.4 s after registration and visible world
about 7.1 s later. Plan messages: 0x40a, 0x1be, 0x65c, 0x651, 0xa4, 0x14f, 0x18a6, 0xa4, 0x663, 0x08 spawn, 0x08
emitted state, then the local 0x08 stream every 250 ms. The client kept ACKing through the loading screen.

## For the server

Keep the ladder order, answer carrier traffic and ACKs with reliable resends every 300 to 1200 ms, keep the keepalive
once per second and the 0x08 stream alive after InGame, and never treat registration or the 45 s UI dismissal as
level loaded. The menu re-entry cause needs a fresh level_context_key (next finding).
