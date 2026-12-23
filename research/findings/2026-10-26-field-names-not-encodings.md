---
id: finding-2026-10-26-field-names-not-encodings
date: 2026-10-26
title: Field names are in .rdata but not encodings; 0x635 differential recovers a 41-byte entry stride
status: current
replaced_by:
evidence: [decompile, capture, live, inference, static-data]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: [0x142a36d50, 0x142a3bff0]
cards: []
runs: []
source: research/atlas/meanings.md:1295-1507
---

## Field names are in the binary, but names are not encodings

Measured 2026-10-26, chasing the question "we have the replay, can we get the layouts for all
185 types instead of 6?" The answer is partly yes, and the part that is no is the part that
matters.

**Yes: a replicated-state class's field names are in `.rdata`, and they are recoverable.**
`ALCReplicatedState`'s 62 fields appear as a contiguous block of NUL-terminated identifiers at
`0x148100c94..0x148101040` -- `idRel`, `timeOffsetRel`, `worldPosRel`, `rotation`, `idAbs`,
`timeOffsetAbs`, `worldPosAbs`, `quantization`, and 40 more. This is not a guess from naming
style: those strings are independently corroborated by the measurements that named the position
field and the flags, and the block is terminated by the next class's data.

The mechanism, verified end to end on that one class:

```
type vtable 0x148100b10  +0xb8  ->  allocator 0x142a3bff0
allocator                        lea's the class-name string 0x1480fffa0 ("ALCReplicatedState")
allocator                        calls 0x142a36d50 at site 0x142a3c0fb
0x142a36d50                      lea's each field-name string, one per member
```

Extracted from that constructor: 49 distinct identifiers, including every field name that was
measured independently. So the field table of a class is readable from its constructor, and the
constructor is reachable from the allocator, which is reachable from the vtable slot `+0xb8`.

**No: it does not generalise by running the same walk for every class.** The image holds **136**
distinct `*ReplicatedState` class-name strings. Applying that exact chain to all of them links
**one** -- `ALCReplicatedState`. Field-table construction is therefore not uniform across these
classes: most either build their members somewhere else, share a generic path, or do not carry a
named field block at all.

Two extraction attempts are recorded because both failed for instructive reasons, and the second
is a trap worth remembering:

1. A first pass searched for `<ClassName>Allocator` strings. Only `ALCReplicatedStateAllocator`
   exists, so this finds exactly one class and looks like success.
2. A second pass used a regex requiring four or more characters before `ReplicatedState`, which
   **silently excluded `ALCReplicatedState` itself** -- `ALC` is three characters. The scan then
   reported zero matches while the hand-verified chain worked, which reads like a broken method
   rather than a broken regex. `{4,60}` should have been `{0,60}`.

`research/derived/field-tables.json` carries the raw material: **1,154** functions that reference
at least 8 distinct identifier strings, with their identifier sets, **26,300** distinct strings
in total. That is a genuine asset -- a field name can now be grepped to the function that builds
its table -- but it is a candidate pool, not an answer.

**And the distinction that actually reframes the question.** A field NAME is not a field
ENCODING. Even for `ALCReplicatedState`, where all 62 names are known, the presence mask is
measured and the `worldPosAbs` delta formula is closed, the wire encoding of the other **61**
fields is unknown: each is read and written through its own per-field-type codec
(`+0x18` present?, `+0x28` write, `+0x30` read). So "6 of 185" is not primarily a naming gap. It
is a **per-field codec** gap, and its size is roughly 185 types times dozens of fields each.

That is why extracting every name would not move the number much. It would make each codec
*findable* -- a named field tells you which codec to hook -- but the codecs still have to be
measured one at a time, and a name alone composes no bytes.

**The differential measurer exists, and the replay cannot feed it.** Built 2026-10-26:
`python ef.py re field-differential --type 0x635 --corpus <log>`. It decodes both container
shapes (the `00 01` typed marker on channel 0, `alc.split_container` on channel 1), groups
bodies by type, and reports per-offset variability collapsed into constant/varying runs.
It deliberately does not pad short bodies, because a short body means the tail fields were
absent rather than zero and padding would invent a phantom field.

The finding that matters is about the corpus, not the tool. **Pointed at the captured
replay it is useless by construction**: the state records are byte-identical on every
repeat -- 24 copies of the spawn record, 5 of the player record -- so every offset reads as
constant and the tool correctly reports that there is nothing to differentiate. The
variation in a live session lives entirely in the **client's input stream**: type `0x635`
gave 220,252 distinct bodies out of 220,367 in one session.

