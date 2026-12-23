---
id: finding-2026-10-26-reversed-walk-tool
date: 2026-10-26
title: Reversed registration walk is now a tool; GUID lea-site search needs both cases and forms
status: current
replaced_by:
evidence: [decompile]
builds: []
wires: []
functions: []
cards: []
runs: []
source: research/atlas/meanings.md:1750-1774
---

### Method note: the reversed walk

Both names above were produced by walking the chain in `commit b7d106e` **backwards**,
from the GUID string to the name. That direction is worth recording because it is the
one that generalises: given any wire type, read its `typeIndex` GUID, find the GUID
string in `.rdata`, take its `lea` sites, resolve the containing function, take that
function's callers, and read the thunk in the caller's record. It is the same chain,
so a name found this way is exactly as strong as one found forwards.

The two controls were re-run first and both reproduce: `0x663` →
`LevelInfoChangedMsg` and `0x65c` → `PlayerManagerSelfIdentificationMsg`. A GUID whose
`lea` site is in a function with **no** hook record returns nothing rather than a
guess, which is what happens for `0x18a6`'s second `lea` site at `0x14175a75b`.

**It is now a tool, not a procedure.** `python ef.py re message-names <wire…>` runs the
walk for any type id, and `--check` refuses to work if the two controls stop
resolving. Two details cost real time and are worth not rediscovering:

* The GUID text must be searched in **both cases and both forms**. `0x663`'s is plain
  uppercase, `0x65c`'s is plain lowercase, `0x18a6`'s and `0x1a59`'s are braced
  uppercase. Missing the plain-lowercase form silently dropped the `0x65c` control.
* `PE.xrefs_to_va` walks `.text` in Python and measured **5.07 s per wire type**,
  which is 595 minutes for the whole table. One `lea` map built once with
  `bytes.find` brings it to 210 ms per type. Same answers, 24× faster.
