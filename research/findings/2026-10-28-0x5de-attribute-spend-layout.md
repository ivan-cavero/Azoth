---
id: finding-2026-10-28-0x5de-attribute-spend-layout
date: 2026-10-28
title: `0x5de` layout is measured field for field: two u64 ids, then index and points vectors
status: corrected
replaced_by:
evidence: [decompile, live]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x5de]
functions: [0x1416be9f0, 0x1416c1c40, 0x141788630, 0x1427484d0, 0x1427486f0, 0x142750870, 0x142760cf0, 0x142778890, 0x1427789a0, 0x142784f30, 0x14279bb40]
cards: []
runs: []
source: research/atlas/meanings.md:2294-2351
---

### The first field layout: `0x5de`, decoded statically

`AttributeComponentServerFacet_RequestSpendAttributePoints` (`0x5de`, type-table index
1502, envelope prefix bytes `9e 17`) is the plan's first target, and its body is now read
off both sides of the client's own codec. `re message-names 0x5de` resolves the
registration record `0x1480b6f90`; its accessor `FUN_142784f30` stores a codec facet at
`descriptor+0x48` whose vtable is `0x1480b7d28`. Facet slot `+0x20` (MARSHAL) is the thunk
`0x1414c0730`, which tail-calls the message object's vtable (`0x1480b7508`) slot `+0x60` =
`FUN_1427484d0`; facet slot `+0x28` (UNMARSHAL) constructs and reads through `FUN_1427486f0`
and `FUN_142750870`. Writer and reader agree field for field.

| # | Field | Codec | Object slot |
| --- | --- | --- | --- |
| 1 | `local_facet_id` | `u64`, big-endian | `+0x08` |
| 2 | `local_actor_id_word0` | `u64`, big-endian | `+0x10` |
| 3 | attribute indices | prefix varint count, then count x `u32` BE, each <= 4 | `+0x40` |
| 4 | points per attribute | prefix varint count, then count x `u32` BE, each <= 700 | `+0x20` |

The bounds are the client's own asserts, read from the code: `FUN_141788630` refuses an
index above 4 and `FUN_14279bb40` refuses a points value above 700. Both vectors are
`AZStd` small vectors with room for 6 entries. The client builds the message in
`FUN_142760cf0`, whose only static caller is `FUN_1427789a0`: it walks an attribute list (a
count above 5 logs and returns) and hands over the two vectors plus two `u64` fields taken
from the character component (`FUN_1416c1c40`, and `*(player+0x88)` via `FUN_1416be9f0`).
The live `+` click does **not** reach that path — `FUN_1427789a0`, the builder and the
writer each recorded 0 hits across the two live sessions — so `FUN_1427789a0`'s own UI
trigger is still unidentified, and calling it "the character-panel path" was an inference
the live result does not support. Those two `u64` are most likely a 16-byte character
id; they are **named by position only and their semantic identity is not proven**.

**What the server must do:** handle `0x5de`, then change the attribute replicated state;
the `Attribute` family has zero reply messages, so nothing is sent back. **Evidence word:
measured** — order and codec come from the writer and the reader independently, and a live
record now matches them field for field (step 4 of `INTERACTION-DECOMP-PLAN.md` closed
2026-10-27, below). Client build `30fe6461...`.

