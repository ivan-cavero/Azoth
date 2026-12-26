---
id: finding-2026-12-25-menu-reenter-dedup-key
date: 2026-12-25
title: Re-entering after the menu ignores LevelInfo because the client keeps its dedup key across Reset
status: current
replaced_by:
evidence: [decompile, live, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x663, 0x8]
functions: [0x146464800, 0x146447ac0, 0x146449f90]
cards: [flow.world-entry.rung.level-info]
runs: [run-20261224-menu-reenter-stuck]
source: .azoth/tmp/prioridad/entrada.md (static analysis of build 30fe6461)
---

## Measured

GameMessagePort::Reset (0x146464800) clears queue/fields and sets +0x1A0/+0x1A1/+0x1A2 to 0, but does not clear
the cached dedup key at +0x198 nor the LevelInfo flag/struct at +0x190/+0xE0. The 0x663 handler (0x146447ac0)
returns early when the incoming key (+0xa8) equals +0x198. The Rust server sends the same captured key
(000000c17f9be48f) on every connection.

In run-20261224-menu-reenter-stuck the second entry logged only "LevelInfoChanged" with no
"m_clientContextInstanceId ... changing" and no "Calling clientContext->Initialize", while bundles were skipped
for clientContext == null.

## Inferred

A fresh key per session should make the repeated LevelInfo apply again and let the re-entered client create its
context. This is deduced from the handler, not yet measured with a changed key; another early return condition
(0x1463e5570) was not closed.

## For the server

Generate a new level_context_key per connection instead of replaying the captured one. Verify the client logs the
changing line and Initialize on a second entry, then moves and sends 0x635.
