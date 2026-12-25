---
id: finding-2026-12-25-slayer-sequence-id-is-a-table-index
date: 2026-12-25
title: The slayer sequence id is an index into the script's sequence table, and each record holds a CRC32 of its canonical name
status: current
replaced_by:
evidence: [decompile, live, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033, 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: []
functions: [0x146083e80, 0x14608d770, 0x14608d3f0, 0x14608d5b0, 0x146086300, 0x146086260, 0x1460858a0, 0x14607f860, 0x146089100]
cards: [codec.alc-replicated-state]
runs: [run-20261225-slayer-sequence-id]
source: live read of client A and Zword pseudocode on the stock build
---

## What it means

A numeric `slayerSequenceId` (wire sends the value plus 1) is an **index into the SlayerScriptInstance's sequence table**, not a CRC32 rank and not the Mannequin FragmentID index in `playermaleactions.xml`. The table lives in the script data object at `instance+8`:
- `instance+8` is the data object passed to the instance constructor `0x14607f860`.
- `data_obj+0x108` is the u32 record count; `data_obj+0x180` is an array of pointers to the records (stride 8, count = that value).
- `slayer_start_sequence` `0x14608d770` maps a sequence id through `instance+0xe0` (a u32 array of the same count; `0xffffffff` means identity) to a record index, takes `*(data_obj+0x180)+index*8` and starts that record with `0x14608c600` (which writes the record pointer into layer `+0x58`).
- `0x146089100` (called by the instance constructor) fills `instance+0xe0[i]` from the u32 at the pointer stored in record `i` at `+0xe0`; all sampled player records have `+0xe0 == 0`, so the player's map is all `0xffffffff` (identity).

Each record (size at least 0x100; observed layout):
- `+0x00` u32 = its own table index, i.e. the sequence id (verified 0..5 and 1080, 3049, 1843, 1566, 2793, 2421, 685, 1296, 1583, 1586, 1842, 3214).
- `+0x08` pointer to type descriptor `g_147ef9d90` (relocated; seen as 0x7ff660199d90).
- `+0x10` u32 = IEEE/zlib CRC32 of the lowercase canonical name (see below). `+0x14` zero.
- `+0x20`..`+0x38`: vectors of animation layer/blend data.
- `+0x88` int32 priority used only to break ties by the resolver.
- `+0x90`..`+0x98` byte vector of required tag bits (indices in the Slayer/Mannequin tag bitmask, not the PlayerMaleTags definition order).
- `+0xb0` pointer, `+0xe0` alias/remap pointer (zero on player records).

## How a record is selected (decompiled, stock build 30fe6461...)

`0x146086300` (SlayerScriptInstance vtable `0x1484bb6d8` slot 126, offset `+0x3f0`) is the resolver used by layer updates `0x14608d3f0` and `0x14608d5b0`:
1. Takes `(instance, key rdx, tag-bitset r8)`. `rdx` is the u32 key taken from the current fragment definition at `*(u32*)(fragment+0xb0 -> +0x18)`.
2. `entry = *(data_obj+0x1a0)[key]` (pointer to a candidate-list object with vector at `+0x20..+0x28`). The array at `data_obj+0x1a0..0x1a8` has 992 entries in the live player script.
3. Walks every candidate pointer; a candidate matches when all bytes in its `+0x90..+0x98` list have their bit set in `r8` (longest required list wins; ties go to the higher `+0x88`).
4. Returns the candidate's `+0x00` u32 = the sequence id = the record's table index.
`0x146086260` (slot 127, `+0x3f8`) is a second lookup over the same `data_obj+0x1a0` entry list: compares entry `+0x8` with `rdx[2]` and returns the u32 at entry `+0x18`.

Live evidence (client A, private-patched build 97f17..., 2026-12-25, passive ReadProcessMemory only, no attach/writes; another agent held the client):
- Player instance `0x20a1efb5200`, data object `0x208ddc50100`: count `+0x108 = 5059`, `arr180 = 0x208de170100`, candidate array `a1a0 = 0x208dd755100`, end `0x208dd757000` = 992 entries.
- Candidate list entry 34 = Idle family, 450 = Sprint family, 256 = Jump_Standing family:
  - entry 34: id 1080 tags [] (h10 0xdc24b515), id 1296 tags [27] (h10 0x221b7501).
  - entry 450: id 3049 tags [] (h10 0xef8055b7), id 1843 tags [4a 5f] (h10 0x11e71fdf), id 1566 tags [5e] (h10 0x1006eea5), id 1583 tags [6f] (h10 0xa9712deb).
  - entry 256: id 685 tags [] (h10 0x436b89af), id 1586 tags [4a 5f] (h10 0xfd28b1a1), id 1842 tags [5e] (h10 0x39d54ee7), id 3214 tags [6f] (h10 0x318adef7).
- No record hash equals the CRC32 rank of any fragment-name key in a sorted list (tested over 4967 player fragments and 5968 with attach .adb files: ranks did not match any id).

## The canonical-name rule (CONFIRMED by 12 live pairs)

`h10 = CRC32(lowercase(name))` (standard IEEE/zlib CRC32, polynomial 0xEDB88320, UTF-8) where the canonical name is built from the Mannequin fragment definition:
- Fragment with empty `Tags`: `lowercase(FragmentID)`.
- Fragment with `Tags="A+B"`: `lowercase(FragmentID + "_" + "A_B")` (each `+` becomes `_`).

Verified live record `+0x10` hash = CRC32 of the canonical name:

| seq id | canonical name | CRC32 | source fragment |
| ---: | --- | --- | --- |
| 1080 | idle | 0xdc24b515 | player.adb Idle, Tags="" |
| 3049 | sprint | 0xef8055b7 | player.adb Sprint, Tags="" |
| 2793 | sprint_start | 0xad9afbc3 | player.adb Sprint_Start, Tags="" |
| 2421 | strafe | 0xb67a0835 | player.adb Strafe, Tags="" |
| 685 | jump_standing | 0x436b89af | player.adb Jump_Standing, Tags="" |
| 1296 | idle_exhausted | 0x221b7501 | player.adb Idle, Tags="Exhausted" |
| 1843 | sprint_2h_melee_greatsword | 0x11e71fdf | player_greatsword.adb Sprint, Tags="2H_Melee+Greatsword" |
| 1586 | jump_standing_2h_melee_greatsword | 0xfd28b1a1 | player_greatsword.adb Jump_Standing, Tags="2H_Melee+Greatsword" |
| 1566 | sprint_1h_melee | 0x1006eea5 | player_1h_melee.adb Sprint, Tags="1H_Melee" |
| 1583 | sprint_2h_ranged | 0xa9712deb | player_2h_ranged.adb Sprint, Tags="2H_Ranged" |
| 1842 | jump_standing_1h_melee | 0x39d54ee7 | player_1h_melee.adb Jump_Standing, Tags="1H_Melee" |
| 3214 | jump_standing_2h_ranged | 0x318adef7 | player_2h_ranged.adb Jump_Standing, Tags="2H_Ranged" |

The same tag-byte vectors decode consistently: `[4a 5f]` = `2H_Melee+Greatsword`, `[5e]` = `1H_Melee`, `[6f]` = `2H_Ranged` in the Slayer candidate tag-bit encoding.

### The "Musket" puzzle

Record 1566 in `stance.rs`'s Run row third column is `sprint_1h_melee` (tag bytes [5e]); record 1842 in the Jump_Standing row third column is `jump_standing_1h_melee` (tag bytes [5e]). Both are **1H_Melee** records, not 2H_Ranged. The table does contain the 2H_Ranged variants: **Run = 1583** (`sprint_2h_ranged`) and **Jump_Standing = 3214** (`jump_standing_2h_ranged`) at this build. Therefore the naming rule is consistent; the second-weapon numbers labeled "Musket" in `stance.rs` came from a 1H_Melee resolution (either the live second weapon of that measurement was a 1H_Melee weapon, or the client resolved a Musket run/jump to the 1H_Melee tag variant). The server should re-check which record the client actually picks with a musket drawn; 1583/3214 are the table's 2H_Ranged records.

## Not known

- How the 5059-entry table order is built (hypothesis (c) load order vs (d) serialized SlayerScriptData order). It is not file-name order, table-file order, or CRC32 rank; the builder/loader that fills `data_obj+0x180` and `+0x1a0` was not located. The first six live records' hashes (0xb9303140, 0xdd309dfb, 0xb5a51217, 0x63953c85, 0x27192adf, 0xd48b0a68) match none of the 37 extracted player .adb fragment keys under this naming rule, so the table also includes sequences from a source not extracted (or other naming); 31 player*.adb files yield 4967 fragments, plus six attach files 5968 total (4693 distinct names).
- The tag-bit index mapping in candidate byte vectors (0x5e, 0x6f, 0x4a, 0x5f ...) relative to PlayerMaleTags definition order was not derived; only the resulting canonical names were verified.
- Whether the 5059 table is per player script data shared by all player instances (two live instances with 4 layers shared data pointer 0x20a...); not mapped for NPC scripts.

## Server consequence

- Do not compute `slayerSequenceId` from the name hash or from FragmentID order; the id is a runtime table index. Pure static reconstruction is possible only after the table-order builder is known (not yet). Until then, sequence ids must come from a live dump of `data_obj+0x180` (`*(u32*)(record+0)` index, `+0x10` name CRC32, `+0x90..+0x98` tag bytes) or only from values verified live (the table above).
- The server currently hardcodes the measured sequence numbers; the Musket column values 1566 (Run) and 1842 (Jump_Standing) are 1H_Melee variants by the client's own name hashes. Check the live client with a musket drawn; if the client does pick 1566 there, the server replay stays correct but the name is misleading; if it picks 1583/3214, the hardcoded rows need correction.
- Invariant: for a record pointer at index i, `*(u32*)record == i` and `*(u32*)(record+0x10) == CRC32(lowercase(canonical name))`; a regression check is to read a live table and assert these two equalities for known ids 1080/3049/1843/1566/1583.


## Update, 2026-12-25 (same day, after `reverse\client-map\read-sequences.ps1` and `everfall-pak weapon-anims`)

A live dump of the player script's full sequence table (`.azoth/animations/client-sequences.json`,
5,059 entries, private build 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c, read
2026-12-25) confirms the canonical-name rule above independently of the earlier 12 live pairs: **every
one of the 5,059 `+0x10` CRC32 values in the dump is distinct**, so a canonical name's CRC32 picks at
most one table index, with no ambiguity. `everfall-pak weapon-anims` builds this crc -> index map and
resolves `FragmentID`+`Tags` names from the game's own `.adb` files against it (longest-tags-wins, the
same rule `0x146086300` uses); it reproduces 57/67 Greatsword and 62/68 Hatchet measured cells this way
(see `research/findings/2026-12-25-weapon-mannequin-fragments-and-tags.md`'s update for the 16
mismatches and why). The table's **order/builder is still not known** (unchanged from "Not known" above);
this only confirms the per-record naming rule at scale, not how `data_obj+0x180`'s order is produced.

**The "Musket" puzzle above named the wrong weapon.** The measured `stance.rs`/`arms.rs` second-weapon
column (1566 `sprint_1h_melee`, 1842 `jump_standing_1h_melee`, and the rest of that column) is the
**Hatchet**, not the Musket: Hatchet's own Mannequin tags are `1H_Melee+Axe+Throwable`, and it has no
Axe-specific override for plain locomotion (`Sprint`, `Jump_Standing`), so those cells correctly fall
back to the generic `1H_Melee` variant -- exactly the record names observed. Hatchet's attacks, windups,
dodges and draws do have `1H_Melee+Axe` overrides and resolve to Axe-specific records instead (confirmed
by `weapon-anims`'s 62/68 match rate). The real 2H_Ranged (Rifle/Musket) records 1583/1842(3214) this
finding flagged as worth checking live were never the second weapon in the original capture; no live
check of a drawn Musket was needed once the second weapon's identity was corrected.
