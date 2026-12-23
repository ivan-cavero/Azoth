---
id: finding-2026-10-22-az-descriptor-field-block-anchors
date: 2026-10-22
title: Three anchors for AZ descriptors with a pointer block, and PhysicsTrait's GUID is unpaired
status: current
replaced_by:
evidence: [static-data, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x1b88, 0xadc, 0x2b1, 0x3a5]
functions: []
cards: []
runs: []
source: comments of reverse/tools/type/scan-az-types.py, `git show 709b46af:reverse/tools/type/scan-az-types.py`
---

## Anchors

On 1.460 a descriptor may be name, NUL padding, a block of `.text` pointers, then the braced
GUID. Offsets are file offsets of the name and the brace. Each pair was also in the 1.400
registry and in the type table.

| Name offset | Brace offset | Pointer qwords | Wire | Name | GUID |
| --- | --- | --- | --- | --- | --- |
| `0x8137680` | `0x81376f0` | 6 | 7048 | `GlobalStorageComponentClientFacet_ReceiveStorageSearchItems` | `aa0a0b64-475a-4828-a050-7b1a3f045493` |
| `0x8137410` | `0x81374d8` | 15 | 2780 | `PlayerPositionTrackingComponentServerFacet_RequestAISpawnManagerDebugInfo` | `6eb512fd-da31-4243-82ae-fb8903e9ea77` |
| `0x857aed0` | `0x857af48` | 12 | 689 | `HubEndpointSharingTrait` | `36a8e1bc-c145-4bd1-8354-78c8b644decd` |

The pointer form agreed with the independent `.rdata` name route 12 of 13 times; the NUL
form, 58 of 60.

## Unpaired

The GUID `F05E34C6-AF1E-476D-9472-5FC118FC4503` sits about 40 bytes before the name
`PhysicsTrait` with no braces. Pairing it with `PhysicsTrait` or `PhysicsTrait::State` is an
inference from distance, not from layout. The trait's messages come from the mangled names
and do not depend on it.

`everfall-re az-types` replaces the script.
