---
id: finding-2026-10-25-18a6-update-phasing
date: 2026-10-25
title: 0x18a6 is GridTrackingComponentClientFacet_UpdatePhasing, a 40-byte keepalive
status: current
replaced_by:
evidence: [decompile, capture, live]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x18a6]
functions: [0x14153aa00, 0x1416d5340]
cards: []
runs: []
source: research/atlas/meanings.md:1666-1700
---

### `0x18a6` is `GridTrackingComponentClientFacet_UpdatePhasing`

Four instances, 40 bytes each, at seq `0x0b`, `0x38`, `0x53` and `0x68`. The body
is identical except the **last byte**, which increments: `01`, `02`, `03`, `04`.
That is a sequence number, so this is a keepalive rather than an event. Its
16-byte id is `f8 cb ed 57 c6 8b 18 f4 bf 85 31 4b bc 4a 95 1a`, which is **not**
the player's actor id; as a GUID with the first three fields little-endian it is
`57EDCBF8-8BC6-F418-BF85-314BBC4A951A`.

**The wire type is now named.** GUID `D33230C8-9B7C-4B25-AFAA-254F8875A606`
(`typeIndex[6310]`), and the registration hook resolves it to
`GridTrackingComponentClientFacet_UpdatePhasing@ClientMessages@Javelin`:

| Step | Evidence |
| --- | --- |
| GUID string | `.rdata` `0x14802c838` = `{D33230C8-9B7C-4B25-AFAA-254F8875A606}`, uppercase and braced |
| `lea` site | `0x1416d53f1` inside `0x1416d5340-0x1416d5538`, the per-message type-record function |
| lambda body | one caller of that function, `0x14153aa00` |
| record | `0x148029878`, `rec[1]` = `0x14153aab0` |
| thunk | `0x14153aab0` = `lea rax,[0x14a157630]; ret` |
| TypeDescriptor | `0x14a157630` = `.?AV<lambda_1>@?1???$InstallRegistrationHook@VGridTrackingComponentClientFacet_UpdatePhasing@ClientMessages@Javelin@@@Hub@Amazon@@YA_NXZ@` |

Three independent signals agree. The name string is also in the image at
`.rdata` `0x14802c7e0`, `0x59` bytes before its own GUID, so this is one of the
rare cases where the adjacency heuristic happens to be right too. And the name
is one of the five live facet names the official 1.460 session logged
(`builds.json`, `rmi_names`), measured on a different run of the same build.
The trait is `Javelin::ClientMessages` per `aoi-trait-registry.json`, which is
the client-facing set.

What the fields mean is **not** settled by the name. The body still carries the
shared nonce block above, and the counter is a sequence number whose start value
is unknown. The name says what the client does with the record (phasing update
for the grid-tracking component); it does not name the 16-byte id at `0x04`.