Measured on that stream (`--min-samples 200`, whole `world.log`): 936 bodies of `0x635`,
926 distinct, every one exactly **65 bytes**, and only **9 of 65 offsets vary** -- at
`0x11`, `0x15`, `0x24..0x26`, `0x2a..0x2c`, `0x32`. That is a real variability map and it
is a starting point, not an answer: the tool finds where variability *starts and stops*,
and naming those runs needs a sample that changes one field while everything else holds.

**The differential method works, and the first thing it found was a defect in the reader.**
A live in-world movement session (W, A, D held; the player visibly moved) gave **3,830**
bodies of `0x635` across **57** distinct lengths. The first run of the tool saw **60** of
them and reported a corpus with no usable structure.

The cause was a one-line assumption. `CarrierEnvelope` has only `type_byte`, `proto` and
`sequence` -- there is **no** `compressed` attribute -- so `getattr(envelope, "compressed",
False)` was always False and LZ4-compressed datagrams went into `parse_datagram` untouched.
Compression is decided by the Carrier type byte `0x81`, and nothing else. Measured on this
session: **3,756** of the `0x81` datagrams needed decompression and did not get it.

What makes that failure worth recording is its shape. It did not crash and it did not
return nothing: it produced 3,802 records on channel 3 and 60 on channel 1 out of 3,810
datagrams, which reads like a corpus where the input stream is simply rare. **Garbage
compressed bytes parse into plausible-looking records**, so the tool was confidently wrong
rather than visibly broken. Three tests now pin the type-byte rule and the missing
attribute.

**The first real field map, on the 281-byte body** (2,106 samples, all distinct):
**257 offsets constant, 24 varying**, and the varying ones are not scattered:

| Region | Bytes | Note |
| --- | --- | --- |
| `0x11` | 1 | varies |
| `0x15` | 1 | varies |
| `0x19..0x1f` | 7 | varies |
| `0x25`, `0x27` | 1 each | vary, separated by one constant byte |
| `0x2b..0x2d` | 3 | varies |
| `0x32..0x33` | 2 | varies |
| `0x78..0x79`, `0xa1..0xa2`, `0xca..0xcb`, `0xf3..0xf4` | 2 each | **the structural finding** |
| everything else | 257 | constant |

Those last four pairs sit at **exactly 41 bytes apart** (`0x78`, `0xa1`, `0xca`, `0xf3` ->
41, 41, 41), and each is at offset **+27 within its own entry** (`0x78-0x34 = 68`, `68 mod
41 = 27`; same for the other three). From `0x34` five 41-byte entries fit before the tail.
So the body carries a **repeating array of 41-byte entries with a 2-byte varying field at
`+27`** -- a real structure recovered without decompiling anything.

The position is where `alc.py` says it is, and now with a sample size to prove it: the
marker `3d 4c cc cd` occurs at `0x59` in **3,676 of 3,830** bodies, with x/y at
`0x65..0x6c` as big-endian floats (one sample read `9342.0195, 2790.3813`). Across the
281-byte group that region is **constant**, which is correct rather than surprising: those
2,106 samples were taken while the player stood still.

**The segmented capture, and what one thing at a time buys.** A driver
(`scripts/session/capture-segments.py`) holds one action per labelled window and timestamps
it; `field-differential --segments` joins the log's own `ts` to those windows. Two clean
pairs came out of an 8-segment walk plan (idle / forward / idle / strafe left / strafe
right / idle / jump / idle), each compared at a length both segments share:

| Pair | Body | Offsets steady in both but different | Offsets constant idle, variable moving |
| --- | --- | --- | --- |
| `idle-mid` vs `strafe-right` | 323 B (65 vs 49 bodies) | **0** | **43** |
| `idle-end` vs `jump` | 283 B (120 vs 53 bodies) | **0** | **0** |

The zero in the first column is the useful part: no offset holds a *different but steady*
value across those two segments, which is what a flag that flips with an action would look
like. The 43 in the second column is the movement-correlated set -- offsets that are pinned
while the player stands and move only while strafing: `0x32, 0x3b, 0x41, 0x51, 0x55, 0x69,
0x6a, 0x6c, 0x6d, 0x70, 0x7a, 0x81, 0x91, 0x95, 0x9d...0xd0`. That set includes `0x6a`,
`0x6c` and `0x6d`, adjacent to the position pair at `0x65..0x6c` -- consistent with the
body carrying a heading or a velocity next to the position.