**Live attempt, 2026-10-27 — negative, the click never reached the code.** One measured
session on the same build reached the world (`player spawn succeeds`, `InGame`, 26 slice
lines) and opened the `k` panel (`toggleSkillsComponent`, in-game title *Personaje*), whose
ATRIBUTOS tab rendered **239 PUNTOS DISPONIBLES** with a `+` per attribute. Two left-clicks
were sent at the FUERZA `+` centre (client-local `(531, 226)`, read off the shrink-image
pipeline and mapped back through the window scale), one plain and one under a Frida hook.
Neither produced a `0x5de`: `re segment-types` over the five click windows found only
`0x635` and `0x15d`, and `re field-differential --type 0x5de` found **0 bodies**. A read-only
Frida hook on the builder `FUN_142760cf0` and the writer `FUN_1427484d0` (both prologues
valid) recorded **0 hits each** for the whole window, so the client never even composed the
message. That resolves the 2026-10-26 ambiguity ("whether the click landed on the `+` is not
proven") in the negative direction — the spend path was never entered, and the attribute
stayed at 5 with 239 points still available. A click that does not reach the spend code
cannot confirm the layout, so field-for-field step 4 stays open and the evidence word stays
**partial**. Failed hypothesis: a plain `+` click on the replay-driven character panel
reaches `FUN_142760cf0`; it does not. Evidence:
`.azoth/logs/run-20261027-attr-spend-5de/`.

**The real trigger, 2026-10-27 — the `+` never sends; `ApplyAttributeChanges` does.** The only construction path for a `0x5de` object is the builder `FUN_142760cf0` (it is the only `lea` of the message vtable `0x1480b7508` outside the message constructor). Its only static caller is `FUN_1427789a0`, whose only static caller is `FUN_142778890`, and that function sits in a method-table slot at `0x1480bb5c8` next to the string `AttributeComponentClientFacet`. `FUN_1427789a0`'s else branch logs `AttributeComponentClientFacet` plus `"Attempting to ApplyAttributeChanges from remote entity."`, which names it: it is the `AttributeRequestBus` method **`ApplyAttributeChanges`** (method string `0x14841b508`). The same bus exposes `AddPendingPointsToAttribute` (`0x14841b4b0`), `RemovePendingPointsFromAttribute` (`0x14841b488`), `CancelPendingAttributePoints` (`0x14841b4d0`), `ResetAllAttributePoints` (`0x14841b4f0`) and `AddAttributePointsToPool` (`0x14841b468`), and the HUD reads `Hud.LocalPlayer.Attributes.PendingPoints` / `UnspentPoints` / `SpentPoints` / `BonusPoints`. So the `+` control **stages pending points** and `0x5de` is composed only when the client **applies** the pending allocation. That explains both 2026-10-27 live sessions exactly: they clicked the `+` dead-centre and the builder and writer recorded 0 hits, because the `+` was never the sender. The next live provocation must drive the apply/confirm, not the `+`. **Not yet measured:** which UI control invokes `ApplyAttributeChanges`.

**Live positive, 2026-10-27 — the APPLY step composes a real `0x5de`; evidence word now `measured`.** One measured session on build `30fe6461...` (world env: `AZOTH_REPLAY_LOCAL_PLAYER_UUID=character`, `AZOTH_REPLAY_STATE_STREAM=1`, `_SEQ=1`, `_MIN_SEQ=0x94`, `_ONLY_RECORD=1`, `_PERIOD_S=0.25`; world confirmed `state-stream-armed ... only_record 1, player_record 1, period_s 0.25`) drove the confirm. The character panel (`k`) rendered **239 PUNTOS DISPONIBLES**; a click on the FUERZA `+` staged one point (FUERZA 5→6, points 239→238) and activated the **`Asignar`** button, and a click on `Asignar` — the Confirm/Apply control that appears once pending points exist — fired, in the same instant, the read-only hooks: `FUN_1427789a0` (`ApplyAttributeChanges`) ×1, the builder `FUN_142760cf0` ×1 and the writer `FUN_1427484d0` ×1. The `+` alone fired none. On the wire the world logged `inbound-typed channel 0 type 0x5de type_dec 1502 size 54` at the exact apply time, and `re segment-types` over the session tail reported `0x5de` present only in the apply window (`AttributeComponentServerFacet_RequestSpendAttributePoints`, total 1). The record body (26 bytes, consumed exactly) is `0e 05 59 2a 1d 48 c4 17 | bf 85 31 4b bc 4a 95 1a | 01 00 00 00 02 | 01 00 00 00 01`: `field_a` u64 BE `0xe05592a1d48c417` and `local_actor_id_word0` u64 BE `0xbf85314bbc4a951a` (byte-identical to the builder's `*param_2`/`*param_3`), then a varint-counted u32 attribute-index vector `[2]` (≤4) and a varint-counted u32 points vector `[1]` (≤700) — the static layout **field for field**. `re field-differential --type 0x5de` used to return **0 bodies**: its channel-0 reader wanted the `00 01` marker at offset 0 while a client channel-0 record carries it at offset 24 (record header + 16-byte actor id == `1a 95 4a bc 4b 31 85 bf be 37 c3 d8 59 26 18 e0`). That was a tool gap, not a missing message, and it is **fixed (2026-10-27)**: `_channel0_body` now tries offset 0 then 24 (offset 0 first, so server records are unchanged — the 0x635 channel-1 path and its 20,000-body read are identical before and after), pinned by `reverse/tools/tests/test_field_differential.py::Channel0ClientRecordTest`, and `--type 0x5de` now returns the single 26-byte body. **Attribute index → attribute (settled 2026-10-27).** The wire index is the `CharacterAttributeType` enum. Its own name table — six `lea`s 15 bytes apart in one function (`0x144f48591`…), in the order `Constitution`, `Focus`, `Strength`, `Dexterity`, `Intelligence`, `NumAttributeTypes` — puts **Strength at 2**, which is exactly the index the live FUERZA click sent. So: **0 Constitution, 1 Focus, 2 Strength, 3 Dexterity, 4 Intelligence** (5 = `NumAttributeTypes`, the sentinel the `<=4` assert excludes). `Strength = 2` is measured (live); the other four follow from that name order and are consistent with it, not independently proven. Evidence: `.azoth/logs/run-20261027-attr-apply-5de/`.

## Correction

The `+` button does not send `0x5de`; it only stages pending points, and the message is composed on the Apply control (`Asignar`) through `ApplyAttributeChanges` (`FUN_1427789a0`). Calling that path "the character-panel path" was an inference the live run did not support, and the earlier 0-body `field-differential` result was a tool gap (channel-0 body at offset 24) now fixed.
