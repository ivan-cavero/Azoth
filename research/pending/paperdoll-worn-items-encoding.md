---
id: pending-paperdoll-worn-items-encoding
title: Name the remaining full-item fields, trace perk/item numbering and confirm a single-item edit live
area: inventory
priority: later
state: dropped
blocked_by:
system: inventory-equipment
sources: [research/findings/2026-12-24-paperdoll-private-group-and-worn-items.md]
---

Live tooltips on 2026-12-24 (client A, build 1.460.6033.6024067) resolved the 20-bit item definition number (1-based row over master item tables in file-name order), v2 = gear score, packed high = quantity, v3..v7 = perk ids, and the server's captured body uses numbers 5 lower than the installed build's tables. Still open:

1. Trace the loader that assigns the **perk number** and give a rule reproducing the tooltip pairs. Ruled out (2026-12-24, all 1,821 rows): CRC32 rank (raw/lower, 1-based), alphabetical rank (raw/case-insensitive), and the seven perk tables in row order in all 5,040 table orders (0/1-based; best 1 match). Not tried: CRC swapped/signed, hash-map bucket order, first-use order from other tables. Item/ItemDescriptor perk lists at +0x18/+0x1e8 carry 32-bit keys resolved through PerkDataManager (0x142782d60); validation (0x145cf5b70 -> 0x145b891f0 -> 0x145cf6880) expects keys already converted. Next: decompile ItemDataManager map fill (0x144429c40 / 0x14442bc20 / 0x14442ee60; numeric item lookup is vtable g_148345bb0 slot +0x88 = 0x14443a7b0, map manager+0x218), then the same template in PerkDataManager, else find the consumer of FullItemData u16s +0x20/+0x28..0x30 from 0x145ce9d70.
2. Confirm the **item-number loader**: file-name order, start at 1, skipped rows, and the 6 unexplained rows between makegoods and named; numbers after named currently inferred.
3. Name v1 (crafter/serial/instance number candidate), the constant 17 and the -1 field (q%502 = 501); check against equipment.jsonl numeric ids when populated.
4. Confirm the single visible-slot edit recipe live (visibleDurability, visibleFullItemData, visibleItemVisualData; delta/count; GUID tied to item instance) using the correct 5-lower item numbering.
5. Decode loadouts inner layout (0x1466a20d0) last.

**Solved, 2026-12-24**: points 1 and 2, the perk and item numbers, by reading the client's own lists
([finding](../findings/2026-12-24-item-and-perk-numbers.md)). Left: read the perk list after another start to see that
its order holds, and points 3 and 5.

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
