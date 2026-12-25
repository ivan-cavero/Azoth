---
id: finding-2026-12-24-item-and-perk-numbers
date: 2026-12-24
title: The client keeps two lists that give every item and every perk its number
status: current
replaced_by:
evidence: [decompile, live]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x8]
functions: [0x145c49300, 0x1444894c0, 0x14448f450, 0x14442ee60, 0x14443a860, 0x143e79ce0, 0x142529330]
cards: [codec.paperdoll-private-group, codec.remote-player-paperdoll]
runs: [run-20261224-client-numbers]
source: decompile of the stock client, then both lists read from the memory of our private client
---

## Where the numbers are (measured)

- `0x145c49300` turns a worn item record into an item: the item number through `ItemDataManager` and each of the
  five perk numbers through `ReplicationDataManager`. Both look the number up in a list of u32 keys. Place 0 is 0.
- A key is the CRC32 of the id in lower case.
- Items: the list is at `ItemDataManager` + 0x3c8, 46,637 places. `0x14442ee60` adds one for each table row.
- Perks: the list is at `ReplicationDataManager` + 8, 1,822 places. `0x14448f450` fills it from the hash map of
  `PerkDataManager` (+0x208), so its order is that of the map and follows no table.
- Globals: `0x14a328be8` and `0x14a3a7930`, each a pointer to a pointer to the manager.

## Check (measured)

- All 1,821 perks of the seven perk tables are in the list, once each.
- The eleven perks named from tooltips are the ones the list gives: 379 `Gem_EmptyGemSlot`, 1488 `StatSwap_HP`,
  1419 `Armor_DefBasic`, 1799 `Armor_RangeDefense_Physical`, 1791 `Ability_Musket_StoppingPower`,
  1363 `Armor_DurDot`, 1748 `Armor_Health`, 1370 `Ability_Hammer_PathOfDestiny`, 1634
  `Armor_Conditioning_Thrust`, 1757 `Weapon_DmgCrit`, 1203 `StatSwap_BaseDamage`.
- All 34,311 items that can be worn are in the list. For 31,030 the number is the one worked out from the tables in
  file-name order. The rest are only in another order of tables: `pvp` comes before `playtest`, and `makegoods` and
  the `mtx_*` tables are not in name order.

## For the server

- Take every number from the list, not from the order of the tables: `.azoth/items/client-numbers.json`.
- The numbers belong to one build. A new client needs the lists read again.
- An item can now be sent with its perks.
