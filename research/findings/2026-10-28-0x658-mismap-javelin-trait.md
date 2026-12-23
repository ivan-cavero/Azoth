---
id: finding-2026-10-28-0x658-mismap-javelin-trait
date: 2026-10-28
title: `0x658` mis-maps to Javelin trait `IGritComponentListener`; the real `ServerUnequipItem` is `0xf38`
status: current
replaced_by:
evidence: [decompile, static-data]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x658, 0xf38]
functions: [0x14680a4b0]
cards: []
runs: []
source: research/atlas/meanings.md:2707-2727
---

### `0x658` is a mis-map: it resolves to the Javelin trait `IGritComponentListener`, so the decode target is the real `ServerUnequipItem` at `0xf38`

The plan (`research/docs/INTERACTION-DECOMP-PLAN.md`) lists the entry point
`PaperdollComponentServerFacet_ServerUnequipItem` at wire `0x658`, and the derived tables
(`research/derived/wire-type-names.json` source `az-registry`, `input-contract.json`)
repeat it. **The client's own registration contradicts it.** `re message-names 0x658`
resolves index 1624 (GUID `9842bde5-2a7d-4388-b128-524347a9e18e`) to
`IGritComponentListener`, a **Javelin trait, not a `ClientMessages` type** (registration
lambda mangled `InstallRegistrationHook@VIGritComponentListener@Javelin@@...`, trait
`Javelin`). Its registration record `0x14680a4b0` installs a codec facet at descriptor+
`0x48` with vtable `0x148517878`, whose slot `+0x20` is `0x140294a00` - **not** the shared
marshal thunk `0x1414c0730` - and whose slot `+0x28` is `0x146564450`, which is **not
inside any `.pdata` function**. Wire `0x658` therefore has no `ClientMessages` writer/reader
and no field layout to read, so it is left out of the decode set on that ground alone. Its
sibling pair confirms the swap: `re message-names 0xf38` (index 3896, GUID
`8282246d-7664-4676-a8ce-05e04a9daacd`, one row above the already-decoded `0xf37`)
resolves to `PaperdollComponentServerFacet_ServerUnequipItem` through the same
`entry-match` path, and `wire-type-names.json` independently carries index 3896 =
`ServerUnequipItem` from the `rdata` source. The next subsection decodes that real
`ServerUnequipItem`.
