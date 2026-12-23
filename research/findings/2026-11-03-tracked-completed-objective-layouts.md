---
id: finding-2026-11-03-tracked-completed-objective-layouts
date: 2026-11-03
title: Tracked and completed objective layouts are read from code; live application is partial
status: current
replaced_by:
evidence: [decompile, live, capture, static-data]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: [0x140877280, 0x140877c30, 0x14087af30, 0x14087b760, 0x14087b910, 0x142f882a0, 0x1439f2c00, 0x143a045e0, 0x143a06ec0, 0x143a078d0, 0x143a07c30, 0x143a248c0, 0x143a2bd70, 0x143a42c50, 0x143a4a5b0, 0x143a4ba00, 0x143a69460, 0x143a69f40, 0x143a69fb0, 0x143a6b080, 0x143a72860, 0x146168410, 0x146168b00, 0x1461adf60]
cards: [codec.objectives-completed-objectives, codec.objectives-replicated-state, codec.objectives-tracked-objective, codec.objectives-tracked-objectives]
runs: []
source: research/atlas/meanings.md:4284-4451
---

## The tracked and completed objective layouts, read from code (2026-11-03)

**Prefix width check (2026-12-19, partial layout, meaning unknown).** Installed
SHA-256 `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`.
Static disassembly: the nonzero element reader calls `0x14087b910` at
`0x143a695b3`; its writer loads +0x18 at `0x142f88383` and calls
`0x140877c30`. Both support a ninth byte: prefix 0xff then a little-endian
u64 (reader `0x14087bbed`, writer `0x140877eb1`, threshold 2^56).
The optional delta helpers call the same pair at `0x1461adffb` and
`0x14616844e`. Use `prefix_varint64` for these two raw integers; the
mask-selected +0x28 value remains u64 BE. This excludes neither slot:
the six IDs in the 65-byte 0x5b2 request all exceed 56 bits and fit both.
The measured transmog map uses small entry keys but does not establish
objective semantics. No live tracked entry was observed.

**Tracked list consumer (2026-12-19, static candidate, same SHA above).**
The tracked member's vtable `0x148259910` slot +0x88 points to
`0x143a2bd70`. The completed member uses a different function at that slot.
At `0x143a2bf39` the tracked function loads entry +0x18 (`id`) and compares
it to (end - base) / 16 for the list at member +0x218. Type 2 uses base +
16 * id and calls `0x143a72860` to shift subsequent elements left. For type 1
at the end, `0x143a2bfa3` copies entry +0x28 (`value`) into slot +8 and
advances the end by 16. The nonzero reader creates types 1 and 2 at
`0x143a69647` and `0x143a69695`. Independently the zero-count reader
`0x143a69f40` targets that same list; `0x143a07d17` reads a BE u64 and
`0x143a07d28` stores it at slot +8, stride 16, maximum eight slots.

Thus for tracked entries `id` addresses a list position. The stored payload
is `value`.

**Journal bridge (2026-12-19, static candidate; installed SHA-256
`30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`).**
The tracked payload is compared and serialized as the objective ID. This is
evidence for identity on the paths below, not for successful live replication.

1. In the replicated-state constructor, `0x143a1f0f1` addresses byte +0xa68
   (the earlier +0x14d is a qword index), and `0x143a1f536` passes that member
   with the reflected name trackedObjectives. Its slot vector starts at
   +0xa68 + 0x218 = +0xc80. When the member predicate is true,
   `0x143a455ea..0x143a4560a` copies that vector to the pending list at
   +0x5c0 and conditionally calls `0x143a6b080`. Copy helper `0x143a248c0`
   preserves slot +8 via `0x14165aec0` or the append at `0x143a24983`.
2. `0x143a6b1e2` passes pending slot +8 unchanged to interface +0x98,
   vtable slot +0x198. The registration of IsObjectiveTracked at
   `0x145a5af68..0x145a5af99` binds thunk `0x1405716ac` to that slot.
   The constructor at `0x143a1d8e0` installs `0x148257468` at +0x98.
   Its +0x198 implementation `0x143a4a5b0` walks +0x98 + 0x368 = +0x400
   in 16-byte steps. `0x14165baa0` compares the two +8 u64s directly.
   GetTrackedObjectives (+0x1c8, `0x143a42c50`) returns the same list.
