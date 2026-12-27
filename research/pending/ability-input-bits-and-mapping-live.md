---
id: pending-ability-input-bits-and-mapping-live
title: Measure ability and reload input bits and the mapped-ability slots live
area: combat
priority: normal
state: open
blocked_by:
system: abilities-attributes
sources: [finding-2026-12-26-ability-component-state-and-mapped-abilities, finding-2026-12-26-reload-and-loaded-ammo-contract]
---

The static files now give three candidate input button indexes (`402`, `115`, `139`) for the three active ability slots
and map VoidGauntlet's VoidBlade/Scream/NullChamber to them, but no live client has pressed ability1/ability2/ability3 or
the R reload key while logging 0x635 action bits. The exact bit positions, which physical key maps to which slot, and
whether an ability also sends `0xafe` QueueAction or `0xa9f` RequestSpreadshot are still unknown.

Finished when one live client, with EAC not running and a probe on the stock/private client, produces a table of
measured 0x635 action bits for `ability1` (q), `ability2` (r), `ability3` (f), `rune_ability` (g), `reload` (r),
`aim_draw` (mouse2), `attack_shoot`/`attack_primary` (mouse1), and a statement of whether `0xafe` / `0xa9f` left the
client on any of them.

## Steps

1. Equip a sword or void gauntlet, press each key once for one step and dump raw 0x635 action words (not only the
   named `InputAction`s); compare against bits 402/115/139 and the existing named bits (Block 126, AttackPressed 168 /
   AttackHeld 191, Jump 184, Dodge 322).
2. Switch to bow/musket/blunderbuss: hold mouse2 (aim), press r (reload), fire LMB; record the same raw bits and any
   other wire leaving the client that is not 0x635.
3. In the skills panel, change a mapped ability and the selected table; capture `0xa8d` / `0x47e` live records and the
   resulting AbilityComponentReplicatedState delta; confirm the u16/u32 meanings and the 29-table/16-version map.
4. Record the live records under `research/runs/` and update the message/state cards before any server encoder uses
   them.

## Not tested

- No live client or Frida was run on 2026-12-26 (the sub-agent was read-only and did not touch EAC).

## Progress (2026-12-26, live file read later)

- Bits 402, 115 and 139 are each set by a separate key press, as the static files predicted; 450 is probably the
  rune ability ([run](../runs/run-20261226-ability-bits.md)). The file does not name the keys, so repeat it with a
  written key order, the weapon and the server SHA-256. `0xafe` and `0xa9f` are still open.
