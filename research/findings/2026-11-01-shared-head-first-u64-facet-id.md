---
id: finding-2026-11-01-shared-head-first-u64-facet-id
date: 2026-11-01
title: The shared head's first u64 is the sending facet's registered local id
status: current
replaced_by:
evidence: [decompile, live]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: [0x14144a9f0, 0x141464890, 0x14167c560, 0x14167c760, 0x1416af8e0, 0x1416c1c40, 0x1417b59d0, 0x1417db3d0, 0x1417db510]
cards: [msg.contracts-lookup-contracts-by-participant, msg.grid-tracking-update-phasing, msg.objectives-notify-open-ui-screen, msg.objectives-set-objective-auto-pinning, msg.objectives-update-tracked-objectives, msg.receive-settings-from-client, msg.request-spend-attribute-points, msg.server-equip-item, msg.set-replicate-storage, msg.territory-detector-attempt-territory-unlock, msg.time-sync-to-client]
runs: []
source: research/atlas/meanings.md:3759-3833
---

## The shared head's first u64 is the sending facet's local id (2026-11-01)

This closes the recipe the section above left open ("find the writer of
`[[GDE+8]+8]` and of `[GDE+0x10]`, or the facet registration that stamps them, and
see what it calls them"). Both were found, and the client names the value itself.
Client build `30fe6461...`. Layout is untouched: the field is still `u64be` at
body offset `0x00`, eight bytes, object slot `msg+0x08`.

**The two terms have writers, and one of them is an id dispenser.**
`FUN_1416c1c40(facet)` is `*[*[facet+8]+8] + *[facet+0x10]`, and both slots are
written by one function, `FUN_141464890(facet, object)`:

| slot | written with | what that is |
| --- | --- | --- |
| `facet+0x10` | `FUN_14144a9f0(0x14a3105c0)` | the next id from a global dispenser: a cursor at `+0x9a0`, an id array at `+0x9b0`, refilled by `func_0x0001414a0d70` when the block is spent |
| `facet+0x08` | `FUN_1417db510(serverGdeRef)` | the object the GDE's own server-GDE reference resolves to, i.e. `*(serverGdeRef+8)` or the result of resolving its id at `+0x20` through `FUN_1416af8e0`; `0` when the reference has no live target |

`FUN_141464890` has one caller, `FUN_14167c760` - the ClientGDE attach -
which also sets `facet+0x78 = context`, `facet+0x60 = entity`, `+0x40/+0x48`
and `+0x58` from the server-GDE reference, then stores the GDE back-pointer in
the facet (`*(facet+8) = gde`). So `[facet+0x10]` is stamped per facet at attach
and `*[*[facet+8]+8]` is a base read off the resolved server-GDE object; the
accessor returns `0` when that base object is absent.

**The value is the facet's registry key, so the client itself names it.**
`FUN_14167c760` then calls `FUN_14167c560(facet)`, which is the facet
registration:

1. it computes `key = FUN_1416c1c40(facet)` and skips everything when the key is
   `0`;
2. it looks the key up in the facet map at `context+0x148` (find `FUN_1417db3d0`)
   and stores `{ key, facet }` in the parallel slot array at `context+0x1b0`
   (stride `0x10`) when the key is new;
3. when the key was **already taken** it logs `facetCount`,
   `existingFacetName`, `collidingLocalId`, `collidingFacetName` and the message
   **"We got a collision on facets IDs, RMIs may fail to be delivered to this
   facet."**

The same map is torn down by `FUN_1417b59d0(context, &key)`, which logs `facetId`
with **"Failed to unregister the facet."**; its sibling on the same object is the
entity map at `+0x280` with `entityId` / `entityCount` / "Failed to unregister
entity.", which is how we know the first one is the *facet* map rather than a
field-name guess. This is the same registry the RMI dispatcher reads: the
previous entries here document `FUN_1416bcba0` indexing `registry+0x1b0` with
"object pointer at `+8`" - which is exactly the `{ key, ptr }` pair written here -
and the dispatch failure line is `RMIDispatch: The facet target ID couldn't be
found {targetLocalId: ...}`.

**So the chain closes end to end.** `field_a` is the id the sending facet
registers itself under in the context's facet map (`facetId`), the id the
dispatcher looks up as `targetLocalId`, and the first 8 bytes of the 16-byte
target a reply must carry. The live 2026-10-13 walk of that registry is the
byte-level corroboration: `93a3e477cb5fd51e` was one of the four local ids
registered for `TimeComponentClientFacet`, and it is the `field_a` of the
`0x1098` body; a reply addressed to it dispatched 642/642 (`levers.md`).

**What the per-facet observation rules out, and what it does not.** One value
per facet, not per message and not per session (the table above: `0x5b2` and
`0xa95` share `180f8d4e573697c6`, `0x9fc` keeps `4c0c0ed6478a69da` across four
sessions while every other facet in those same sessions holds a different
value) rules out a nonce, a
sequence number, a timestamp, a per-message parameter, a per-session id and any
heap or arena address. On its own it does **not** separate a per-instance id from
a per-*type* id - the fixtures hold one instance per facet type - and it says
nothing about where the value is stamped. The code is what separates them: the id
is handed out by a dispenser per attach, registered against the facet object, and
a duplicate is treated as an error that breaks RMI delivery, which is only
coherent for per-instance identity.

**What is still unnamed.** The base term `*[*[facet+8]+8]` is a `u64` read off the
object the server-GDE reference resolves to; its own writer is not named, and no
observed body distinguishes it from a constant offset. The *sum* is named and
registered, so the field's meaning does not depend on that slot being named - but
anyone re-deriving the value must not read `[facet+0x10]` alone as the id.
