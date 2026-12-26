---
id: finding-2026-12-25-shot-record-and-ammo
date: 2026-12-25
title: A shot in input list 2 and FireProjectile share a 192-byte body with four float triples, and weapons set ammo and reload
status: current
replaced_by:
evidence: [decompile, static-data]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x635, 0x63d]
functions: [0x142a29470, 0x14487dc90, 0x142a26320, 0x1425762a0, 0x14256d960, 0x145bfcd10, 0x145c825e0, 0x145bc3b00, 0x142b56a80, 0x142ba7530]
cards: [msg.action-list-receive-input-from-client]
runs: []
source: .azoth/tmp/prioridad/disparos.md (static analysis of build 30fe6461)
---

## Measured

In build 30fe6461 the three lists inside an input frame (0x635) have entries of 104, 192 and 96 bytes. List 2 is a
shot. Its writer 0x142a29470 is also the writer of the nested body of FireProjectile (0x63d), so both carry the
same 25 fields in 192 bytes:

| Field group | Bytes | Meaning known so far |
| --- | --- | --- |
| four triples of f32 | 4 x 12 | geometry; not yet named (likely start, direction, impact, normal) |
| raw16 at 0x50, plus raw16+u64 groups at 0x70/0x98/0xc8 | 16 + 16+8+8 + 16+8+8 | identities/ids; not yet named |
| u32 at 0x60 | 4 | not named |
| f32 at 0x100 (default -1), f32 at 0x104/0x108 (>= 0) | 12 | not named |
| u32 at 0x10c, 0x110, 0x114 | 12 | not named |
| four u8 at 0x118..0x11b | 4 | last byte defaults to 0xff; three checked 0/1 |

The 0x63d writer is 0x14487dc90 and the reader 0x14487de10. In this build the client never builds 0x63d; it sends
the shot in list 2 of 0x635.

From the game's weapon datasheet: Musket has MaxLoadedAmmo 1, Blunderbuss 2 with AutoReloadAmmoSeconds 1.46, Bow 0
(uses arrow ammo), and staves/gauntlets have no loaded ammo. Reload actionlists use ReloadTime 1.0 s by default and
0.66 s for 1H_Ranged; Blunderbuss SetLoadedAmmo with FullReload=true on WeaponReloaded. Magic weapons spend mana, not
loaded ammo. The 0x635 already repeats recent frames, so a shot must be counted once per frame id.

## For the server

Read list 2 as a claim with the start and direction to be verified, keep loaded ammo and reload timing for each
weapon, reject empty/too-fast shots, and never expect 0x63d from this client. Field names of the shot are still
unproven; the next question is which float triple is origin, direction, impact and normal.
