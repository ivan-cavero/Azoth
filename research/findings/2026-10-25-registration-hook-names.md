---
id: finding-2026-10-25-registration-hook-names
date: 2026-10-25
title: Adjacency naming is disproven; registration-hook RTTI chain reliably names wire types
status: current
replaced_by:
evidence: [decompile]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: [0x1439ee450, 0x143a3da80]
cards: []
runs: []
source: research/atlas/meanings.md:1508-1535
---

## The three types the replay used to have no name for

`scan-wire-names.py` names a wire type by pairing it with a printable run in
`.rdata`, and that heuristic is now **disproven**. It is not merely imprecise: it
gives the proven `LevelInfoChangedMsg` GUID (`typeIndex[1635]`) **no name at
all**, because that GUID has no adjacent string. So every name in
`research/derived/wire-type-names.json` is a candidate, not an owner.

The reliable method is the client's own registration hook, and it is mechanical.
Each handled message has a lambda RTTI descriptor whose mangled name spells both
the message and its trait:

```
.?AV<lambda_1>@?1???$InstallRegistrationHook@V<Message>@<Trait>@@@Hub@Amazon@@YA_NXZ@
```

From that descriptor the chain is fixed: `lea rax,[td]; ret` thunk →
`.rdata` record where `rec[5]` is the thunk and `rec[4]` is the lambda body →
the body calls a small per-message function → that function does
`lea r11,[<guid string>]` → the dashed GUID → `typeIndex` → wire type. One parser
copy per registration, each with its own hard-coded `lea`, which is why the GUID
is never a 16-byte constant and why searching for the GUID as bytes finds nothing.

Validated on the control: `LevelInfoChangedMsg` → `0x663`. Reproduced
independently on `ObjectivesComponentServerFacet_UpdateTrackedObjectives` →
`0x5b2` (TD `0x14a1d8d50`, thunk `0x1439ee500`, body `0x1439ee450` → `0x143a3da80`,
`lea` at `0x143a3db31` → `0x148255808` = `298436a9-…`).
