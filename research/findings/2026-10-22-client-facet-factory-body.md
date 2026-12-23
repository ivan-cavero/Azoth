---
id: finding-2026-10-22-client-facet-factory-body
date: 2026-10-22
title: A client facet factory calls CreateByName and stores the facet at owner+0x80
status: current
replaced_by:
evidence: [decompile, static-data]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033, 8654f01d324636d9f74f1c793b0cc4a417c3c5fa9847d9913c358ca29e0fdc8e]
wires: []
functions: [0x141699ac0]
cards: []
runs: []
source: docstring of reverse/tools/type/scan-client-facets.py, `git show 709b46af:reverse/tools/type/scan-client-facets.py`
---

The docstring gives no date for this reading; the date above is that of the 1.460 re-pin.

## The factory

`0x141699ac0` on 1.460 (`30fe6461`), the factory of `GameRigidBodyComponentClientFacet`:

```
48 8b 05 .. b7 c7 08              mov  rax,[rip+..]    ; global reflection registry 0x14a315278
48 8d 48 30                       lea  rcx,[rax+0x30]  ; its registration interface
48 8b 01                          mov  rax,[rcx]       ; interface vtable
89 7c 24 38 / 89 7c 24 30 / 48 89 7c 24 28             ; args 2..4 = 0 (edi zeroed by 33 ff)
48 8d 15 e1 46 9a 06              lea  rdx,[rip+..]    ; class name string 0x14803e250
48 89 54 24 20                    mov  [rsp+20],rdx    ; stack argument = name
45 33 c9                          xor  r9d,r9d
ba 90 01 00 00 / 41 b8 08 00 00 00                     ; size 0x190, align 8
ff 50 08                          call qword ptr [rax+8]   ; CreateByName
...
48 89 ad 80 00 00 00              mov  [rbp+0x80],rdi  ; owner+0x80 = the new facet
48 89 6f 08                       mov  [rdi+8],rbp     ; facet+8 = back pointer
```

The class name is therefore the rip-relative string the factory passes to `CreateByName`.

## The shared slots

Each class table ends `[A][B][factory][D][E]`. The four shared words are `.text` pointers
and move with the build; the shape does not. None of the 1.400 words occurs in the 1.460
image.

| Slot | 1.400 (`8654f01d`) | 1.460 (`30fe6461`) | Delta |
| --- | --- | --- | --- |
| A | `0x1406c7b30` | `0x1406c7cd0` | `+0x1a0` |
| B | `0x1416a1340` | `0x1416a1f50` | `+0xc10` |
| D | `0x14171a8b0` | `0x14171b6d0` | `+0xc20` |
| E | `0x1417aae90` | `0x1417abdd0` | `+0xf40` |

Both builds give the same 368 names over 369 tables. `everfall-re facets` replaces the
script and keeps the checks.