3. For additions, `0x143a6b21f` copies +8 into the pending add list and
   `0x143a6b2a1` calls the tracking setter. Its append path at
   `0x143a64cce` copies +8 unchanged into the current list, subject to the
   local guards and eight-entry cap. When the list changes, `0x143a6b2dd`
   passes the current list to the 0x5b2 builder `0x143a06ec0`. The builder
   copies each +8 into the message at `0x143a07033`; `0x1439f2c00` calls
   `0x143a045e0`, which writes each +8 as u64 BE at `0x143a0464f`.

A client may therefore send a tracking update during reconciliation. A
request alone cannot prove a user click or a rendered change. Delta rules,
the readiness guard at +0x5b8, absent values, and live application remain
open. No completed-objective mapping is implied.

**Journal session input (2026-12-19, measured container; same installed SHA above).**
A client channel-0 reliable single record (flags 0x21, 0x19 or 0x01) carries
`[u32 BE crc32][u32 BE len][frame]`. The frame is a 16-byte actor GUID in wire
order, the typed marker `00 01`, the prefix type and the body. `len` bounds
the frame exactly, and `crc32` is the zlib/IEEE CRC32 over the frame (the
16-byte target plus typed envelope), the same container as channel 1 above;
a mismatch or trailing/short frame is rejected. Measured live in
`.azoth/logs/runs/run-20261219-journal-D/netd.log`: 13 channel-0 reliable
single records of 45 bytes (flags 0x21 on 10, 0x19 on 2, 0x01 on 1) between
15:52:18.930 and 15:52:27.531. Their payload head is
`00 00 00 25` (37-byte frame) after the CRC, then GUID bytes
`1a 95 4a bc 4b 31 85 bf`. The 37-byte 0x5b2 frame from the measured actor
GUID `1a 95 4a bc 4b 31 85 bf be 37 c3 d8 59 26 18 e0`, `00 01 b2 16`,
`local_facet_id` `0x180f8d4e573697c6`, `local_actor_id_word0`
`0xbf85314bbc4a951a` (GUID first eight bytes read LE, see 0xa4 above) and
`tracked_objective_ids` count 0 (empty list, 17-byte body) has CRC32
`0xf9b3ea55`; that payload head `f9 b3 ea 55 00 00 00 25 1a 95 4a bc 4b 31
85 bf` appears at 15:52:18.939, and its CRC match fixes the 17-byte body. The
earlier `b9 e2 de 1c` head of the same 45 B shape was not reconstructed from
these fields (its body bytes were not logged). For 0x5b2 use only bounded
frames with the configured GUID and matching inner word. The body is the
facet, actor word, count and up to eight BE IDs described above. No reply is
defined.
The constructor `0x143a1f07f` initializes the reconciliation flag to zero
beside the pending list. The +0x5b8 at `0x143a633b4` instead addresses a
vector (two pointers subtracted); it does not establish a flag setter.
The enabling write remains unknown. Run F parsed real `0x5b2` frames with
this container at 16:31:33 and 16:35:13 (`run-20261219-journal-F/`), including
the 6-ID seed and the 5-ID journal click.

**Tracking correction (2026-12-19): unknown delta policy.** Two worlds may drop the
same number of requested IDs and keep different IDs. A drop count identifies
neither a tracked entry nor an active objective. Never truncate `activeObjectives`
to express that correction. See [the decision and application checks](../docs/state-application.md).


Because no saved capture sets either mask bit, members 1 `trackedObjectives` (member vtable
`0x148259910`, byte offset `0xa68`) and 2 `completedObjectives` (`0x1482599b0`,
byte offset `+0xd08`) were read from their codecs. They share BOTH the reader at vtable `+0x30`
`0x143a69460` AND the writer at `+0x28` `0x142f882a0`, so their non-zero element layout is
identical; the parent's "one decompilation answers both" holds for that branch.

