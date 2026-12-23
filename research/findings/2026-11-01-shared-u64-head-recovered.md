---
id: finding-2026-11-01-shared-u64-head-recovered
date: 2026-11-01
title: The shared 2×`u64` BE head is the sending facet's identity: `local_facet_id` and `local_actor_id_word0`
status: current
replaced_by:
evidence: [decompile, capture]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: [0x140877280, 0x14087af30, 0x1414dbca0, 0x14150e670, 0x14165c230, 0x1416be9f0, 0x1416c1c40, 0x142760cf0, 0x142a5c250, 0x142a644e0, 0x142ce5c50, 0x142db3ec0, 0x142dbd490, 0x143a06cb0, 0x143a06ec0, 0x14407b520, 0x14408d410, 0x1461668a0, 0x146168b00, 0x146681060]
cards: [msg.contracts-lookup-contracts-by-participant, msg.objectives-notify-open-ui-screen, msg.objectives-set-objective-auto-pinning, msg.objectives-update-tracked-objectives, msg.receive-settings-from-client, msg.request-spend-attribute-points, msg.server-equip-item, msg.set-replicate-storage, msg.territory-detector-attempt-territory-unlock, msg.time-sync-to-client]
runs: []
source: research/atlas/meanings.md:3037-3116
---

## The shared 2 x u64be head, recovered (2026-11-01)

Every client->server `ComponentServerFacet` request that carries the 16-byte head
is built the same way, and the head is the sending facet's own address, not
request data. Client build `30fe6461...`.

**The writer.** `FUN_1414dbca0(msg, stream)` is three lines: `FUN_140877280(&local,
msg+0x08, stream)`, then - after copying `msg+0x10` into a stack local -
`FUN_140877280(&local, &tmp, stream)` again. `FUN_140877280` is `FUN_1461668a0`
(htonl64) followed by the stream's own raw-write slot `+0x40` with a length of 8.
So `field_a` is `msg+0x08` written straight and `field_b` is `msg+0x10` copied
through a local and written by the same call: one source per field, one codec.

**The reader.** `FUN_14150e670(msg, out, stream)` mirrors it: `FUN_14087af30(..,
msg+0x08, stream)` reads the first `u64` (ntohll `FUN_146168b00`) and sets the
success flag at `out+1`; on success a second `FUN_14087af30(.., &tmp, stream)`
reads the next one and stores it at `msg+0x10`. The message-object constructors
initialise `msg+0x08 = 0` and `msg+0x10 = 0xffffffff`, so the head is a plain
pair of message-object slots, not a computed structure.

**Where the two values come from - six wirings, one answer.** Two accessors on
the component fill them, and every builder found calls exactly these two, in
this order:

| accessor | reads | becomes |
| --- | --- | --- |
| `FUN_1416c1c40(comp)` | `[ [GDE+8] + 8 ] + [GDE+0x10]` | `msg+0x08` (`local_facet_id`) |
| `FUN_1416be9f0(comp, &tmp)` | `*[ FUN_14165c230(weak{GDE+0x60,+0x68,+0x70}) + 0x88 ]` | `msg+0x10` (field_b) |

`GDE` is `*(comp+8)`: the object whose null-assert calls `UnsafePtr` / `SafePtr`
and whose local-only send guard `func_0x000141721010` polices (`"Can't send
messages with a local only GDE"`, `"ClientGDE"`). `FUN_14165c230` is the
validated dereference of the weak handle, so `+0x88` is read off the session
object the GDE holds, not off anything the request carries.

Builders per wire: `0x9d3` `FUN_142a5c250` <- `FUN_142a644e0`; `0x1098`
`FUN_14407b520` <- `FUN_14408d410`; `0x9fc` `FUN_142dbd490` <- `FUN_142db3ec0`;
`0x183` `FUN_142ce5c50`; `0x5b2` `FUN_143a06ec0`; `0xa95` `FUN_143a06cb0`; plus
the two the atlas had already decoded, `0x5de` `FUN_142760cf0` and `0xf37`
`FUN_146681060`. The first three copy `*param_2`/`*param_3` from their caller and
that caller is where the two accessors run; the rest call them inline.

**Cross-check against the committed bodies.** Fourteen bodies, six wires, five
sessions (2026-10-19 20:52, 2026-10-19 21:06, 2026-10-20 17:02, 2026-10-20 17:19,
2026-10-20 18:38):

| wire | bodies | `local_facet_id` | `local_actor_id_word0` |
| --- | --- | --- | --- |
| `0x9d3` | 1 | `d1a94ccc870660b0` | `bf85314bbc4a951a` |
| `0x9fc` | 8 | `4c0c0ed6478a69da` | `bf85314bbc4a951a` |
| `0x183` | 1 | `e2640b7ce5408036` | `bf85314bbc4a951a` |
| `0x1098` | 1 | `93a3e477cb5fd51e` | `bf85314bbc4a951a` |
| `0x5b2` | 2 | `180f8d4e573697c6` | `bf85314bbc4a951a` |
| `0xa95` | 1 | `180f8d4e573697c6` | `bf85314bbc4a951a` |

field_b is `bf85314bbc4a951a` in 14 of 14, always second. That rules out a nonce,
a sequence number, a timestamp and any per-message payload, and it rules out a
*per-session* identity too: the value is identical across all five sessions,
which it could not be if the server assigned it. field_a is one value per facet -
identical for `0x5b2` and `0xa95` (same facet, same session), identical for
`0x9fc` across four sessions, different from `0x1098` in the same session - which
rules out a heap or arena address (ASLR would move it) and rules out anything
per-message.

**What each field is, and how far the evidence goes.** On the `0x9d3` record the
16-byte actor id in the record header is `1a 95 4a bc 4b 31 85 bf be 37 c3 d8 59
26 18 e0`, i.e. the little-endian bytes of `bf85314bbc4a951a` followed by those of
`e0182659d8c337be`. Those 16 bytes are the local player's actor id, handed to the
client by `ClientAddEntryMsg` (`0xa4`, already `known`, three independent
sources), and field_b is its first `u64` written big-endian. So field_b is named
`local_actor_id_word0` and marked `meaning: known`: it is the front 8 bytes of
the client's own actor id, an identity, never request data.

field_a was left `layout-only` here because the code only showed a base plus an
offset and the bytes only showed stability. The writer of both terms was then
found, and the value turned out to be the facet's own registered local id: see
**The shared head's first u64 is the sending facet's local id** below. It is now
named `local_facet_id` and marked `meaning: known` in every card that carries the
head.
