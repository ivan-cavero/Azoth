---
id: finding-2026-10-26-fragment-payload-not-fixed-layout
date: 2026-10-26
title: Spawn fragment payloads are not a fixed layout; deltas are used, and the delta format is measured
status: corrected
replaced_by:
evidence: [capture, decompile, static-data, inference]
builds: []
wires: []
functions: []
cards: []
runs: []
source: research/atlas/meanings.md:906-961
---

### The fragment payload is not a fixed layout

Named fragments are not the same as a readable schema, and the difference is
architectural rather than a missing afternoon of work. The same fragment type does
not carry the same bytes in the same places, measured three ways:

1. **The update omits a field the baseline carries.** Type `11`
   (`ALCReplicatedState`) has an 87-byte body in the spawn record, payload
   `38310..38397`, and the authoritative x/y pair is at payload `+20` as big-endian
   f32 (9343.6416, 2786.7327). The *same* key and type in the 9-fragment record
   (payload offset `5335`) does **not** contain that pair anywhere: searched as f32
   big-endian and little-endian, and each component alone -- zero hits in its 7,153
   bytes, while the spawn's 46,393 bytes match at `38332`. A field that is simply
   absent cannot be a fixed offset that happens to hold a stale value.
2. **The client's own reads move.** The same fragment type yields its nested
   prefix-varint reads at offsets `29, 32, 34, 37, 38, 41` in one instance and
   `33, 36, 38, 41, 43, 46` in another, with the same *values* (`31`, `1081`) at
   the shifted offsets. This is supporting evidence rather than independent proof:
   a variable-length field ahead of them would also shift them, so it rules out a
   flat fixed struct but does not on its own establish delta encoding.
3. **The mechanism exists in the build.** The client registers
   `statereplication-enable-hub-delta-compression` and `asc-enable-fragment-sharing`
   (see the 452 `javelin-server.*` cvars), so delta compression is a feature this
   build has, not an inference from the bytes.

Signal 1 carries the argument on its own -- a field that is absent cannot be a
stale fixed offset. Signals 2 and 3 say the mechanism is the plausible one; they
do not select it uniquely.

What that means: the spawn record is a **baseline** -- the first and only time the
client hears this entity's full state, which is why the position is there and
nowhere else -- and later records carry **deltas**.

**CORRECTION 2026-10-26: the delta format is no longer unmeasured.** This paragraph
used to say that "field mask, present-field list and the reference state are all
still unmeasured and none is guessable from three instances". That was true when it
was written and is now wrong: the format was recovered by decompiling the reader and
the writer, and it was never going to come from the bytes. See "The delta format,
measured" below. The rest of this section stands -- the payload is still not a fixed
layout, and there is still no offset to patch.

The consequence for the ladder is the useful part. Rung 17 fails although the
spawn bundle arrives at the right size, and a delta interpretation says why the
obvious line of attack cannot work: there is no fixed offset to patch, so "find
what the captured spawn does not supply" is the wrong question for a record whose
fields are conditional. The right question is whether the client rejects the
record or accepts it and then waits for something else, which is a handler
question and needs a hook, not more byte reading.

For the Rust port the same fact is a constraint worth having early: a server that
**echoes captured bytes** satisfies this format for free, because it never has to
encode a delta. A server that **authors** state -- spawning a second entity,
moving one, setting a component -- has to produce deltas against a reference
state the client is holding, and that encoder is the real work item. It is not
blocked by naming; it is blocked by the format, which is a different thing.

## Correction

The delta format is measured (see 'The delta format, measured'); the claim that field mask, present-field list and reference state are unmeasured is wrong.