**A measurement artifact that has to be understood before reading any of this.** The body
length is not fixed per TYPE: each segment has a *dominant* length and they differ -- 321 in
`idle-before`, 371 walking forward, 281 after walking, 381 strafing left, 323 in both
`idle-mid` and `strafe-right`, 283 in both `jump` and `idle-end`. So the length is a
function of how many entries are active, not of the action alone, and two segments can only
be compared at a length they share. That is why the tool refuses to mix lengths and why the
table above has only two rows: four of the eight segments had no partner at their dominant
length.

The `283 B` pair showing nothing at all is recorded as a **negative, not a success**:
`jump` and `idle-end` share a length but show no difference, so either the 283-byte form
carries no movement state, or the jump did not register as a distinct action. Both are
plausible and this corpus cannot separate them.

Two honest limits. This is a map of *where bytes change*, not a schema: the 257 constant
offsets could be tags, reserved bytes or values that happened not to change in this session,
and naming them needs a session that varies one thing at a time. And the 41-byte stride is
strong evidence, not proof, until a second body size shows the same stride independently.

**The first real capture attempt produced a defect and no table.** A live in-world session
was driven end to end (movement held on W, A and D; the player visibly moved -- the HUD
showed `2991 uid` and an overweight notice), and 6.3 MB of new log came out of it. Three
things were learned and none of them is a field table.

1. **The container marker moves by two bytes, and that silently hid the whole stream.**
   `alc.split_container` requires the `00 01` marker at offset 24. On a channel-1 record
   that opens with an `ff ff` prefix the marker is at **26**, so the repo's own decoder
   rejected 7 of 60 records and the tool recorded them as "not this type". The catch is
   what makes it dangerous: the error is caught, counted, and reported as a corpus that
   contains almost no input stream. `field-differential.py` now tries both offsets, and
   three tests pin it.

2. **The log does not record every message.** 3,810 lines in that window carry
   `"channel": 1`, but re-parsing their datagrams yields only **60** channel-1 messages.
   The log's own `records` list is authoritative -- the server wrote it from the datagram
   it parsed -- and slicing a datagram with it reproduces the payload byte-exactly
   (checked: `equal=True` against `parse_datagram` on a 114-byte datagram), but the
   re-parse disagrees on 3,750 lines. **So the corpus must be sliced from the log's
   metadata, not re-decoded**, and until that is settled no count from this window can be
   trusted.

3. **The grown body exists but is rare in this window.** Bodies of 65 bytes dominate
   (53 of 57 recovered); the grown forms appear once each at 91, 110, 119, 137, 152, 242
   and 372 bytes. One sample per length is not a differential -- it is a single datum.
   The reason is mundane: the client was in the world for about three minutes and moving
   for seconds of that, and the body only carries a position past a size threshold the
   roadmap records as ~280 bytes.

**What this changes.** The measurer is not the bottleneck; **the capture is**. Getting a
usable field table needs a session that produces *many* bodies of *one* grown size, which
means either a long movement session or an instrument that records the bodies directly
rather than relying on the world's log. That instrument is the next thing to build, and it
is a small probe, not a research question.

One correct negative fell out for free: across all 57 recovered bodies, the position
marker `3d 4c cc cd` appears **zero** times. Whatever the grown `0x635` bodies carry, it is
not the position in the form `alc.py` looks for -- which is consistent with the atlas's own
note that the marker locator was validated on the *small* form.

Two limits worth stating before anyone builds on this. The 65-byte bodies are the **small**
form; the roadmap records the in-world body growing to 93 and past 154 bytes, so the rich
form was not in this corpus and its extraction path is still unexercised. And constant
runs are ambiguous by nature -- a constant field and a constant value inside a varying
field look identical, which is why the tool reports runs rather than claiming fields.

**What this implies for the plan, stated plainly.** Naming the types was the cheap half. What a
composing server needs is per-field encode/decode, and the only routes to that are (a) decompile
each field codec, or (b) measure it empirically -- and (b) is now possible in a way it was not
before, because the presence mask tells you which fields a given body carries, so two bodies of
the same type that differ in one field differ in exactly one field's bytes. That differential
method is the next thing worth building; it is a tool, not a session.
