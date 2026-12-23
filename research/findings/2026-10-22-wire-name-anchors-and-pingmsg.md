---
id: finding-2026-10-22-wire-name-anchors-and-pingmsg
date: 2026-10-22
title: Where the eight anchor wire names sit on 1.460, and PingMsg carries two type ids
status: current
replaced_by:
evidence: [static-data, capture]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x15d, 0x2d6, 0x2e3, 0x2e4, 0x635, 0x1078, 0x1096, 0x1097]
functions: []
cards: []
runs: []
source: docstring of reverse/tools/type/scan-wire-names.py, `git show 709b46af:reverse/tools/type/scan-wire-names.py`
---

## Anchors

For each wire number: the GUID from the type table, found as a dashed lowercase string in the
image, and the name read before it. Numbers are file offsets; add `0x140000000` for a VA.

| Wire | Name | GUID offset | Name offset | Bytes between |
| --- | --- | --- | --- | --- |
| 349 | `PingMsg` | `0x7f48328` | `0x7f482f8` | see below |
| 726 | `StartMovementCommunicationMsg` | `0x857ec58` | `0x857ec38` | 3 NULs |
| 739 | `AckMovementMsg` | `0x857ef08` | `0x857eef8` | 2 NULs |
| 740 | `CommitMovementMsg` | `0x857f380` | `0x857f368` | 7 NULs |
| 1589 | `ActionListComponentServerFacet_ReceiveInputFromClient` | `0x838abb8` | `0x838ab80` | 3 NULs |
| 4216 | `ReceivePlayerPositionClientMsg` | `0x82eaa90` | `0x82eaa70` | 2 NULs |
| 4246 | `TimeComponentClientFacet_SyncTimeChange` | `0x82ff020` | `0x82feff8` | 1 NUL |
| 4247 | `TimeComponentClientFacet_SyncDayPhase` | `0x82fdf70` | `0x82fdf48` | 3 NULs |

Each of those GUID strings occurs once in the image. So do seven of the name strings;
`PingMsg` also appears inside the field name `isPingMsg` at `0x83e28f2`. All 7,052 GUIDs
match the ones recorded for 1.400, so the wire numbers did not change between the builds; the
string layout did.

## PingMsg

The block is `PingMsg\0{85C7E01E-...}\0\0 6a379fb8-...`, and both ids are in the type table:
349 holds `6a379fb8` and 5867 holds `85C7E01E`. The dashed id is the one used on the wire:

- `ApplyResourcesCondition\0{96245228-...}\0\0 1db27353-...` has the same shape, and there the
  braced id is not in the type table at all.
- `research/derived/inbound-requests.json` shows wire 349 on channel 0 with `6a379fb8`.

The AZ registry also names 5867 `PingMsg`: the same class, its own id.

## Coverage

On 2026-10-22 the table named 2,037 of 7,052: 1,398 from `.rdata` and 639 from the AZ
registry, with 178 ambiguous names. 536 unnamed wires had a braced GUID string, which this
scan does not read. After the 2026-10-25 fixes it names 2,559
([finding](2026-10-25-presence-addactor-type-121.md)).

`everfall-re wire-names` replaces the script.