**Non-zero branch (`0x143a69460`).** Prefix-varint count via `FUN_14087b760`; then per
chunk of eight elements one raw mask byte via `0x14087a330`; then per element a
prefix-varint id via `FUN_14087b910` (stored `+0x18`), a strict zero-or-one presence byte
with its optional prefix varint via `FUN_1461adf60` (stored `+0x38`; the `-1` sentinel
maps back to the previous id), and, only when the chunk mask bit is set, a `u64` BE via
`FUN_14087af30` (eight raw bytes through `FUN_146168b00`, stored `+0x28`). A clear bit
creates the entry with no value (type 2). The writer mirrors the order: id
`FUN_140877c30`, delta `FUN_146168410`, value `FUN_140877280`, with the chunk mask byte
reserved and back-patched.

**Zero-count branch, and the one difference.** A zero count goes to the member's own
`+0x78` slot. For `trackedObjectives` that is `0x143a69f40`: an optional delta, then
`FUN_143a07c30` reads a prefix-varint count (refused above 8) and that many `u64` BE. For
`completedObjectives` it is `0x143a69fb0`: the same optional delta, then `FUN_143a078d0`
reads the count (refused at or above `0x2000001`) and that many `u64` BE. So the element
layout is identical and only the zero-branch bound differs.

**Cards and evidence.** `codec.objectives-tracked-objective` (id, optional delta, masked
`u64`), `codec.objectives-tracked-objectives` and `codec.objectives-completed-objectives`
(masked changes; tracked also supports full replacement) are `candidate` with every field
`evidence: partial`; `codec.objectives-replicated-state` wires them at group 1 members 1
and 2. Nothing is `measured`: writer and reader agree, but no bytes were observed. A
bare zero never encodes an empty list.

**Tracked full replacement (2026-12-19, partial, installed SHA-256
`30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`).**
Group 1 member 1 of 3857 carries a complete selection when the change count
is zero. Reader `0x143a69460` sets +0x213 (queried by +0x60 at
`0x14171acf0`) and calls +0x78. `0x143a69f40` reads an optional member
counter (+8), then `0x143a07c30` grows or shrinks the list to the exact
prefix count (0..8) and replaces each slot with one BE objective ID.
The writer +0x70 `0x143a4ba00` writes the optional counter from +0x18,
the count and those IDs. `0x146168410` emits absence for the initial
all-ones sentinel; `0x1461adf60` leaves the destination unchanged on flag
zero, reads a prefix_varint64 on one and rejects other flags. The trial
leaves this counter unchanged. Its progression is unknown. A present
replacement with zero IDs clears the vector; omitting the member leaves
the vector alone. This is a static path for sending the simulation's
whole selection after 0x5b2, independent of incremental delta policy.
The subsequent readiness check and rendered result remain unverified on stock;
in the private trial below the UI followed the replacement.

**Live application observation (run F, 2026-12-19, installed build
`30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`; private
DTLS-patched copy `97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c`
with launcher world patches, not stock).** In
`.azoth/logs/runs/run-20261219-journal-F/`, `everfall-netd` seeded 6 IDs from
the `0x5b2` catalog (`wire-bodies.json` `wire_id` 1458). The client sent `0x5b2`
retaining 6 IDs, then a click on `Quitar` for `REGAR LA SEMILLA` sent 5 IDs
(`Accepted`, missing `c44e4b804e09a0fd`). The periodic bundle last chunk changed
635 -> 627 B (852 -> 566 bursts); the journal card changed `Fijado`+`Quitar`
-> `Fijar` and the HUD tracker 6 -> 5 missions without Regar la semilla. Chain:
server retained 5 IDs ↔ HUD 5 ↔ card `Fijar`; only global count/order and, by
elimination, `c44e4b804e09a0fd = Regar la semilla` are mapped. `Slice:` log
remains 0 despite the rendered UI. Layout/readiness stay partial.

**What this does and does not unblock.** The server can now construct and encode a
non-empty tracked/completed objective map (id, optional delta, `u64` value) and set the
right presence bits, and the generated codec round-trips it structurally. It cannot
yet be trusted as the client's encoding: promotion to `measured` needs a body from a
session where the player had tracked objectives, which the filed negative above says is
unreachable in this rig because the world replays a fixed capture. The layouts are read,
not observed.
