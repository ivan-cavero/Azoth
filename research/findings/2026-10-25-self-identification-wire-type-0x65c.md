---
id: finding-2026-10-25-self-identification-wire-type-0x65c
date: 2026-10-25
title: PlayerManagerSelfIdentificationMsg is wire 0x65c, and its trait has six resolved members
status: corrected
replaced_by:
evidence: [decompile, static-data, capture, live, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: [0x1414f2940, 0x1416ec940, 0x146163290, 0x1461aaa00, 0x146455ec0]
cards: [flow.world-entry, flow.world-entry.rung.self-identification]
runs: []
source: research/atlas/meanings.md:3834-3931
---

## Next meaning to earn

The handler is settled. `FUN_146455ec0` on build `30fe6461…` is the client's
`PlayerManagerSelfIdentificationMsg` handler, and its decoded struct is named
(`0x38` bytes: u32, `std::vector<u32>`, u8, u64, u32; the u8 at `0x28` is the
debug-cvar spawn switch). The old `0x146454c00` note sits `0x10c0` below it,
which is consistent with the same function on the previous build, but that is
inferred: the `8654f01d…` image is not on this machine, so the old address was
not re-checked.

**The wire type is settled: `0x65c`.** Measured 2026-10-25 on build `30fe6461…`
by walking the client's own registration hook, and validated against a control.
The chain, every link re-checked by hand:

| Step | Evidence |
| --- | --- |
| lambda TypeDescriptor | name at `0x14a15a2c0` = `.?AV<lambda_1>@?1???$InstallRegistrationHook@VPlayerManagerSelfIdentificationMsg@ClientMessagesTrait@Javelin@@@Hub@Amazon@@YA_NXZ@`, TD `0x14a15a2b0` |
| thunk | `0x1414f2b00` = `48 8d 05 a9 77 c6 08 c3` (`lea rax,[0x14a15a2b0]; ret`) |
| record | `0x148012b10`, `rec[5]` = the thunk, `rec[4]` = `0x1414f2940` (the lambda body) |
| lambda body | `0x1414f2940`: `call 0x146163290` (registry), `call 0x1416ec940` (type record), `call 0x1461aaa00` (install) |
| GUID string | inside `0x1416ec940`, `lea r11,[rip+0x6917808]` at `0x1416ec9f1` → `0x148004200` = `169443e0-a508-4653-b437-49b7a195f69c` |
| wire type | `typeIndex[1628]` = that GUID, and `9c 19` is prefix varint 1628 = **`0x65c`** |

The whole trait resolves by the same walk, and four of these six wire types had
no name before:

| Member | Wire | Index | GUID string | `lea` site |
| --- | --- | --- | --- | --- |
| `DebugCommandResponseMsg` | `0x66` | 102 | `0e86f8d7-3340-4396-b944-ba79385b394a` | `0x1416c91f1` |
| `State` | `0x2f` | 47 | `c1b677cf-2812-4c22-8ce3-756e863c8d82` | `0x141701bf1` |
| `PlayerManagerSelfIdentificationMsg` | **`0x65c`** | 1628 | `169443e0-a508-4653-b437-49b7a195f69c` | `0x1416ec9f1` |
| `PlayerManagerRejectedMsg` | `0x65e` | 1630 | `dcb01cb8-d04a-40ea-a3af-96604fe322fb` | `0x1416ec7f1` |
| `LevelInfoChangedMsg` | `0x663` | 1635 | `45918D03-02E7-42A4-8A30-1B205F8C37FE` | `0x1416dfff1` |
| `RemoteConfigChangedMsg` | `0x667` | 1639 | `51a74e6c-7053-4214-a735-f6448cd66517` | `0x1416f71f1` |

`PlayerManagerRejectedMsg` at `0x65e` is the natural pair for
self-identification: the accept and the reject of the same exchange. Four of the
six are consecutive in the index (1628, 1630, 1635, 1639), which is a second,
independent signal that they belong to one trait.

Note for anyone re-running this: `pe.va_to_foff()` is **not** `va - image_base`.
Sections are aligned, and subtracting the base reads the wrong bytes.

The whole trait resolves by the same walk, and four of these six wire types had
no name before. Every row below was read from a `lea` inside the per-message
type-record function, so each has its own address:

| Member | Wire | Index | GUID string | `lea` site |
| --- | --- | --- | --- | --- |
| `DebugCommandResponseMsg` | `0x66` | 102 | `0e86f8d7-3340-4396-b944-ba79385b394a` | `0x1416c91f1` |
| `State` | `0x2f` | 47 | `c1b677cf-2812-4c22-8ce3-756e863c8d82` | `0x141701bf1` |
| `PlayerManagerSelfIdentificationMsg` | **`0x65c`** | 1628 | `169443e0-a508-4653-b437-49b7a195f69c` | `0x1416ec9f1` |
| `PlayerManagerRejectedMsg` | `0x65e` | 1630 | `dcb01cb8-d04a-40ea-a3af-96604fe322fb` | `0x1416ec7f1` |
| `LevelInfoChangedMsg` | `0x663` | 1635 | `45918D03-02E7-42A4-8A30-1B205F8C37FE` | `0x1416dfff1` |
| `RemoteConfigChangedMsg` | `0x667` | 1639 | `51a74e6c-7053-4214-a735-f6448cd66517` | `0x1416f71f1` |

Five of the six are consecutive in the index (1628, 1630, 1635, 1639 with 0x66
and 0x2f as the two outliers), which is itself a second signal that they belong
to one trait. `PlayerManagerRejectedMsg` at `0x65e` is the natural pair for
self-identification: the accept and the reject of the same exchange.

**Control, and the reason the old answer was wrong.** The identical method on
`LevelInfoChangedMsg` yields `45918D03-02E7-42A4-8A30-1B205F8C37FE` →
`typeIndex[1635]` → `0x663`, which is independently proven. That same control
exposes the defect in `research/derived/wire-type-names.json`: it gives
`typeIndex[1635]` **no name at all**, because it pairs a name with a GUID by
`.rdata` adjacency, and the proven LevelInfoChanged GUID has no adjacent name.
So `wire-type-names.json` naming `0x65c` `LastSpawnedBotCharacterId` was
adjacency, not ownership: three names (`LastSpawnedSlice`,
`LastSpawnedSlicePosition`, `LastSpawnedBotCharacterId`) run consecutively before
the `169443e0` GUID. The earlier "`0x65c` is eliminated" conclusion was built on
that heuristic and is withdrawn. `0x5d1` (GUID `60a51dfc-…`) is **not** this
message.

The lab already agreed with this and the prose did not: `levers.md` has
`AZOTH_REPLAY_SELFIDENT_GUID`, which fills the redacted 16-byte GUID at `0x65c`
body offset `0x05`. The code treated `0x65c` as the self-identification record
all along.

Three things are still open, and they are body questions now, not type questions:

1. **The lab body is the wrong size.** The real record in the official 1.365
   replay is 12,706 bytes (seq `0x06`, direction R). The lab carries 21 bytes
   with an empty vector. The body is 12,702 bytes, and the model
   `4 + 4 + 4c + 1 + 8 + 4 = 21 + 4c` gives `c = 3170.25` — off by exactly one
   byte, so the vector layout is **not** confirmed. Something in the model is
   missing a byte or an element is not 4 bytes wide.
2. **What order do the fields take on the wire?** Unchanged: shape agreement is
   not proof of order, and the only live test of the 21-byte body was the
   two-rung burst that raised an access violation at `0x146b6f1be` on 1.400
   (2026-09-18). It has failed once.
3. **What does the vector carry?** Still the only variable-length member and
   still unread by the handler. At 12.7 KB it is not a small list.

Until those are settled, `flow.world-entry.rung.self-identification.body` stays
unproven and Rust does not encode this body. Encoding the wrong 21-byte body
under the right type id is how the 1.400 crash happened.

## Correction

Open item 1 below, the size of the `0x65c` body, is settled: `finding-2026-10-26-0x65c-grid-body-measured` measures a 135-byte prefix, a 56x56 grid and a 27-byte tail, 12,706 bytes in total.
