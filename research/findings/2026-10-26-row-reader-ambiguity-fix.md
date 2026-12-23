---
id: finding-2026-10-26-row-reader-ambiguity-fix
date: 2026-10-26
title: The 796 duplicate GUID names were a row-reader defect; 48-byte rows name one GUID each
status: current
replaced_by:
evidence: [decompile, static-data, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: []
cards: []
runs: []
source: research/atlas/meanings.md:1536-1604
---

### One GUID, one row: the ambiguity was the tool

The first full sweep named 3,390 of the 7,052 type-table entries but reported **796
of them with two or more names for one GUID** -- 23% of everything named. That
looked like the client reusing a GUID, or the table genuinely being many-to-one. It
was a defect in the reader.

The registration table is a run of **48-byte rows**. Each row begins with the
address of the registration lambda that owns it, and carries that row's
type-descriptor thunk at `+0x08`. The tool used to read eight consecutive qwords
from the **table base** and treat each as a descriptor of the type being named, so
a row's answer included its neighbours'. Almost every ambiguous type resolved to
exactly the pair *slot 1* and *slot 7* -- `+0x08` and `+0x08+48` -- which is one
row and the next one. That uniformity is what gave the defect away: a real
many-to-one mapping would not land on two fixed offsets.

The rule that fixes it: the row owning a lambda is the row whose first qword **is**
that lambda, and its own descriptor is that row's second qword. Measured on build
`30fe6461`:

| Check | Result |
| --- | --- |
| The 796 ambiguous types, re-resolved | **796/796** return exactly one name |
| The 2,594 previously-unambiguous types | **2,576 agree, 18 return nothing, 0 contradict** |
| The 7 replay types with independently known names | **7/7 correct** |

The full sweep was then regenerated (`research/derived/message-names.json`, 31m55s)
and the result is stable rather than merely larger. Across the whole 7,052-entry
table: 3,390 named, 97 with no hook record, 3,565 with no GUID string -- the same
counts as before, so nothing was invented and nothing was lost. Every named row now
holds exactly **one** name where 796 held more. `resolution` splits them 3,372
`entry-match` and 18 `slot-scan`, and against the previous artifact **no
previously-unambiguous row changed its name at all** (2,594 compared: 0 changed, 0
lost, 0 gained). A tie-breaker that quietly rewrote settled answers would have been
worse than the ambiguity it fixed; this one did not touch them.

The third row is the one that makes this a measurement instead of a tidy-up, and
`0x663` is inside it: the tie-breaker returns `LevelInfoChangedMsg` alone, where the
old slot scan also offered `State` -- and `LevelInfoChangedMsg` is proven
independently by decompiling that message's handler, not by this tool.

The 18 misses matter and are why the rule is a **tie-breaker, not a replacement**.
When the row layout does not apply it returns nothing (for instance `0x96`
`UnregisterProxyMsg`, whose owning row's descriptor thunk is not the
`lea rax,[rip]; ret` shape the resolver expects), and the caller falls back to the
slot scan. So the rule can only ever *narrow* a set of candidates, never remove a
name that the slot scan had alone. Uniqueness on its own would have been easy to
fake by picking a wrong-but-consistent row; that is exactly what the fallback and
the ground-truth set exist to prevent.

One caveat that falls out of the fix and should not be read past. The type table
holds **trait** registrations as well as message ones, and the mangled name spells
which: `InstallRegistrationHook<VPersistenceRestoreListenerTrait@…>` takes a trait as
its template argument, while `InstallRegistrationHook<VLevelInfoChangedMsg@…>` takes a
message. The tie-breaker can therefore return a name ending in `Trait` for a wire
number -- `0x19` comes out `PersistenceRestoreListenerTrait`, where the slot scan had
offered `AckMovementMsg`. Both are real entries in the table; which one owns that GUID
is **not established**, and the ground-truth set of seven contains no such case, so the
7/7 result says nothing about it. Until a case like that is settled independently, a
row whose answer ends in `Trait` should be read as "this GUID belongs to a trait
registration, or to the message the slot scan offered" and not as a decision. The
regenerated table has **85** such rows, 21 of them among the 796 that were previously
ambiguous -- the other 64 were already single answers, so they are not a new risk.

What this changes for the Rust port: the type table can be read as a map from wire
number to one name, with the candidate list retained beside it as provenance
(`resolution: entry-match` versus `slot-scan`). What it does **not** change: these
are names for types, not field layouts. A named type still has an unmeasured body.
