---
id: finding-2026-10-26-651-player-spawn-point
date: 2026-10-26
title: 0x651 is ReceivePlayerSpawnPointMsg, a zero-body signal at ladder rung 16
status: current
replaced_by:
evidence: [decompile, capture]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x651]
functions: [0x1414e9550, 0x1416f3f40]
cards: []
runs: []
source: research/atlas/meanings.md:1701-1749
---

### `0x651` is `ReceivePlayerSpawnPointMsg`, a message with no body

One instance, 4 bytes: `00 01 91 19`. That is the typed header and nothing else,
so its body is zero length. A message that carries no data is a signal, and at seq
`0x07` it sits between the registration rungs and the rest of the handshake.

**The wire type is now named.** GUID `21207525-B448-4193-AACA-83D4F847929F`
(`typeIndex[1617]`), and the registration hook resolves it to
`ReceivePlayerSpawnPointMsg@ClientViewListenerTrait@Javelin`:

| Step | Evidence |
| --- | --- |
| GUID string | `.rdata` `0x14802b000` = `21207525-b448-4193-aaca-83d4f847929f`, plain and lowercase |
| `lea` site | `0x1416f3ff1` inside `0x1416f3f40-0x1416f4138`, the per-message type-record function |
| lambda body | one caller of that function, `0x1414e9550` |
| record | `0x14800fe90`, `rec[1]` = `0x1414e9600` |
| thunk | `0x1414e9600` = `lea rax,[0x14a15aa90]; ret` |
| TypeDescriptor | `0x14a15aa90` = `.?AV<lambda_1>@?1???$InstallRegistrationHook@VReceivePlayerSpawnPointMsg@ClientViewListenerTrait@Javelin@@@Hub@Amazon@@YA_NXZ@` |

This one has **two** signals only, and that is the honest count: the TypeDescriptor
(the compiler wrote the name) and the trait registry, which independently reads the
same mangled hook name out of `.rdata`. The adjacency heuristic gives it **no** name
at all — the GUID is a lone lowercase run with no printable neighbour — so the one
method known to be broken is silent here rather than agreeing, and this name rests
on the hook alone.

It also fits the ladder without being used as evidence for itself: the rung it sits
under is `WaitingForSpawnPoint` (16), and its trait is `ClientViewListenerTrait`, the
listener side rather than the player-manager side. A zero-length "spawn point is
ready" signal arriving after registration and before level info is exactly the shape
rung 16 needs.

**What this does not prove.** `0x651` is *not* the message that moves the client out
of rung 15. The world-entry ladder above records that the actor game connection
reaching state 2 does that, and this record arrives after registration, at the same
rung, as a notification. Sending it does not substitute for the transport work. And
the body is empty, so there is no field to name: the whole record is the name.

**In the Rust ladder since 2026-11-09.** `everfall-world`'s plan now carries it as
`Rung::SpawnPoint`, framed from the wire id alone (`typed_record(0x651, &[])`) because
a card with no fields has no body to encode. What that establishes is the ORDER, not
the effect: the record encodes to `00 01 91 19`, which is byte-for-byte what
`0x7_T0x651_R.bin` holds, and the oracle now places it between the self-identification
and the level info, exactly where the capture has it (seq `0x07`). It does not
establish that the client accepts it, and it does not move the client out of rung 15 -
that is still `[carrier+0xA0] = 2`. Note also that the earlier ladder skipped it: the
plan went `0x65c` -> `0x663`, so the Rust server sent a sequence the capture never
does.
