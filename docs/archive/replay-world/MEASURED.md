# What the Python replay world measured

`services/world` was the Python server that replayed a capture to the client. Its comments
hold measurements made between September and December 2026. This file keeps every comment or
description in its source that carries a date or says that something was measured, verified,
corrected or refuted. The text is copied without changes, except for the indentation.

- This is a record, not current guidance. Some notes were corrected later, here or in
  `research/findings/`. When they disagree, the finding wins.
- Addresses without a build may belong to 1.400.
- Paths, commands and environment variables are historical.
- The source is in git: `git show 19541086:services/world/src/azoth_world/<file>`. The line
  numbers are from that commit.

## entities.py

### entities.py:15

````text
So the server starts from a **captured** entity record and changes only its position. That is the
same method that produced the first authoritative effect for the player (2026-10-14, 0.0000 u), and
it keeps every undecoded byte exactly as the client expects.
````

### entities.py:19

````text
MEASURED TEMPLATE, record 70 (replay seq 0xb0)
=============================================
* `record_id 70`, **2 fragments**, payload **162 bytes**
* the world position appears **twice**, at payload offsets **6** and **74**, as the same
big-endian float32 pair - measured byte-identical, so it is one value stored twice
* seq `0xb0` is at or above `STATE_STREAM_MIN_SEQ` (0x94), so the stream **already re-sends this
record** every cycle: the client is already receiving it, and changing the bytes it carries is a
one-variable change rather than a new message
````

### entities.py:66

````text
The position is taken at payload offset 6, which is where every entity record measured on
2026-10-19 carries it (records 82, 80, 78, 77, 76, 24, 85, 70 - all of them), and the number of
occurrences of that exact pair is recorded so the rewrite can refuse a body whose layout differs.
````

### entities.py:84

````text
# THE POSITION IS NOT AT A FIXED OFFSET. Measured 2026-10-19: entity records carry it at
# payload offset 6 (records 82/80/78/77/76/24/85/70) and at 238 (record 29). So it is found by
# VALUE - the first plausible world coordinate in the payload - and the number of times that
# exact pair occurs is recorded, which is what lets the rewrite refuse a body whose layout
# differs.
````

### entities.py:116

````text
# MEASURED 2026-10-19 from the committed replay, decoded with the repo's own `decode_bundle`.
# Record 70 carries the pair TWICE (offsets 6 and 74); the larger entity records carry it once.
# `template_from_replay` derives either shape, and this constant keeps the measured one named.
````

### entities.py:135

````text
The replacement is the same width as what it replaces, so the payload length does not change, and
the body is re-encoded through the verified parser rather than patched in place - a raw byte write
is what produced a measured `ValidationError` when a counter widened.
"""
try:
parsed = javelin_bundle.decode_bundle(body)
except javelin_bundle.BundleError:
return body, 0
payload = parsed.payload
if len(payload) != template.payload_length:
return body, 0
if payload[0] != template.record_id:
return body, 0
````

### entities.py:152

````text
# The capture's value is not where it was measured: the layout changed, so do not write.
````

### entities.py:164

````text
WHY BY VALUE AND NOT BY RECORD. Measured 2026-10-19: one entity's position is carried by TWO
different records - record 68 (replay seq 0x7a) CREATES the entity and carries the pair at
payload offsets 159 and 227, and record 70 (seq 0xb0) UPDATES it and carries the same pair at
offsets 6 and 74. The creation record sits BELOW the state stream's floor, so the replay sends it
once and the stream never does; patching only the update record therefore moves an entity that
was already created at the capture's position.
````

### entities.py:171

````text
Anchoring on the captured VALUE covers both records with one rule, and it is the same method that
produced the first authoritative effect for the player (2026-10-14, 0.0000 u). It also cannot
corrupt a body that does not carry this entity's position.
````

### entities.py:203

````text
# DUPLICATING A CAPTURED ENTITY UNDER A NEW SLOT.
#
# MEASURED 2026-10-19, and it is the key to creating an entity rather than moving one. The client's
# record dispatcher (`FUN_141717fc0`) looks up `state + 0x608 + record_id*0x10` and:
#
#   * slot EMPTY   -> CREATION: it builds the entity and applies the whole record in one call;
#   * slot PRESENT -> UPDATE: it applies only when `byte[msg+8]` is zero, otherwise skips silently.
#
# So a record id that the capture never used is a CREATION slot. Sending a captured entity record
# under such an id makes the client build a second entity from the same fragments - the same body the
# client already parses, with a different handler index.
#
# WHY THE WHOLE BODY IS REUSED RATHER THAN REBUILT: a fragment carries no length field, its payload
# length is implied by its type, and only `key=16 type=11` has been decoded. Composing a character
# from fragments would mean inventing the other 18 codecs. Copying the body keeps every undecoded byte
# exactly as the client produced it, and changing only the record id and the position is a
# one-variable change.
````

### entities.py:221

````text
# THE RECORD IDS THE CLIENT'S OWN SLOT TABLE HAS OCCUPIED, measured live 2026-10-19.
#
# WHY THIS REPLACES THE CAPTURE-DERIVED SET. The first version of this module derived the occupied
# ids from the capture and treated anything outside it as a creation slot. That set is a LOWER
# BOUND and it is wrong: a bundle payload is a SEQUENCE of records (`[u8 id][u8 frags]
# [fragments...]`, repeated), and the derivation only read the FIRST record of each payload because
# the fragment payloads carry no length field, so the walk cannot advance. The consequence was
# MEASURED, not theorised: slot 3 was chosen, and the client's own dispatcher reported
# `slotEmpty: false` for it on every send - i.e. the message was an UPDATE to an entity that already
# existed, discarded by the first-write-wins component maps, so no second body appeared.
#
# The authoritative answer comes from the client: `state + 0x608 + record_id*0x10` for every id.
# Measured with `reverse/probes/client/frida-record-slots.py` on a live world: **ids 1..94 are all
# occupied and 95..255 are all NULL** - a contiguous range, which is what a handler table allocated
# once at world load looks like.
````

### entities.py:249

````text
Uses the MEASURED table, not the capture-derived lower bound: the capture's first-record scan
misses every record that is not first in its payload, and choosing from it produced a slot that
was already occupied.
"""
return [i for i in range(1, 256) if i not in MEASURED_USED_SLOTS]
````

### entities.py:305

````text
# ---------------------------------------------------------------------------------------------
# CREATING AN ACTOR: THE ENTITY DECLARES ITS OWN ACTOR ID
# ---------------------------------------------------------------------------------------------
#
# MEASURED 2026-10-19, and it is what makes "a NEW actor" possible without inventing a single
# undecoded byte. An entity record does NOT just carry component state: it carries its own
# instance of the entity's slice, and that instance carries the record's actor id.
#
# In record 29 (replay seq 0xa1, a character, 19 fragments, 994-byte payload) the slice instance
# sits at payload offset 642 and reads
#
#     00 0a 01 03 | A660EEEB-EBC7-5CB7-BE6B-AB11EB831731 | 00 00 00 02 | <16-byte actor id>
#     key=0 type=10         slices/remoteplayer.dynamicslice      tag        3c757da5b254…
#
# and the SAME shape appears in the 48-fragment spawn record at payload offset 29707 (fragment #22),
# where the trailing 16 bytes are the LOCAL PLAYER's actor id `1a954abc4b3185bfbe37c3d8592618e0`.
# That is why `ClientAddEntryMsg` is sent twice for the player before the spawn: the actor has to be
# registered before a record can bind component state to it.
#
# So creating an entity is two steps, and both are byte-exact copies of what the client already
# parses:
#
#     1. `client_add_entry(actor_id)` - the 20-byte `[00 01][a4][16-byte actor id]` registration;
#     2. `duplicate_entity(..., actor_id=...)` - the captured record under a free record id, with its
#        slice instance pointing at the NEW actor id.
#
# Changing the actor id in place is safe in a way that composing a character is not: the id is a
# fixed-width 16-byte field whose value the server legitimately owns, and everything else in the
# record - the 19 fragments, their keys, their type indices and every undecoded payload byte - stays
# exactly as the client produced it.
````

### entities.py:336

````text
# The four bytes between the slice GUID and the actor id. Measured on both records that carry the
# shape; asserted rather than skipped so a layout change cannot silently rewrite the wrong field.
````

### entities.py:345

````text
MEASURED: wire type 0xa4, 20 bytes, sent twice for the local player before the spawn (replay
seq 0x08 and 0x0f, byte-identical). Registering an actor is the step that has to happen BEFORE a
record can carry that actor's component state, so a new entity needs this message and not only a
record.
"""
if len(actor_id) != ACTOR_ID_SIZE:
raise ValueError(f"an actor id is {ACTOR_ID_SIZE} bytes, got {len(actor_id)}")
return javelin_bundle.encode_type_marker(CLIENT_ADD_ENTRY_TYPE) + actor_id
````

### entities.py:357

````text
Anchored on the slice GUID and then on the measured tag, so a body whose layout differs returns
an empty list rather than a wrong offset.
"""
found: list[tuple[int, bytes]] = []
index = payload.find(ENTITY_SLICE_GUID)
while index >= 0:
actor_at = index + len(ENTITY_SLICE_GUID) + len(SLICE_INSTANCE_TAG)
if payload[index + len(ENTITY_SLICE_GUID) : actor_at] != SLICE_INSTANCE_TAG:
index = payload.find(ENTITY_SLICE_GUID, index + 1)
continue
if actor_at + ACTOR_ID_SIZE > len(payload):
break
found.append((actor_at, payload[actor_at : actor_at + ACTOR_ID_SIZE]))
index = payload.find(ENTITY_SLICE_GUID, actor_at + ACTOR_ID_SIZE)
return found
````

## inventory.py

### inventory.py:9

````text
THE RESPONSE, MEASURED 2026-10-19
=================================
`InventoriesComponentClientFacet_OnQueryInventories` (wire `0x16a0`) has TWO captured bodies:
**153 B** (the empty form, no entries) and **99 819 B** (the populated one). The body is
````

### inventory.py:36

````text
RE-MEASURED ON THE 1.460 CORPUS, 2026-10-22
===========================================
`scripts/measure-inventory-grammar.py` re-reads the committed block and confirms the numbers
above: the empty form is **153 B**, the populated form is **99,819 B**, it holds **427 entries**
(428 marker occurrences, 427 gaps), `marker - 68` lands exactly on the NUL-padded container name,
and the marker-to-marker gaps span **231..233 B** (427 distinct gaps: 233 x338, 232 x79, 231 x10).
````

### inventory.py:43

````text
The one correction is the field after the marker: it is a **zero u32 followed by a `u8` length**,
not a u32 length. Measured on the first entry, `marker + 4` is `00 00 00 00` and `marker + 8` is
`0e` (14), which is exactly `len("SkinCollection")`. The docstring previously described the
length as a u32, which would read 0 and make the type name empty.
````

### inventory.py:48

````text
THE SIZE VARIES, AND THAT IS THE TRAP
=====================================
An entry is **223 + id_length** bytes: measured **233** for a 10-digit id (338 entries), **232** for
9 digits (79), **231** for 8 digits (10). A parser that assumes a fixed stride reads 19 of 427 entries
correctly and then walks into padding - which is what the first attempt did. So the walk anchors on
the MARKER, never on an index.
````

### inventory.py:55

````text
THE DESIGN: CARRY THE CAPTURED ENTRY, PATCH THE ID
==================================================
Rather than reconstruct an entry field by field - which would require inventing the semantics of
`0x02`, of the flags, and of whether the numeric id is a key or a counter - an entry is kept as its
**captured bytes** and the server patches only what it understands. That is the same method that
produced the first authoritative effect for the player (2026-10-14, 0.0000 u) and it has a decisive
property: **re-encoding an unmodified entry is byte-identical to the capture**, which the tests assert
over all 427 entries.
````

### inventory.py:74

````text
# MEASURED 2026-10-19 from the committed replay (seq 0x29, 99819 bytes).
````

### inventory.py:102

````text
MEASURED 2026-10-19: the marker ends at +72, then **four zero bytes**, then a varint length at
+76 and the name at +77. The four zeros are why a u32 read at +72 returns 0 - that was the
first, wrong reading.
"""
from .javelin.varint import decode as varint_decode, VarintError
````

### inventory.py:111

````text
# Skip the zero padding between the marker and the length varint, rather than assuming a
# fixed gap: measured as four zero bytes, but the padding is not a documented field.
````

## javelin/alc.py

### javelin/alc.py:10

````text
Everything below was derived from captured traffic, not from a decompiler guess. The
evidence is the world server's own traffic log (`.azoth/logs/world.log`,
`services/world/rep_traffic.jsonl`) from the 2026-10-14 sessions, and the numbers quoted
are reproducible with `scripts/alc-position.py`.
````

### javelin/alc.py:27

````text
WHERE THE POSITION IS, AND WHY A FIXED OFFSET DOES NOT WORK
===========================================================
The position is two consecutive big-endian float32. It is NOT at a fixed offset: the body
is a variable-length sequence, so the block shifts as the payload grows. Measured across
213,202 captured channel-1 payloads, the block sits at body offset 103 in the dominant
311-byte form, but at 104, 105, 113 and 124 in others.
````

### javelin/alc.py:38

````text
Measured over the same 213,202 payloads:
````

### javelin/alc.py:57

````text
WHAT THIS MODULE DOES NOT DO
============================
It does not decide whether the claim is *correct*. The value here is not the same quantity
the client's own `nw_getPlayerPosition` accessor reports: measured against that accessor
while the player stood still, it differed by **2.04 u to 4.03 u**, and the offset varies
per session and even within one. That offset is a property of the instrument, not of the
player, and `azoth_world.movement` keeps it out of the desync path. See
`reference_offset_is_an_instrument_property_20261018`.
"""
````

### javelin/alc.py:83

````text
# Container layout, measured on every channel-1 record in the captured sessions.
````

### javelin/alc.py:134

````text
Raises ``AlcError`` when the container does not have the measured shape, so a caller
cannot mistake a different record for an input stream.
"""
if len(payload) < CONTAINER_TYPE + 1:
raise AlcError(f"payload too short for a container: {len(payload)} bytes")
if payload[CONTAINER_MARKER:CONTAINER_MARKER + 2] != b"\x00\x01":
raise AlcError(
"no `00 01` marker at the measured offset; this is not a typed record"
)
try:
````

### javelin/alc.py:193

````text
This is the load-finished signal: measured at t+8s..t+14s after the first channel-1
record, against a 60 s timer that cannot see the difference. It says the player entity
exists and is simulating. It does not say the player has finished loading the world.
"""
return read_claim(payload) is not None
````

### javelin/alc.py:200

````text
# THE MOVEMENT BLOCK, decoded 2026-10-18 from 34 distinct positions in one session (34/34 exact).
#
# The input body carries the client's own movement state as a run of big-endian float32, and the
# marker `3d 4c cc cd` (the float 0.05) sits immediately before it. Measured layout, offsets from
# the START OF THE BODY (body = payload - 28):
#
#     payload 119 = body 91:  marker 3d4ccccd (0.05)
#     123  float32  a      -2.93 .. +0.33   (varies with movement, meaning not yet established)
#     127  float32  b      -0.01 .. +0.18   (idem)
#     131  float32  x       world x, byte-exact against the position the claim reports
#     135  float32  y       world y, byte-exact
#     139  float32  (zero while walking; not z - the wire carries a 2D position)
#     143  float32  (zero)
#
# Verified on every distinct position in the session: `x` and `y` here equal the pair the position
# claim reports, to within 0.01 u, 34 of 34. So the client's input stream carries its own movement
# state twice - once as the position pair and once inside this block - and this is the block a
# server needs to predict with.
#
# WHAT `a` AND `b` ARE, decoded 2026-10-18 from 1008 measured displacements across six sessions:
#
#   `a` is the CAMERA YAW, in radians, wrapped to [-pi, pi]. Established by the distribution of
#   (movement heading - a) over 1008 displacements: 47.8% at a+90 deg, 24.4% at a+180, 11.8% at
#   a-90, 5.4% at a+0. That is the signature of WASD relative to a camera: strafe, back, strafe,
#   forward. A candidate "heading of travel" reading fits only 5% and is refuted.
#
#   `b` is the CAMERA PITCH, in radians. Same reasoning as `a`, applied to the second angle: it has
#   637 distinct values but changes only **770 times in 197810 samples** (mean run 256), exactly like
#   `a` (729 changes, run 271) - so it is held camera state, not per-sample movement data. Its range
#   is [-30.3 deg, +26.1 deg], which is a pitch, and **691 of the 808 angle changes are SIMULTANEOUS
#   in `a` and `b`** (turning the mouse diagonally), with 38 `a`-only and 79 `b`-only changes
#   (looking up/down moves the pitch alone). Correlations against speed, forward speed and lateral
#   speed are all under 0.10, which is what an independent camera angle looks like.
#
# So the block is (pitch, yaw, x, y) - the client's camera orientation and its world position in one
# sample. That is everything a server needs to interpret a movement intent in the player's frame.
````

### javelin/alc.py:268

````text
MEASURED 2026-10-18: 1008 displacements classify as strafe/back/strafe/forward relative to
this angle (47.8% at +90 deg, 24.4% at +180, 11.8% at -90, 5.4% at 0), which is what WASD
movement looks like against a camera yaw. The competing reading, "direction of travel",
fits 5% and is refuted.
"""
return self.a
````

### javelin/alc.py:283

````text
MEASURED 2026-10-18: `b` changes only 770 times in 197810 samples (held camera state, like
the yaw's 729), spans [-30.3 deg, +26.1 deg] (a pitch range), and 691 of the 808 angle
changes are simultaneous with the yaw (turning the mouse diagonally) while 79 are
pitch-only (looking up or down).
"""
return self.b
````

### javelin/alc.py:329

````text
# THE MOVEMENT BUFFER, decoded 2026-10-18 and this is the live position feed.
#
# WHY THIS WAS MISSED FOR SO LONG, and the mistake is worth recording: the idle body is **311 bytes**
# and carries ONE position - the spawn anchor, which never moves. Everything in this project filtered
# for `len(payload) == 311`, so the anchor was all it ever saw, and it concluded the channel carries no
# live position. IT DOES. When the player moves the body GROWS (403-412 bytes) and carries a
# **sliding buffer of the most recent movement samples**, newest first.
#
# MEASURED: 5 entries per message at 20 Hz (0.051 s apart), traced against the client's own position
# accessor polled at 20 Hz during a real 23 u walk. With the frame offset applied, every entry lands
# on the accessor's trajectory with **d = 0.000 u**, entry by entry, message after message. The
# buffer's last entry is the anchor while the buffer is still filling, which is how the two forms
# were tied together.
#
# THE FRAME OFFSET. The positions on the wire are offset from what the accessor reports by a constant
# (-2.2002, +3.3777) - the same "instrument offset" measured earlier and the same one the anchor has.
# It is a frame difference between the two quantities, not noise, and it is why comparing them
# directly produced a constant 4.0311 u.
#
# LAYOUT. Entries are ~63 bytes apart, each `[f32be x][f32be y]` followed by a trailer whose last
# byte before the next entry is a descending input sequence number. The first entry follows the
# 0.05 marker by 12 bytes, exactly like the single anchor does in the idle form - the two forms share
# the same head and differ only in how many entries follow.
````

### javelin/alc.py:364

````text
ANCHORED ON THE MARKER, not on a free scan. A free scan for plausible floats is wrong here: the
filler in this body is full of small values like 0.00 and 2.50 that pass a wide plausibility test,
and the first such false hit blocks every real entry behind the minimum-gap rule (measured: a
free scan returned 1 entry for a body that carries 5). So the walk starts at the marker's own
offset + 12 - the same position the single anchor occupies in the idle form - and each further
entry is searched for in a narrow window after the previous one.
"""
marker = body.find(MOVEMENT_MARKER)
if marker < 0:
return ()
if body.find(MOVEMENT_MARKER, marker + 1) >= 0:
return ()
first = marker + 12
if first + 8 > len(body):
return ()
x, y = struct.unpack_from(">ff", body, first)
if not (_plausible(x) and _plausible(y)):
return ()
entries: list[tuple[float, float]] = [(x, y)]
cursor = first
while True:
px, py = entries[-1]
found = None
for offset in range(cursor + MOVEMENT_BUFFER_MIN_GAP, min(cursor + 80, len(body) - 7)):
cx, cy = struct.unpack_from(">ff", body, offset)
if not (_plausible(cx) and _plausible(cy)):
continue
````

### javelin/alc.py:413

````text
# THE FRAME OFFSET between the wire position and the client's own accessor.
#
# MEASURED 2026-10-18: `wire = accessor + MOVEMENT_FRAME_OFFSET`, constant to 0.000 u. It is the same
# offset the spawn anchor has, which is how the two forms were tied together. It is a FRAME difference
# between two quantities the client computes (the wire value and what `nw_getPlayerPosition` prints),
# not noise - which is why comparing them directly produced a constant 4.0311 u and made an in-sync
# player look permanently desynced.
#
# THE SERVER STAYS IN THE WIRE FRAME. The anchor is in that frame, the buffer is in that frame, and
# the state the server writes back is in that frame, so no conversion is needed for authority. The
# constant exists only for comparing against the accessor, which is a client-side instrument.
````

### javelin/alc.py:430

````text
This is the newest entry of the movement buffer, which is the value that actually follows the
player. Prefer it over `read_claim`: the claim reads the anchor, which only changes on teleport
or respawn (measured - it stayed fixed through a 23 u walk while this moved).
"""
buffer = read_movement_buffer_from_payload(payload)
return buffer[0] if buffer else None
````

## javelin/bundle.py

### javelin/bundle.py:11

````text
THE VERIFIED LAYOUT (build 8654f01d…)
------------------------------------
[00 01 <varint 0x08>]      typed marker
[8-byte prologue]          offsets 3..10: `01 <varint SEQ> 01 01 01 01 00 00`
The six bytes after the seq varint are INVARIANT
across all 78 captured bundles.
[varint payload_length]
[payload]                  a SEQUENCE OF RECORDS, each:
[u8 record_id][u8 fragment_count][fragments…]
````

### javelin/bundle.py:31

````text
The discriminating evidence is the client's own behaviour, measured live with a
Frida probe on `FUN_146af20d0` (one record) and `FUN_146af2340` (one fragment):
````

### javelin/bundle.py:34

````text
* For each record the probe measured the bytes consumed and the number of nested
`FUN_146af2340` calls. The record's `fragment_count` byte **equals the measured
nested-call count in every one of 90 distinct records**:
`01 30`→48, `01 09`→9, `02 03`→3, `03 01`→1, `0d 06`→6, `1d 13`→19.
* Byte-exact on the 78-byte bundle (capture seq 0xab): its payload length is 66
and the payload is **two records of exactly 33 bytes** each (`48 03 …` and
`49 03 …`); 33+33 = 66, and the client measured `consumed=33, fragments=3` for
each.
* `record_id` values are **sequential** across a session (1, 2, 3, …, 0x2e, then
0x48, 0x49, 0x4a) — what a handler index looks like, and `FUN_141717fc0`
indexes exactly that at `state + 0x608 + record_id*0x10`.
````

### javelin/bundle.py:48

````text
THE FRAGMENT GRAMMAR (also verified, 2026-10-10)
----------------------------------------------
A fragment is:
````

### javelin/bundle.py:54

````text
The header is **exactly two varints and there is no length field**. Measured with
a live Frida probe that hooks the shared varint reader plus both readers and
logs, per fragment, every varint read and its offset from the fragment start:
across **300 fragments the first two varints sit at offset 0 and 1 in every single
one**, with zero exceptions; further varints begin at offset 5 or later and are
payload-internal. 48 distinct keys, 47 distinct types, and the key→type binding
is **1:1** (no key ever maps to two types). The keys are sparse
(0,1,2,4,5,9,10,12,13,14,16,19,20,22,27,29,31,…,77), which is what a component
slot table with freed slots looks like — and the spawn record carries exactly 48
fragments with exactly 48 distinct keys.
````

### javelin/bundle.py:77

````text
THE REPLICATION GATE
--------------------
The client accepts an unreliable replication message only when BOTH hold
(`FUN_14643e7b0`): its `clientContextInstanceId` matches `port[+0x80]` (a byte,
live value 1), and its counter is strictly greater than `port[+0x78]`
(`m_lastUnreliableReplicationSeq`). That counter is the `SEQ` varint here.
Because it is a varint, advancing it must **re-encode** it: writing a byte
`>= 0x80` turns a one-byte varint into a two-byte one and shifts everything after
it, which is the `Failed to unmarshal … ValidationError` measured in
`docs/archive/1.400/DECOMP-BACKLOG.md` section 12.3.
"""
````

### javelin/bundle.py:126

````text
class BundleError(ValueError):
"""A state bundle body that does not match the verified layout."""
````

### javelin/bundle.py:243

````text
The counter is a varint, so raising it past the client's high-water can widen
it (53 → 0x80 needs two bytes). This re-encodes rather than overwriting a
byte, so the prologue and payload stay aligned whatever width the new value
needs — a raw byte write is what produced the measured `ValidationError`.
"""
parsed = decode_bundle(body)
return (
encode_type_marker(STATE_BUNDLE_TYPE)
+ _PROLOGUE_HEAD
+ varint.encode(seq)
+ PROLOGUE_TAIL
+ varint.encode(len(parsed.payload))
+ parsed.payload
)
````

### javelin/bundle.py:321

````text
This is the difference between forwarding a captured bundle and sending one we composed:
the caller supplies the replication counter, the record ids, and every fragment's key, type
and payload. Verified as such — composing the captured local-player record from its fragments
reproduces the captured body byte for byte.
"""
return encode_bundle(replication_seq, b"".join(r.encode() for r in records))
````

## javelin/frame.py

### javelin/frame.py:137

````text
# Valid channels are 0..3 (marshal_record enforces the same).
# This guard read `> 4` while per_seq/per_rel hold four slots,
# so a bogus channel 4 indexed past the end and raised
# IndexError out of parse_datagram. Live 2026-10-11: a
# compressed client datagram parsed as raw records produced
# channel 4, the IndexError propagated to the UDP loop's
# feed-error handler, the peer was dropped and the client
# logged transportError 4.
````

## javelin/replay_store.py

### javelin/replay_store.py:92

````text
# Wire type 0x65c IS self-identification. MEASURED 2026-10-25 on build
# 30fe6461 by walking the client's own registration hook: lambda TypeDescriptor
# 0x14a15a2b0 (its name at 0x14a15a2c0 spells
# `InstallRegistrationHook@VPlayerManagerSelfIdentificationMsg@ClientMessagesTrait@Javelin`),
# thunk 0x1414f2b00, record 0x148012b10 slot4 0x1414f2940, which calls
# 0x1416ec940 whose `lea r11,[rip+0x6917808]` at 0x1416ec9f1 points at
# 0x148004200 = `169443e0-a508-4653-b437-49b7a195f69c` = typeIndex[1628] = 0x65c.
# The control is LevelInfoChangedMsg, which the same method resolves to 0x663.
# An earlier version of this comment claimed the opposite from .rdata adjacency
# (the string `LastSpawnedBotCharacterId` sits three names before that GUID at
# 0x1480041e0/0x148004200); that heuristic is disproven by the control, because
# research/derived/wire-type-names.json gives the proven LevelInfoChangedMsg GUID
# no name at all. (That file is the retired adjacency heuristic; the hook-based
# research/derived/replay-type-names.json does name it, 40/40 of the replay.)
# So filling this slot does target player identity.
#
# The 0x65c record has TWO separate binary GUID fields, both left as sixteen
# zero bytes by redaction (measured 2026-10-26): this prefix slot at record
# 0x05 and a second at record 0x3192, the last 16 bytes of the record. Both are
# preceded by the byte 0x05, so the message plausibly carries two identity
# slots of the same shape. This target fills only the prefix one; nothing
# fills the tail one, and which of the two the client consumes is unmeasured.
# Keep this target explicit and preserve the source message unless the exact
# slot is zero.
````

### javelin/replay_store.py:166

````text
The message is `PlayerManagerSelfIdentificationMsg` (wire 0x65c), measured
through the client's registration hook with a validated control; see the note
on REPLAY_SELFIDENT_GUID_TARGET. Filling this slot therefore does target
player identity, which is why the 2026-09-24 negative result matters.
````

### javelin/replay_store.py:357

````text
WHY this exists separately from ``apply_span_substitution``. The client's
local-player gate compares the UUID carried by a PlayerComponentClientFacet
against the character UUID in its local option store, and only a match
lets the manager context be set (measured 2026-10-01: 26/26 comparisons
returned status 2, 26/26 of them with a successful local lookup). In the
capture EVERY player's facet carries that UUID in clear text except the
capture author's own, which is redacted to zeros - and that one is the
record that has to be *ours*.
````

### javelin/replay_store.py:366

````text
The slot is unambiguous: it is a redacted 16-byte span immediately
followed by the length-prefixed display name of the same record
(``<16 zero bytes> <len> <name>``). In the 46 KB state bundles that
selects exactly one span per message (verified on seqs 0x25-0x6c: the
other two 16-byte spans are not followed by a printable name), so a
broad length-based substitution is not needed and the interest=91
bundles stay untouched.
````

## javelin/v3.py

### javelin/v3.py:24

````text
# Official Mixed-Nuts capture is `01 00 00 01`. On 1.400 that trailer
# plus a live RegistrationResponse still yields
# @mm_csdkerr_server_requires_anticheat 24ms after the socket
# (Game.log 2026-09-18 19:18:04) even with enable-anticheat stored 0.
# First byte / last byte are the only non-zero flags; clear them so the
# client does not treat this private world as an AC-required official
# server. Revert if the client then rejects the response entirely.
````

### javelin/v3.py:32

````text
# A/B knob: AZOTH_V3_TRAILER=official restores the captured `01 00 00 01`.
# Do not use it. Live 2026-09-27 18:40 the official trailer fails
# registration outright (`@mm_csdkerr_registration_failed` /
# `@eos_unknown_error`) and pops the main menu. It is not why [mgr+8]
# stays empty. Keep 00 00 00 00.
````

## javelin/wire.py

### javelin/wire.py:35

````text
Verified live 2026-09-24 against build 1.400: the client decoded our
old LSB-first/7-bit `a2 63` (meant for 12706) as 6370, i.e. it read
`(0x63 << 6) | (0xa2 & 0x3F)` -- prefix `10` with 6 low bits in byte 0
and all 8 bits of byte 1 shifted up by 6. Our encoder wrote the two
halves in the wrong order, so every VLQ over 63 bits was wrong. That
is why only the messages over ~76 bytes broke: replay seq 6
(type 0x65c, 12706 B) arrived truncated at 6370 and desynchronised
every message after it.
"""
if value < 0:
raise ValueError(f"VLQ32 cannot encode negative value {value}")
if value >= (1 << 35):
raise ValueError(f"VLQ32 cannot encode value >= 2**35: {value}")
````

## movement.py

### movement.py:9

````text
THE FOUR STEPS, AND WHICH ONE IS ACTUALLY BLOCKED
=================================================
1. **Read** the claim — `javelin.alc`. Measured working.
2. **Validate** plausibility — `MovementValidator`. This is anti-cheat: is the movement
physically possible? It is not desync detection.
3. **Detect** divergence — `DesyncTracker`. The client's claim against the server's own
truth.
4. **Correct** — send authoritative state. **This is the step that is blocked**, and it is
blocked on a specific channel, not in general: `ReceivePlayerPositionClientMsg` (4216)
needs a client-side `IPositionReceiver` that this build never instantiates (installer 0,
register 0, 0 of 225 registered vtables over 37,063 targets). The channel that DOES
work is replicated state: writing the position into the record-1 state bundle moved the
client's own accessor to the server's value with **0.0000 u** error on 2026-10-14.
````

### movement.py:38

````text
THE NOISE FLOOR IS NOT A MAGIC NUMBER
=====================================
The client is *predicted*: its claim leads the server's truth by roughly one round trip, so
a perfectly honest client shows error proportional to `speed * rtt`. A threshold below that
value reports every moving player as desynced. `DesyncTracker` therefore derives its floor
as `max(configured_floor, max_speed * rtt_s)` and lets a caller raise it with a measured
value.
````

### movement.py:46

````text
THE REFERENCE OFFSET IS AN INSTRUMENT PROPERTY, AND IT MUST BE SUBTRACTED
=======================================================================
Measured 2026-10-18 against the client's own `nw_getPlayerPosition` accessor: the wire claim
differs from what the accessor reports by **2.04 u to 4.03 u**, and that offset varies per
session. It is tempting to treat it as a desync and correct it — that is wrong, and it is
exactly the mistake that makes a threshold impossible to tighten.
````

### movement.py:53

````text
**A live run then refuted the first version of this design.** The first `DesyncTracker`
compared the raw claim with the server's own position and argued that no offset was needed
because both were "the same quantity". Measured live on 2026-10-18 (session
`session-20261018T0917Z`): the error was **exactly 4.0311 u in all 2,562 samples over two
minutes**, with a single distinct position — the player never moved. A perfectly in-sync
player therefore sat permanently 4.03 u above a 2.0 u floor and was reported as desynced.
The claim and the server's position are NOT the same quantity; they differ by the instrument
offset.
````

### movement.py:197

````text
The claim is corrected by the calibrated instrument offset before comparison, because the
wire value and the server's position are different quantities (see the module docstring,
and the live run that refuted the no-offset version).
````

### movement.py:241

````text
@property
def threshold(self) -> float:
"""The floor a corrected claim must exceed, including the prediction lead.
````

### movement.py:288

````text
@dataclass(frozen=True)
class Calibration:
"""The measured instrument offset between the wire claim and the accessor."""
````

### movement.py:306

````text
This offset MUST be subtracted before a desync comparison (see the module docstring and
the live run that refuted the no-offset version: a perfectly in-sync player sat 4.0311 u
above a 2.0 u floor for two minutes).
````

### movement.py:373

````text
Measured 2026-10-18 over 12 recorded sessions: the client's input body grows
`93 → 108 → 123 → 138 → 153 → 154` bytes and only carries a position once it crosses
roughly 280 bytes, which happened at **t+8s to t+14s** after the first channel-1 record
in 11 of the 12. The twelfth never grew at all — a failed load, which this gate reports
as "never ready" instead of letting the server validate a stream that carries no claim.
````

### movement.py:442

````text
READ THIS BEFORE TRUSTING IT (measured 2026-10-18, and it is a correction). The value the
channel-1 body carries is **NOT a live position feed**. It is a spawn/reference anchor that
changes only on teleport or respawn. Measured with the client's own accessor polled at 20 Hz
while the player walked 23 u: the accessor moved, the channel-1 value did **not** (0 changes
across 1050 samples in that minute; 2 distinct values and 1 change - a 243 u respawn jump -
across the whole hour). See
`the_channel_one_position_is_a_spawn_anchor_not_a_live_feed_20261018`.
````

### movement.py:500

````text
Used at spawn, where the server itself decides where the player appears - which is the
one moment the server genuinely owns the position (measured 2026-10-14, 0.0000 u).
"""
self.position = position
self.authority = Authority.HELD
self.validator.reset()
````

### movement.py:522

````text
# THE STEP IS MEASURED AGAINST THE SERVER'S OWN POSITION, not against the client's previous
# claim. This matters: `MovementValidator` resets its reference on a rejected teleport, so
# measuring there would refuse a teleport ONCE and then accept the teleported position on
# the next sample - a client that insisted would win after one refusal. Measuring against
# the server's held position keeps refusing for as long as the claim stays far away.
````

### movement.py:591

````text
CAVEAT, measured 2026-10-18: the input this predicts from is a spawn anchor that does not move
while the player walks, so the prediction error reported here measures arithmetic on a constant
rather than a real prediction. The class is correct in shape and will produce meaningful numbers
only once it is fed a live position. Do not quote its error as evidence of prediction quality.
````

### movement.py:694

````text
WHY THE YAW MATTERS. `PredictiveSimulator` estimates velocity from a finite difference of
consecutive positions, which is a lagging estimate: it can only describe the step that already
happened. The client's input stream carries its camera yaw (`alc.MovementState.camera_yaw`,
measured 2026-10-18: 1008 displacements classify as strafe/back/strafe/forward relative to it),
which is a real input, available in the same sample as the position.
````

### movement.py:749

````text
# THE YAW IS MEASURED FROM +Y, NOT FROM +X. Measured 2026-10-18 over 79 displacements
# during a real walk: `(movement heading - yaw)` is **+90.0 deg** in 77 of them (and
# +90..+105 in the other 2) - a constant, not a spread. So the forward direction is
# `(-sin(yaw), cos(yaw))`, which for the measured yaw of -154.04 deg gives
# (0.438, -0.899), exactly the direction the player actually walked.
#
# Using `(cos, sin)` here - the obvious reading - reports a player walking forward as
# walking sideways by 90 deg. It was measured doing exactly that before this fix.
````

### movement.py:802

````text
FREEZE      the server stops refreshing the client's local-player state. MEASURED 2026-10-13: with
that stream off, the client's position is frozen and W does nothing - so this IS a
real, working lever, and it is the strongest one short of disconnecting. It is crude
(it stops the client's simulation rather than steering it) and it is why it is only
used after HOLD has failed repeatedly.
````

## rep.py

### rep.py:63

````text
# Synthesized SelfIdent+LIC with the 21-byte body crashed live 1.400
# (AV 0x146b6f1be, 2026-09-18). The captured official replay now drives the
# post-V3 ladder; keep the synthetic SelfIdent off until the replay is proven.
````

### rep.py:85

````text
# 2026-09-20: the 12.7KB datagram (46KB StateBundle at 1100/chunk → 12
# chunks but ~12.7KB after marshaling) was NEVER acked by the client —
# dropped wholesale while loading, 4229 resends didn't help. Bundle the
# chunks into ~4KB datagrams instead of one giant datagram: a lost
# datagram then costs 3 chunks, not 12.
````

### rep.py:91

````text
# 2026-09-24 (live probe, reverse/probes/client/frida-reader-capture.py): the client
# consumed replay seq 2/4/5 (12B, 76B, 76B) and then the typed-stream reader
# stopped receiving forever -- seq 6 (0x65c, 12706B) never arrived. The
# messages that DO arrive are <= 76B; the first one past that is 12.7KB and
# it is delivered as a SINGLE datagram because it fits under the old limit.
# That single oversized record is what breaks the client's stream: it acks
# the datagram (so the transport looks perfect, 1306/1306 acked) and then
# never delivers the message upward. So cap the single-datagram path well
# below the observed failure point: anything above a few hundred bytes gets
# MF_CHUNKS-split to REPLAY_CHUNK_SIZE, which the client has always
# reassembled correctly.
````

### rep.py:102

````text
REPLAY_SINGLE_LIMIT = 256
REPLAY_RESEND_LIMIT = 6      # max resends per reliable datagram (2026-09-20:
````

### rep.py:104

````text
# seq 12 (12.7KB StateBundle) was resent 4229x and never acked — the client
# drops oversized datagrams during load and re-bombing it made everything
# worse. After the cap, split-retransmit or drop: the 30s InGame timeout
# clears the session anyway.)
# After replay-complete-quiet, maybe_resend runs once per inbound datagram.
# On 2026-10-03 11:14:39 the type-0x08 tail (seq 888/889/890, try 1, 1114 B)
# was retransmitted at ~250/s — 4 per call times the inbound rate — and that
# burst lined up with OnLocalNetworkConnectionWarning. Those seqs sit next
# to the ack high-water, so "512 behind" does not catch them. Once the
# replay has finished, transmit at most 2 resends per 200 ms and skip seqs
# more than 512 below the highest acked seq. Do not apply either gate while
# the replay queue is still live or before greetings_after_replay:
# possession needs the in-burst cap of 4. A skipped resend must not consume
# a try, or the 6-try cap expires a datagram the client was never offered
# again.
````

### rep.py:122

````text
# maybe_resend is invoked from the per-datagram pump, so its "4 per call" cap
# really means "4 x client traffic". Measured 2026-10-09 on a possession run:
# 232 resends in one second, 485 distinct seqs retried, 54 of them exhausting
# all 6 tries. Throttle the CALL rate here instead of weakening the per-call
# cap, which the replay burst genuinely needs for lost possession chunks.
````

### rep.py:130

````text
# Authoritative tick. The server must emit on its OWN clock, not in proportion
# to what the client sends. Before this, every periodic emitter was called from
# on_app_data (once per inbound datagram) and a different, smaller subset was
# called on socket timeout — so with no traffic the replay pump simply stopped,
# and with heavy traffic the server's emission rate tracked the client's.
# Measured 2026-10-09: Pearson(inbound datagrams, server replies) = 0.995, up to
# 286 outbound in one second, and the client stalled under the flood. All
# emitters already gate themselves on their own `_next_at`, so calling them from
# a fixed cadence is safe: they fire only when due.
````

### rep.py:141

````text
# Coalesce the CT_ACKS replies. The 0x40 continuous form acknowledges a RANGE,
# so answering once per window carries the same information as answering once
# per inbound datagram, at a fraction of the outbound rate. Measured
# 2026-10-09: uncoalesced 1:1 replies made the server emit 286 datagrams in
# one second for 185 inbound, the client stalled under the flood, stopped
# sending, and its ClientSDK dropped the transport at 10 s of silence
# (`transportError 4`, the red cable). The official capture shows the server
# sending ~3041 ch0 datagrams for 867 inbound ch0 — it does not answer 1:1.
````

### rep.py:150

````text
# Width of the continuous ACK window, in inbound envelope sequences.
#
# MEASURED 2026-10-14, and this is a real server bug that costs the session: the CT_ACKS was
# `[ack_first=inbound_first, ack_last=current]` with `ack_first` PINNED to the session's first
# sequence, so the acknowledged range grew by one per datagram for the whole session. The two
# fields are 16 bits, so a wrap-aware reader can only represent a range narrower than half the
# space (32768); past that the range is ambiguous and the client stops treating its reliable
# records as delivered. It does not report an error - it RETRANSMITS. Measured in one session:
#
#   last envelope seq below 32768 : 32767 at 08:42:44
#   first at/above                : 32768 at 08:42:44   (ACK width 32766)
#   first retransmitted client record: relSeq 1836 at 08:42:45
#
# From that instant the client re-sent every reliable record ~200 times: 140 174 channel-0
# ping records in 10 minutes carrying only **660 distinct sequences** (212x), against 1.2x
# earlier in the same session, with OnLocalNetworkConnectionWarning climbing ~1/s throughout.
# The server's own outbound rate, ACK range and reliable-sequence stream stayed correct and
# constant, so this is an addressing-window defect, not a load or transport failure.
#
# The fix is a sliding window: acknowledge the most recent ACK_WINDOW sequences instead of
# everything since the session started. 16384 is half the safe maximum and, at the measured
# ~21 inbound datagrams/s, still covers ~13 minutes of history.
````

### rep.py:173

````text
# Minimum seconds before the SAME reliable datagram is retransmitted again.
# 0.3 is the long-standing value. Raising it throttles the in-flight resend
# storm that peaks while the paced replay drains (measured 650 resends in one
# second, which lines up with a burst of OnLocalNetworkConnectionWarning).
# Default unchanged; A/B with AZOTH_RESEND_INTERVAL_S.
````

### rep.py:179

````text
# 2026-09-24: with the limit above, 12 chunked datagrams of the 12.7 KB
# message (type 0x65c) reach the client but it only reassembles 6370 of
# 12706 bytes, then the stream turns to garbage (`num_bytes=0`). The client
# acks every datagram, so nothing is lost on the wire: the chunks arrive
# back-to-back faster than the client's Carrier drains them. Pace them.
# AZOTH_CHUNK_GAP_MS tunes the delay; 0 restores the burst form.
````

### rep.py:186

````text
# 2026-09-24: with pacing the stream flows (4 -> 176 messages reach the CSDK
# reader) but the 12.7 KB message is still reassembled to exactly 6370 bytes,
# every attempt, so it is a protocol convention and not a race. Two readings
# of the MF_CHUNKS `numChunks` u16 are possible: a countdown (12,11,...,1) or
# the constant total (12,12,...,12). This knob selects which one we emit.
#   total (default) = every record carries the same count
#   downcount       = each record carries the remaining chunk count
````

### rep.py:194

````text
# Post-replay heartbeat (type 0x15d). The capture shows the official server
# pinging the client with a 12-byte ch0 message every ~1s:
#
#     body = 00 01 9d 05 00 03 <6-byte LE-ish tick>
#
# and the client answering with a 36-byte 0x15d that ECHOES our tick verbatim
# (plus a 4-byte value and 16 zero bytes it fills in itself). The tick is a
# monotonic nanosecond counter: consecutive captured values differ by ~1e9
# (exactly one second), e.g. 6ef6af912d74 -> 6ef6eb43dd6b -> 6ef726e74673.
#
# Why this matters: the client's state watchdog (FUN_146445e10) counts ticks
# in which NO expected message for the current state arrived, and tears the
# connection down when the counter reaches the state's budget. Measured
# 2026-09-27: once the replay stream ends the server goes quiet, the client
# sits in InGame for ~44 s and then reports
# `State(InGame) is timeout : frames 10, currentTimeoutIntervalTimeoutCount 1`
# followed by `connection_ingame_timeout`. Continuing the ping keeps the
# exchange alive. The tick never has to match the client's own clock — the
# client only echoes it — so we continue the captured series.
````

### rep.py:219

````text
# FULL-DATAGRAM HEX LOGGING. Default OFF since 2026-10-19.
#
# WHY THE DEFAULT CHANGED. This logs every outbound datagram as hex, which is what the protocol work
# needs - but a live world sends ~200 datagrams/s of 1 KB, so the file grows at about **1 MB/s**: a
# single 84-minute session produced a **4 GB** `world.log`, and one afternoon of experiments left
# `.azoth/logs/` at **7.3 GB** on a disk already at 78%. That is a real operational hazard (disk
# pressure while a game and a DTLS server are both writing), so the verbose form is now opt-in.
#
# The structured events (`state-stream`, `replay`, `reply`, `heartbeat`, `movement-*`, `npc-*`, ...)
# are NOT affected: they stay on, so every measurement this project makes still works. Only the
# `raw_full` hex dump of each datagram requires AZOTH_LOG_OUTBOUND_PAYLOADS=1.
````

### rep.py:239

````text
# Historical post-replay activity-stream experiment (type 0x1b88), not a
# current connection or red-cable fix. The 2026-10-04 A/B included one
# 40-minute REP session followed by a disconnect; it did not prove that this
# message refreshed the relevant clock or deliver a stable user-visible ALC
# connection. Later live ALC probes found +0xAA0 stayed closed and the HUD
# +0xAA8 response stamp stopped advancing, while REP transport and the HUD
# indicator could disagree. Keep this experiment opt-in and document its
# results in research/atlas/client-functions.json. The capture contains 23
# identical 42-byte 0x1b88 bodies; whether their GUID takes the old miss-path
# clock update remains unproven. Do NOT extend this to 0x08: replaying the
# captured tail bundles already cost the ClientContext once
# (AZOTH_REPLAY_STATE_STREAM lesson).
````

### rep.py:256

````text
# Post-replay state-bundle stream (type 0x08). The capture's steady state is
# dominated by R-direction 0x08 bundles: 79 of them, and the last 17
# (seq 0xa0..0xb0, every one under REPLAY_CHUNK_SIZE so it stays a single
# datagram) run right up to the end of the capture. Our replay stops at 0xb0
# and the server then only pings 0x15d, while the real server kept streaming
# 0x08. Measured consequence: `OnLocalNetworkConnectionWarning` climbs
# monotonically (1 -> 117 between 21:26 and 21:45 UTC on 2026-10-03) and the
# client finally logs `disconnected from REP` -> state Disconnected. So
# continue the real stream instead of inventing bodies: cycle the captured
# tail bundles in order, each with a fresh outbound seq/rel, exactly as
# _send_replay_message does. No body is synthesised.
# MEASURED 2026-10-04: this stream BREAKS THE CONNECTION and is therefore OFF by
# default. With it on, a fresh client did this: spawn 06:54:49 UTC, ClientContext
# created 06:54:53, then at 06:55:12 `disconnected from REP` +
# `@mm_csdkerr_disconnect (4)` + `JavelinGame::OnConnectionFail`, the client
# reconnected from scratch, and on that second connection `clientContext->Initialize`
# never ran again, so Game.log filled with 758
# `HandleUnexpectedMessage skipping ReceiveStateBundle ... clientContext == nullptr`
# and every world state update was dropped. With the stream OFF (same build, same
# world): ONE spawn, Initialize ran, exactly ONE skipped bundle, no disconnect, no
# Connection fail, and `OnLocalNetworkConnectionWarning` stayed at 1. So looping the
# captured tail bundles re-triggers the client's login/spawn path and costs the
# ClientContext. Do not re-enable this as a fix; the cable needs a different
# continuation (see the ClientContext note below).
# MEASURED 2026-10-13: this is no longer experimental - it is what makes the session
# correct. The real server never stopped sending type-0x08 state, and with our replay
# stopping at 0xb0 the client's ALC "last response" stamp ages out and the HUD cable goes
# red (see RED_CABLE_FIXED_record1_state_stream_refreshes_the_alc_stamp_20261013).
# Two measured facts set the defaults:
#   * the LOCAL PLAYER's own state is record_id 1 and lives only in the bundles at replay
#     seq 0x98/0x9A/0x9C/0x9E, all BELOW the old floor of 0xA0, so the old default never
#     re-sent the player's state at all - the floor is now 0x94;
#   * the cable clears when the player's record is re-sent more often than the amber
#     threshold (~2 s), so it gets its own faster period while the rest of the world
#     state keeps the original's ~1/s rate.
````

### rep.py:301

````text
# The bundles that CARRY THE LOCAL PLAYER'S POSITION get their own timer.
#
# MEASURED 2026-10-14 and 2026-10-18: the position is NOT in the 7154-byte record-1 bundles the
# player stream sends. It is in the 46393-byte record-1 bundles - the spawn record, 48 fragments,
# replay seq 0x2a..0x6c - which sit BELOW `STATE_STREAM_MIN_SEQ` (0x94), so the replay sent them
# once and the stream never did. That is why the client's position stayed anchored at the
# capture's value: the server had authority over the STARTING POINT and over nothing after it.
#
# 0 (default) keeps them out of the stream, exactly as before. A positive value loops them at
# that period, which is what makes the position authoritative OVER TIME rather than only at
# spawn. They are 46393 bytes and therefore chunked, so the period is the bandwidth trade:
# 1.0 s is ~46 KB/s. The measurement that matters is not the period but whether a position
# changed MID-SESSION reaches the client at all, so 1.0 s is a reasonable first value.
#
# Only DECODABLE bundles are armed. The capture's seq 0x25 carries the pair but is the first
# message of its datagram, so its stored body has a datagram-level preamble and
# `decode_bundle` refuses it (the documented 1-of-79 exception). Sending it through this path
# would fail the replication-seq rewrite and be dropped by the client's gate anyway.
````

### rep.py:322

````text
# MEASURED 2026-10-13: the local player's own state record is what refreshes the ALC
# local client's "last response" stamp, and that stamp IS the red HUD cable
# (age = clock() - *(alc + 0xAA8); amber ~2 s, red ~15 s).
#
# In the capture the local-player record is `record_id 1` and it appears only in the
# four 7154-byte bundles at replay seq 0x98/0x9A/0x9C/0x9E (152/154/156/158) - all of
# which sit BELOW the stream's old default floor of 0xA0, so the stream never re-sent
# them. Measured consequence: with the floor at 0xA0 the stamp NEVER moved (age grew
# 110 s -> 250 s, cable RED); with the floor at 0x94 it refreshed 12 times in 140 s and
# the cable dropped from RED to YELLOW.
#
# This knob restricts the stream to bundles whose FIRST record id equals the given
# value, so every send is a refresh instead of one in 29. 1 = the local-player record.
# -1 (default) keeps every bundle at or above the floor.
````

### rep.py:337

````text
# The client deduplicates replication by seq: FUN_14643e7b0 accepts an unreliable
# replication message only when `msg.clientContextInstanceId == port[+0x80]` AND
# `*(u64*)(msg+0x28) > port[+0x78]` (m_lastUnreliableReplicationSeq); FUN_1406d97b0
# is just `return msg+0x28` and FUN_1406c10a0 is `return byte [msg+0x30]`.
# Measured 2026-10-03: the high-water sat at 53 and every re-sent captured bundle
# carried its ORIGINAL seq (0xa0 -> 0x25=37 ... 0xb0 -> 0x35=53), so all 255 were
# rejected as already seen. The seq is a plain byte at body offset 4 of a 0x08
# bundle (`00 01 08 01 <seq> ...`). Re-sending a captured bundle therefore has to
# continue the counter above the high-water; that is the same thing the real
# server did, not a synthesised body. STATE_STREAM_SEQ_BASE is one past the
# highest captured seq.
# The counter is a PREFIX VARINT, not a raw byte. Overwriting one byte with a
# value that needs two bytes (0x80 and up) turns a one-byte varint into a
# two-byte one and shifts the whole fragment list, so the client reports
# `Failed to unmarshal MessageEnvelope::m_message` /
# `unmarshalError: ValidationError`. That is the real cause of the 2026-10-09
# A/B below, where the rewrite looked like it corrupted "any write to body[4]":
#   FLOOR=0x80 (old default) -> 32 `Failed to unmarshal` (0x80 = 2-byte varint)
#   FLOOR=0x36               -> 32 `Failed to unmarshal` (1 byte, but the
#                               capture's own re-applied records also fail)
#   REWRITE=OFF              ->  0 `Failed to unmarshal`, 1 skip, 7.4 min stable
# With REWRITE=OFF the bundles are not fixed, they are DROPPED: their counter is
# at or below the client's high-water, so the replication gate discards them
# before any deserialization is attempted. "0 failures" therefore does not mean
# they applied. The rewrite now re-encodes the varint through the verified
# parser (`javelin.bundle.with_replication_seq`), which fixes the width problem;
# the remaining open question is whether re-applying a captured record is
# idempotent client-side, which needs a live run to settle.
# Default ON: with the rewrite OFF the re-sent bundles keep their captured counter, which
# is at or below the client's high-water, so the replication gate DISCARDS every one of
# them (measured: a session sent 697 bundles with zero client-side errors and behaved as if
# nothing had been sent). The rewrite re-encodes the varint through the verified parser, so
# it does not have the width bug that made an earlier version corrupt the body.
````

### rep.py:375

````text
# Measured 2026-10-03: the replay itself pushed the client's high-water to 127,
# so a stream starting at 54 spent ~70 messages being dropped before it passed
# it. Start above any captured seq instead of just above the armed bundles.
````

### rep.py:392

````text
# MEASURED 2026-10-13: the captured 0x1096/0x1097 bodies carry a 16-byte TARGET at
# body offset 4 (right after `00 01 <type varint>`), and it is
# `93a3e477cb5fd51ebf85314bbc4a951a` - the capture session's own local id for the
# client's `TimeComponentClientFacet`. Our replay sends that body verbatim, and the
# client rejects it: `RMIDispatch: The facet target ID couldn't be found
# {targetLocalId: 10638597947943539998}` (0x93a3e477cb5fd51e). The facet EXISTS in our
# session (`TimeComponentClientFacet` is bound at `component + 0x80` on component 65,
# measured), so only its LOCAL id differs: the registry assigns ids per session. This
# knob re-addresses those two messages to an id discovered at runtime.
#   unset        -> send the captured target (previous behaviour)
#   <32 hex>     -> use that 16-byte target
#   file         -> re-read INPUT_RESPONSE_TARGET_FILE on every send, so a live probe
#                   (reverse/probes/client/frida-facet-target-id.py) can publish the id
#                   mid-session without restarting the client
# MEASURED 2026-10-13: our input-response goes out on CHANNEL 0 in the capture's
# `[vlq32 len]` container, because that is what `_send_replay_message` does. But the
# message it answers arrives on CHANNEL 1 (the client's 0x635 stream), and the client's
# own channel-1 records use a different container and a different field order:
#     client -> server:  [u32 BE crc32][u32 BE len][16-byte target][00 01][type][body]
#     capture server -> : [vlq32 len][00 01][type][16-byte target][payload]
# (measured: 9997 channel-1 records with flags 0x20 in one session, all carrying the
# crc32+len container). Nobody has yet sent the ALC answer as a proper channel-1
# record, so these two knobs exist to test exactly that - a one-variable A/B.
````

### rep.py:443

````text
# The client is predicted, so its claim legitimately leads the server by about one round
# trip. On loopback that is small; the floor is what stops a moving player being reported as
# desynced, and the measured instrument offset (2-4 u) is deliberately NOT part of it.
````

### rep.py:453

````text
# CORRECTION (default off): send ONE position-bearing bundle when a desync is detected.
#
# WHY EVENT-DRIVEN AND NOT A STREAM. The first attempt at authority-over-time streamed the
# position-bearing bundles at 1 Hz. That is wrong for two independent reasons, and the second
# one broke a live session on 2026-10-18:
#
#   1. The client is PREDICTIVE: it moves its own character locally. Sending its position every
#      second fights that prediction and produces exactly the rubber-banding a correction is
#      supposed to avoid.
#   2. The position lives in the SPAWN record (record 1, 48 fragments, all of the area's
#      entities). Re-sending it re-processes the whole spawn, not just the player, and the
#      local character became invisible while every protocol counter stayed clean - 0
#      `Failed to unmarshal`, 0 `ValidationError`, 0 `transportError`. Valid bytes, wrong
#      message, at the wrong time.
#
# What the real server does is correct only when it disagrees. That is exactly what
# `DesyncTracker` already decides, so the correction is a single send on a transition, followed
# by a rebaseline so the same divergence is not corrected twice.
#
# A hard cap per session is deliberate: the first attempt sent 93 bundles before it was stopped,
# and an unbounded correction loop would be the same mistake with a different trigger.
````

### rep.py:476

````text
# The Carrier FLAG BYTE for a correction. MEASURED 2026-10-18 (decompiled FUN_14643e7b0): the flag
# selects between two gates that are NOT equivalent. `byte[msg+8] == 0` takes the reliable path,
# which runs the dispatcher but never advances `port[0x78]`, the client's replication high-water.
# Anything else takes the unreliable replication gate, which requires the seq to be strictly
# greater than the high-water and THEN sets it. Every captured state bundle the client applies
# arrived through the second path (flags 0x20), while this server sent 0x21. So the default here
# is the client's own form; 0x21 reproduces the previous behaviour for an A/B.
````

### rep.py:495

````text
# CORRECTION ESCALATION. A single rejected claim is normal (a lag spike, a dropped input) and is only
# HELD. The server escalates only when the client KEEPS claiming the impossible - the signature of a
# client that will not converge, which is what the vendor's `alc-speed-hack-fix-v2` cvars are named
# after. Past `freeze_after` the player state stream stops (measured 2026-10-13 to freeze the client's
# simulation); past `disconnect_after` the peer is dropped.
````

### rep.py:527

````text
# EXPERIMENTAL (default off): answer the client's channel-1 local-player state stream
# with a real, TYPED movement message instead of an echo.
#
# WHY THIS IS THE BEST CANDIDATE YET. The measured asymmetry is the strongest signal
# in the whole protocol: the client sends its local-player state on channel 1 about
# 20 times a second and the server has NEVER answered on channel 1 or 2. The client's
# own cvars name the contract that is missing:
#
#     javelin.alc-server-timeout-for-input / -for-ui / -for-ui-high
#     javelin-server.enable-alc-movement-reporting
#     javelin-server.alc-movement-reporting-period-seconds
#     javelin-server.ALC-max-input-to-combine
#     javelin-server.alc-update-parametric-blend-params-on-server
#
# ALC = Actor Local Control: the client sends INPUT, the server COMBINES it and
# answers with authoritative position. Without that answer the client has no
# authority to move, which is exactly what is observed.
#
# WHAT IS SENT. `ReceivePlayerPositionClientMsg` (wire type 4216, GUID
# 39ca8bca-2ee8-4104-b0e9-7c2a51b52fb4). Its wire layout was decoded statically from
# the client's own object-vtable marshal (FUN_143f97c70) and unmarshal
# (FUN_143f97d10), which agree, so the 36 bytes below are the client's format and not
# a guess:
#
#     8 bytes  u64 BE   \ 16-byte actor id (the player entity) split in two
#     8 bytes  u64 BE   /
#     8 bytes  u64 BE      local-player key
#     4 bytes  u32 BE   \  position group
#     4 bytes  u32 BE    |
#     4 bytes  u32 BE   /
#
# Framing is the same typed envelope the ch0 stream uses: `[00 01 <prefix-varint>]`
# then the body. The default channel is 1, because that is the channel the client's
# own input stream uses.
#
# The three u32s are the position group by static evidence (they are handed to a
# 16-byte compound that a transform-like setter consumes); their SCALE and AXIS ORDER
# are unknown, so this is an experiment to be A/B'd, not a finished feature. A wrong
# scale cannot crash the client: the unmarshal reads fixed widths in this order.
````

### rep.py:570

````text
# RELIABLE BY DEFAULT: required for the client to decode wire 4216. This is
# NOT a measured movement fix; the client currently fails the RMI facet lookup.
#
# Every position reply before that date went out with
# `flags_override = 0x20` (unreliable), and the client's Carrier ACKs an
# unreliable channel-0 record but never hands it to the inbound message decoder
# `FUN_146b6eb70`. The observable signature was a CLEAN client log plus ZERO
# calls into the client's own reader `FUN_143f97d10`, which was misread three
# times as "wire type 4216 is not receivable". It is receivable: with
# `flags 0x21` the typed dispatcher resolves index 4216 and the reader runs
# 1:1 with the sends. An earlier claim that this moved the player used an invalid
# screenshot-diff metric and was retracted. Game.log now shows 4216 dispatch
# failing because targetLocalId has no facet target. Keep reliable as the
# decode-tested variant; do not describe it as movement until transform motion
# and successful facet delivery are measured.
````

### rep.py:603

````text
# RELIABLE ON CHANNEL 0 BY DEFAULT, like the position reply, and for the same measured
# reason: the client's inbound decoder only sees a Carrier record with MF_RELIABLE set.
# The first attempt at this message (2026-10-11) went out unreliable (`flags 0x20`) on
# channel 1, so it was Carrier-ACKed and never decoded -- which is why its "accepted
# without error" reading was weak evidence (an undecoded message is dropped silently).
# Body layout is byte-verified against the client's own reader FUN_146a55240 (16-byte raw
# blob + u32 BE = 20 bytes, `.azoth/night/subagent-movement-codecs.md` 2.3), so the body
# was never the problem; the framing was.
````

### rep.py:614

````text
# The record container the reply is wrapped in.
#
# "server" (default): `[vlq32 len][00 01][type][body]`, the form the capture's own
#   server->client stream uses. The client accepts it on channel 0.
# "client": `[u32 BE crc32][u32 BE len][16-byte target][00 01][type][body]`, which is
#   what the client itself puts on channels 0 and 1. Verified over one live session:
#   285/294 channel-0 records and 40279/40279 channel-1 records satisfy BOTH the CRC
#   and the length field. The client's streaming channel (1, type 0x635) uses this
#   container exclusively, so a reply that must be read as a channel-1 record has to
#   use it too.
````

### rep.py:625

````text
# The message's 16-byte target blob (body[0:16] and, in the "client" container, the
# record target). Empty = the client's actor id from the replay.
#
# MEASURED 2026-10-11 (probe reverse/probes/client/frida-rmi-targets.py, live client):
# the RMI target id of this message is its body's first 8 bytes, and the client's
# target registry holds 37063 entries (capacity 131072). The actor id the server has
# been sending (`1a954abc4b3185bf`) is NOT one of them: 601 lookups, 0 hits, which is
# the `facet target ID couldn't be found` line in Game.log. The 16-byte blob that the
# capture's own input-response messages carry (`93a3e477cb5fd51ebf85314bbc4a951a`)
# IS registered: 136 lookups, 136 hits, same session. So this knob exists to send the
# position reply to a target the client actually has; it is a one-variable A/B, not a
# finished feature. See `rmi_dispatch_facet_target_registry_20261011` in the atlas.
````

### rep.py:638

````text
# Controlled replay A/B for the six explicitly redacted 36-byte UUID slots.
# off preserves the capture; character|session fills only the allowlisted
# offsets in javelin.replay_store. Never inferred from arbitrary body text.
# ---------------------------------------------------------------------------------------------
# CLIENT-FACET RESPONSES: SEND THEM WHEN THE CLIENT CAN RECEIVE THEM
# ---------------------------------------------------------------------------------------------
# MEASURED 2026-10-13, and this is the whole of the "our replay talks to a different client"
# problem. A clean session logged 29 `RMIDispatch: The facet target ID couldn't be found`
# errors, ALL of them inside a single millisecond, 1 ms BEFORE `player spawn succeeds`, while
# the replay itself drains 8 s AFTER it. So the replay blasts responses at a client whose
# object graph does not exist yet, and because the replay sends each message once, that data
# is lost for the rest of the session.
#
# Which action is correct depends on whether the client has the facet AT ALL, which was
# measured against the live player entity's 107 bound client facets:
#
#   PRESENT (so the message is fine, it is just early) -> DEFER until the replay drains
#     TimeComponent, GameModeParticipant, GridTracking, Contracts
#   ABSENT  (so there is no target and never will be) -> DROP
#     GlobalStorage, EventNotification, VoiceChat
#
# A dropped message here is not data loss: it answers a request our client never made (the
# replay is another client's capture), so the client has nothing waiting for it. Measured: the
# client sends 43 distinct request types in a session and `GlobalStorageComponentServerFacet_
# RequestReplicateStorageSearchResults` (wire 7039), the request behind the 23 storage-search
# replies, is not one of them.
````

### rep.py:674

````text
# ---------------------------------------------------------------------------------------------
# RESPONSE -> REQUEST: a captured response is only answerable if OUR client asked for it
# ---------------------------------------------------------------------------------------------
# MEASURED 2026-10-14. This replaces a static "facet absent -> drop" table with the rule the
# measurement actually supports: a typed `*ComponentClientFacet_*` response exists because some
# client sent the `*ComponentServerFacet_*` request it answers, and OUR client is not that
# client. The replay is another client's capture, so it contains answers to requests ours never
# makes; the server used to blast them at a client with no target and lose them silently.
#
# Pairs are derived two ways and both are recorded in docs/archive/1.400/INBOUND-REQUESTS.md:
#   * ORDERING: in the capture the response follows its request. Contracts seq 59 -> 67,
#     VoiceChat seq 100 -> 101, the input burst seq 110-114 -> the time pair 117/118.
#   * NAMING: `XComponentServerFacet_M` / `XComponentClientFacet_OnM` in the same component
#     family (regenerate the name table with `everfall-re wire-names`).
#
# An EMPTY tuple means the response has no identifiable request in the capture: it is an
# unsolicited server push, and it is handled by ABSENT_FACET_RESPONSES instead.
````

### rep.py:700

````text
# Inventories OnQueryInventories <- QueryInventories (0x169D).
#
# CORRECTED 2026-10-19: this was `(0x169D,)`, which made the server HOLD and then DROP both
# captured inventory responses, because the client never sends 0x169D - not in the committed
# capture (0 of 39 client messages) and not in any live session (0 `inbound-typed` events).
# The real server DID send them (seq 0x28 and 0x29), unsolicited, and the client accepted them.
# So requiring a request that never arrives suppressed a legitimate push. The empty tuple means
# "no request required", which is what the capture actually shows.
````

### rep.py:712

````text
# Unsolicited responses whose client facet was measured ABSENT on the live player entity: there
# is no target and never will be, so no request can justify them. This is the ONLY remaining
# static drop, and it is one type. (0x1B88 and 0x1067 used to be here; 0x1B88 is now dropped
# because the client never sends 0x1B7F, and 0x1067 is now SENT because the client does send
# 0x066B -- a request-correlated rule is a sharper instrument than the facet survey was.)
````

### rep.py:721

````text
# The PRE-2026-10-14 drop set, kept ONLY so `AZOTH_REPLAY_REQUEST_GATING=0` reproduces the old
# behaviour exactly for an A/B. With gating on it is not used at all: 0x1B88 is dropped by
# request correlation and 0x1067 is sent because the client asks for it.
````

### rep.py:746

````text
# ---------------------------------------------------------------------------------------------
# INBOUND TYPED REQUESTS: the client asks, the server answers
# ---------------------------------------------------------------------------------------------
# MEASURED 2026-10-14. Until now the server had NO inbound typed dispatcher at all: every typed
# request the client made was acknowledged at the transport level and then ignored. Measured with
# `everfall-re inbound`: 19 requests in a short session, 29 in one that exercises more UI.
#
# The shape is uniform and was measured, not guessed. Every client->server typed request is
#
#     [u32 BE crc32][u32 BE len][16-byte facet target][00 01][prefix-varint type][params]
#
# i.e. after the type marker the FIRST 16 BYTES ARE THE TARGET FACET'S LOCAL ID, and that id is
# exactly what a reply has to address. Two consequences the dispatcher uses:
#
#   * `0x1098` TimeComponentServerFacet_SyncToClient carries the TimeComponent client facet's
#     local id. That is the target the captured 0x1096/0x1097 reply needs, so the client HANDS US
#     the address instead of us guessing it from the capture or publishing it with a Frida probe.
#     Measured: the request's target was 93a3e477cb5fd51ebf85314bbc4a951a, the same value the
#     `frida-facet-target-id.py` probe had to discover live.
#   * `0x09FC` ContractsComponentServerFacet_LookupContractsByParticipant carries
#     4c0c0ed6478a69dabf85314bbc4a951a, which is byte-for-byte the target of the captured 0x08E6
#     response body - so the captured answer is addressed correctly when sent to the requester.
````

### rep.py:771

````text
# Requests whose params we keep for inspection. Nothing here changes wire behaviour by itself.
#
# 0x05B2 is marked UNVERIFIED on purpose. MEASURED 2026-10-14: the wire-name registry used to give
# this wire the same name as 0x0A4D, because the .rdata descriptor region is
# `<name>\0<pad>\0<GUID1>\0<GUID2>` for some types - ONE name followed by TWO GUIDs - so an
# adjacency scan hands the name to both. The name belongs to the FIRST GUID (0x0A4D); 0x05B2's
# real method name is unknown. The FAMILY is certain (it sits among
# `ObjectivesComponentServerFacet_*` and shares the Objectives facet target), the method is not.
````

### rep.py:805

````text
# Responses the DISPATCHER owns: it sends them when the client asks, so the replay must not send
# them once and forget. Measured: the client asks for contracts twice in a session and for time
# sync once, and the replay answers each exactly once, ever.
# The inventory response the SERVER COMPOSES. Measured 2026-10-19: the client never sends 0x169D, so
# the response is an unsolicited push - which is what the real server did (seq 0x28 and 0x29).
````

### rep.py:866

````text
# ---------------------------------------------------------------------------------------------
# AUTHORITATIVE STATE: the server composes the player's own bundle instead of forwarding it
# ---------------------------------------------------------------------------------------------
# MEASURED 2026-10-14, and this is the first place the server OWNS the bytes rather than replaying
# them. The record-1 bundle is the local player's own state - the record that makes the client
# simulate the player and refresh the ALC stamp - and until now the server forwarded the captured
# body verbatim. Its fragment layout is now known from the CLIENT (a probe hooked the record reader,
# the fragment reader and the shared varint reader and reported each fragment's offset from the
# record start; see `research/derived/state-bundle-fragments.json`), so the bundle can be taken
# apart and put back together by us.
#
# Two things are true of the recomposition and both are asserted rather than assumed:
#   * it is BYTE-EXACT - composing the captured record from its own fragments reproduces the
#     captured body in all four record-1 bundles, so nothing about the wire changes by accident;
#   * therefore a change is deliberate: the only way the bytes differ is the override below.
````

### rep.py:882

````text
# Optional field override, `key=<k>,off=<n>,hex=<bytes>`: replace the byte range starting at
# `off` bytes into fragment <k>'s PAYLOAD (after its two-varint header) with the given bytes. It
# only applies to the player's own bundle. Empty = compose and verify, change nothing.
#
# The measured candidate: fragment key=16 type=11 of the record-1 bundle is the ONLY field that
# differs between the captured copies (3 bytes at payload offset 8: `0975bf` -> `0aa7c2`), which
# makes it the one field the capture proves is live state rather than a constant.
````

### rep.py:903

````text
# ---------------------------------------------------------------------------------------------
# THE LOCAL PLAYER'S POSITION, LOCATED BY VALUE (measured 2026-10-14)
# ---------------------------------------------------------------------------------------------
# The position is NOT in the 7154-byte record-1 bundles the state stream sends. It is in the
# 46393-byte record-1 bundles - the SPAWN record, 48 fragments, replay seq 0x2a..0x6c - which sit
# BELOW the stream's `MIN_SEQ` floor of 0x94 and are therefore sent once by the replay and never
# again. That is the whole reason the client's position is anchored at the capture's value.
#
# Located by VALUE, not by a guessed offset: searching the spawn payload for the client's own
# frozen position as big-endian float32 finds its first two components at payload offset 38332,
# byte-exact (9343.6416015625, 2786.732666015625). The third component is NOT in the payload in any
# encoding tried (f32/f64, and scaled i16/i32/i64 at x1/x10/x100/x1000/x1024), so the wire carries
# a 2D position and the client derives the height - which is why the override below writes two
# floats and not three.
````

### rep.py:918

````text
# THE ONE FRAGMENT THAT CARRIES THE POSITION, and its byte range in the spawn payload.
#
# MEASURED 2026-10-18 from the CLIENT (`python ef.py probe frida-fragment-grammar
# --min-fragments 20`): the 46393-byte spawn payload is a sequence of 48 fragments whose
# boundaries the client itself reports. Fragment #35 starts at payload offset **38310** and the
# next one starts at **38397**, so it is 87 bytes; its header is `10 0b` (key=16, type=11) and
# its payload is 85 bytes with the position at payload offset 20.
#
# The boundaries are deterministic: the probe captured the same 48 offsets 25 times in one
# session, and the replay store's 24 captured copies of this record carry a BYTE-IDENTICAL
# fragment #35. So the range is protocol data for this record, not a guess.
#
# WHY THIS MATTERS. The position lives inside the SPAWN record, which is the whole area's spawn
# state (48 fragments, every entity). Re-sending that record to correct a position re-processes
# the entire spawn: measured 2026-10-18, the local character became INVISIBLE while every
# protocol counter stayed clean (0 `Failed to unmarshal`, 0 `ValidationError`, 0
# `transportError`) - valid bytes, wrong message. Carrying only this fragment makes the
# correction a 103-byte message instead of 46407, i.e. **451x smaller**, and it touches exactly
# one component instead of the whole area.
````

### rep.py:941

````text
# WHICH POSITION THE SERVER WRITES INTO THE STATE IT SENDS.
#
#   `sim`  (DEFAULT) the position the SERVER computed from the client's own input stream and
#          validated. This is what makes the world server a server for the player's position rather
#          than a replayer: the value it reports is derived, not captured. Falls back to the capture
#          until the simulator has its first sample.
#   `file` re-read on every send, for changing the position mid-session without a restart. Used by
#          the provocation lever and by the earlier experiments.
#   `x,y`  a fixed override, for an A/B.
#   empty  leave the capture alone (the pre-2026-10-18 behaviour).
#
# It defaults to `sim` because a server that reports a captured constant is not a server. Set
# AZOTH_STATE_POSITION= (empty) to get the old replay behaviour back.
````

### rep.py:963

````text
# MOVE A CAPTURED ACTOR INSTEAD OF CREATING A NEW ONE (default off).
#
# WHY THIS EXISTS, and it is the honest re-scope of the entity item. Measured 2026-10-19, four
# independent ways: creating a NEW visible actor is not reachable from the server in this build -
# duplicating the 48-fragment spawn record (the one that creates the visible player) is accepted with
# zero errors and produces no body, the Transform gate registers 0 of 30 slice jobs, and a full census
# found that **0 of 31 objects in the world answer** the interface that would give a remote slice its
# `GameTransformComponent`. The bodies that DO appear are the capture's own, delivered by the replay.
#
# But those bodies exist and can be MOVED: an entity's position is a big-endian f32 pair inside a
# bundle the stream already re-sends, so rewriting it needs no new entity, no Transform, and no
# registration - the same mechanism that already moved a captured structure (the player stood on a
# house that had not been there) and that owns the local player's position.
#
# `AZOTH_MOVE_ACTOR_SEQ` is the replay seq whose bundle carries the actor to move (default 0xa1 =
# record 29, the character 5.8 u from the player in the capture). It only RESOLVES the actor's
# captured position; the rewrite itself is applied by VALUE to every bundle that carries that pair,
# because the body is created by the first such bundle and only updated by the rest (see the call site
# in `_send_replay_message`). The position is read from `AZOTH_MOVE_ACTOR_POSITION_FILE` on every send
# so it can be driven mid-session.
````

### rep.py:1026

````text
# WHICH captured record the server drives, as a replay seq. The template supplies the CAPTURED
# POSITION the override anchors on.
#
# THE FIRST ATTEMPT USED A STRUCTURE, and the live run is what said so: record 70 (2 fragments,
# 162 B) moved to the player's position and the player ended up standing ON a HOUSE - the override
# worked, the entity was simply the wrong kind of thing. Measured 2026-10-19.
#
# Record 29 (seq 0xa1) is the candidate that matches a CHARACTER instead: **19 fragments**, 994 B,
# at **5.8 u** from the player in the capture, and it IS in the stream (0xa1 >= the 0x94 floor) so the
# client keeps receiving it. A character carries many components; a structure carries two.
````

### rep.py:1040

````text
# A SECOND entity, CREATED rather than moved (default off).
#
# MEASURED 2026-10-19: the client's record dispatcher creates an entity when the record's handler slot
# is EMPTY and updates it when the slot is present. So a record id the capture never used is a
# CREATION slot, and re-emitting a captured entity record under such an id makes the client build a
# second entity from the same fragments.
#
# `AZOTH_NPC_DUPLICATE=<record_id>` picks the slot. Empty = off. The source record is
# `AZOTH_NPC_SOURCE_SEQ` (default 0xa1 = record 29, a 19-fragment character record 5.8 u from the
# player in the capture), and the position comes from `AZOTH_NPC_POSITION_FILE`.
# `auto` picks the first slot the CLIENT's own table reports free. MEASURED 2026-10-19: ids 1..94 are
# allocated and 95..255 are NULL, so `auto` resolves to 95. A numeric value is honoured only if it is
# genuinely free; an allocated id is refused at load time with a log line instead of being sent as an
# update that the client silently discards (which is what happened with slot 3).
````

### rep.py:1084

````text
# HOW MANY TIMES THE CREATED ENTITY IS SENT (default: forever).
#
# MEASURED 2026-10-19 and the reason this lever exists: the client's slot for the created record CHANGED
# its pointer on every dispatch (1:1 with the dispatch count), while every neighbouring allocated slot
# held one stable pointer across the same samples. So re-sending the full 19-fragment record is not an
# idempotent update here - the client rebuilds. A single send is the one-variable test of whether the
# rebuild is what prevents the body from settling.
````

### rep.py:1092

````text
# THE NEW ACTOR'S IDENTITY (default off). A duplicated record keeps the CAPTURE's actor id, so two
# records declare the same actor and the client either merges them or ignores the second.
# Setting this rewrites the record's slice instance to a NEW actor id and registers that id with
# `ClientAddEntryMsg` before the first record is sent.
#
# MEASURED 2026-10-19: the id is not invented - the record DECLARES it, at payload offset 662 in
# record 29, in the shape `<remoteplayer.dynamicslice GUID><00 00 00 02><16-byte actor id>`. The same
# shape carries the local player's id at offset 29731 of the 48-fragment spawn record, which is the
# independent confirmation that this field is the actor id and not a neighbour.
````

### rep.py:1199

````text
1. **`sim`** - the SIMULATED position. The server computed it from the client's input stream
and validated it, so this is the server deciding where the player is rather than replaying
a captured constant. Falls through to the next mode until the simulator has a value.
2. **`file`** - re-read on EVERY call on purpose: the point is to change the position
mid-session without restarting the world, which is how the earlier experiments measured
"the server decides the position" rather than assuming it. A missing or malformed file
returns None, so the capture's position is used instead of a stale or garbage one.
3. **`x,y`** - a fixed override, for an A/B.
4. empty - leave the capture alone.
"""
if STATE_POSITION == "sim" and SIMULATED_POSITION is not None:
````

### rep.py:1210

````text
# FRAME CONVERSION, and skipping it is a 4.03 u bug.
#
# The simulator's position comes from the channel-1 claim, which is in the WIRE frame. The
# state bundle carries the position in the ACCESSOR frame - proven by the 2026-10-14
# experiment, where writing a value into the spawn record made the client's own accessor
# report exactly that value with 0.0000 u error. The two frames differ by
# `MOVEMENT_FRAME_OFFSET`, measured constant: the spawn record contains
# (9343.6416, 2786.7327) while the channel-1 claim for the same instant is
# (9341.4414, 2790.1104).
#
# So the write path converts wire -> accessor. Without this the server would send a position
# 4.03 u away from the one it believes, every time.
````

### rep.py:1238

````text
Anchored on the measured VALUE rather than on an offset, so it fires only in a bundle that
actually carries the capture's position and cannot corrupt one that does not - which matters
because the position lives in the 48-fragment spawn record, not in the 9-fragment record the
authoritative path recomposes.
````

### rep.py:1243

````text
The replacement is the same width as what it replaces, so the payload length does not change;
the body is still re-encoded through `encode_bundle` rather than patched in place, because a
raw byte write is what produced the measured `ValidationError` when the counter widened.
"""
if CAPTURED_PLAYER_POSITION not in body:
return body, 0
try:
parsed = javelin_bundle.decode_bundle(body)
except javelin_bundle.BundleError:
return body, 0
count = parsed.payload.count(CAPTURED_PLAYER_POSITION)
if not count:
return body, 0
patched = parsed.payload.replace(
CAPTURED_PLAYER_POSITION, struct.pack(">ff", *position)
)
return javelin_bundle.encode_bundle(parsed.replication_seq, patched), count
````

### rep.py:1267

````text
This is the difference between a correction and a re-spawn. The position lives inside the
spawn record, which is the whole area's state (48 fragments); re-sending that record made
the local character invisible in a measured run (2026-10-18). This composes the smallest
message that still carries the pair: record 1, one fragment, the one the client itself says
holds it (`POSITION_FRAGMENT_RANGE`, key 16 type 11) - 451x smaller than the spawn record.
````

### rep.py:1273

````text
Returns ``None`` when the input is not the expected spawn record, so a layout change
degrades to "no correction" instead of sending a body that would fail to parse. The
fragment is re-encoded through the verified parser rather than sliced into a hand-built
body, so the container stays correct by construction.
"""
try:
parsed = javelin_bundle.decode_bundle(spawn_body)
except javelin_bundle.BundleError:
return None
payload = parsed.payload
if len(payload) != SPAWN_RECORD_PAYLOAD_LENGTH:
return None
start, end = POSITION_FRAGMENT_RANGE
if end > len(payload):
return None
raw_fragment = payload[start:end]
try:
key, offset = varint_decode(raw_fragment, 0)
type_index, header_size = varint_decode(raw_fragment, offset)
except Exception:  # noqa: BLE001 - a malformed header means "do not send"
return None
if (key, type_index) != (POSITION_FRAGMENT_KEY, POSITION_FRAGMENT_TYPE):
return None
fragment = javelin_bundle.Fragment(key, type_index, raw_fragment[header_size:])
record = javelin_bundle.Record(1, (fragment,))
return javelin_bundle.compose_bundle(replication_seq, [record])
````

### rep.py:1338

````text
WHY THIS SHAPE. Two measured facts together:
````

### rep.py:1340

````text
* the 7154-byte record-1 bundle (9 fragments) is APPLIED by the client - it is what the
state stream re-sends at 4 Hz and it is what makes the player move and clears the cable;
* a record-1 bundle carrying ONLY the position fragment (1 fragment) is accepted without a
single client error and changes nothing (2026-10-18).
````

### rep.py:1457

````text
# Fill ONLY the redacted UUID of the captured player's own facet record: a
# 16-byte zero span immediately followed by a length-prefixed display name.
# Measured 2026-10-01: that UUID is what the local-player gate compares with
# the character UUID in the client's local option store, and it is the one
# identity the capture redacted for the author's own player. See
# replay_store.fill_local_player_uuid for the evidence.
````

### rep.py:1506

````text
# Keep the file handle open instead of open/write/close per event. The old
# form paid an open+close on a file that reaches ~90 MB, for every single
# event, inside the UDP loop. Measured 2026-10-09: under a client burst of
# 287 records in one second the server stopped logging entirely for 27 s
# (16:57:55 -> 16:58:22), and because the keepalive/heartbeat also run in
# that loop it went silent — the client drops the transport after 10 s of
# silence, which is the `transportError 4` seen at ~35 s after spawn.
````

### rep.py:1531

````text
The envelope sequence and the ACK range fields are 16-bit on the wire while
the server's counters grow without bound, and `int.to_bytes` raises
`OverflowError` for anything above 65535. An unmasked counter therefore
kills the emitter that uses it permanently: measured 2026-10-10, the last
successful `maybe_keepalive` was at 22:10:22Z with seq 65533, and from
22:10:23Z every tick raised `OverflowError: int too big to convert` --
7395 consecutive tick errors over two hours, with no CLOCK_SYNC sent at all
in that window. Wrapping is what the protocol does anyway, so mask here
rather than trusting every caller to have masked first.
"""
return (value & 0xFFFF).to_bytes(2, "big")
````

### rep.py:1597

````text
Wire form: flags 0x21 (RELIABLE|DATA_CHANNEL), channel 0, then
[VLQ32 body-size][88B typed envelope]. The V3 registration parser
REQUIRES the VLQ prefix (2026-09-20 19:35: the un-prefixed form died
with @mm_csdkerr_registration_unmarshal_error before InGame). The
ClientSDK replica reader logs `Failed to unmarshal num_bytes=90` on
this record — cosmetic: the game proceeded to InGame anyway. Both
consumers share ch0 0x21; separating them needs the official channel
layout, which the redacted capture does not preserve."""
if session_token and len(session_token) == 32:
resp = V3RegistrationResponse(session_token=session_token)
else:
resp = V3RegistrationResponse()
body = resp.encode()
rec = MessageRecord(
channel=0,
payload=bytes([len(body)]) + body,  # VLQ32 size (88 < 128 = 1 byte)
sequence=0,
reliable_sequence=0,
reliable=True,
connecting=False,
flags_override=0x21,  # RELIABLE | DATA_CHANNEL
)
return b"\x80\x01" + _u16(seq) + marshal_datagram([rec])
````

### rep.py:1631

````text
`00 01 9d 05` is the typed-stream preamble for type 0x15d, `00 03` is a
constant the capture repeats verbatim, and the trailing 6 bytes are the
monotonic tick in BIG-endian (verified against the capture: consecutive
values differ by ~1e9, i.e. one second in nanoseconds). The client echoes
the whole body back in its pong.
"""
return bytes((0x00, 0x01, 0x9D, 0x05, 0x00, 0x03)) + (
tick & 0xFFFFFFFFFFFF
).to_bytes(6, "big")
````

### rep.py:1689

````text
Default: the actor id (the previous behaviour). With POSITION_REPLY_TARGET set,
that hex blob is used instead, so the reply can be addressed to a target the
client has registered (measured: the capture's input-response blob).
"""
if not POSITION_REPLY_TARGET:
return actor if len(actor) == 16 else None
try:
blob = bytes.fromhex(POSITION_REPLY_TARGET)
except ValueError:
return None
return blob if len(blob) == 16 else None
````

### rep.py:1704

````text
Everything in DEFERRED_RESPONSE_TYPES is a typed `*ClientFacet_*` RMI, and the facet does
not exist until the client is in the world, so it is held and decided later by
`_deferred_decision`. The only immediate drop is the measured absent-facet set, and only
when request gating is off; with gating on it is held too, so every suppression is decided
and logged in one place. Anything not in a table is sent exactly as before.
"""
now: list = []
defer: list = []
drop: list = []
for msg in messages:
if (
REPLAY_DROP_UNRECEIVABLE
and not REPLAY_REQUEST_GATING
and msg.type_id in LEGACY_UNRECEIVABLE_TYPES
):
drop.append(msg)
elif (
(REPLAY_REQUEST_GATING and msg.type_id in ABSENT_FACET_RESPONSES)
or (REPLAY_DEFER_CLIENT_FACETS and msg.type_id in DEFERRED_RESPONSE_TYPES)
):
defer.append(msg)
else:
now.append(msg)
return now, defer, drop
````

### rep.py:1733

````text
Only channel 0 carries the typed stream. Channel 1 is the client's own input stream
(wire 1589) and channel 3 is the Carrier/system channel, which is not Javelin-typed at
all, so counting either as an unanswered request makes the coverage report misleading -
measured 2026-10-14: a raw report listed 13 Carrier transport records among the
'waiting on us' types. The heartbeat and the V3 re-registration ride channel 0 but are
transport/handshake, not requests.
"""
if channel != 0:
return False
return type_id not in (0x15D, 0x13)  # PingMsg, RegistrationRequestV3Msg
````

### rep.py:1787

````text
Rules, in order:
* the response has a known request -> send once the client has sent it, otherwise hold
until the deadline and then drop. This is the "we were answering questions nobody
asked" fix, stated as a rule instead of a guess;
* no known request but the facet is measured ABSENT -> drop, there is no target and the
request cannot arrive;
* otherwise -> send (an unsolicited push whose target exists).
"""
if REPLAY_REQUEST_GATING and msg.type_id in RESPONSE_REQUESTS:
required = RESPONSE_REQUESTS[msg.type_id]
if required:
if any(r in seen_types for r in required):
return "send"
return "drop" if now >= deadline else "hold"
if msg.type_id in ABSENT_FACET_RESPONSES:
return "drop"
elif REPLAY_DROP_UNRECEIVABLE and msg.type_id in LEGACY_UNRECEIVABLE_TYPES:
return "drop"
return "send"
````

### rep.py:1861

````text
Layout, verified on the capture's own 0x1096/0x1097 (`read_type_marker` puts the
target at offset 4 for both): `[00 01][type varint][16-byte target][payload]`.
Returns None when the body does not look like that shape, so a caller can fall back
to sending it untouched instead of corrupting it.
"""
from .javelin import bundle as _bundle
````

### rep.py:1896

````text
Measured over one live session: every non-chunked client->server DATA record on
channels 0 and 1 is `[u32 BE crc32(payload)][u32 BE len(payload)][payload]`, with
`payload = [16-byte target id][00 01][prefix-varint wire type][body]`. 40 279 of
40 279 channel-1 records and 285 of 294 channel-0 records satisfy both fields.
````

### rep.py:2022

````text
- CLOCK_SYNC (sys4): UNRELIABLE, flags 0x20, seq 0, relSeq 0xFFFF
(unreliable records carry the last reliable seq; delivering one
requires relSeq == last received reliable seq, which starts 0xFFFF).
Payload: u32 BE server clock (ms).
- CONNECT_ACK (sys2): RELIABLE, flags 0x21 (RELIABLE|DATA_CHANNEL), NO
MF_CONNECTING (the server is already CONNECTED when it sends), seq 1,
relSeq 0. Payload: the welcome data = the client's version u32 echoed
VERBATIM (DefaultHandshake semantics: OnInitiate writes the version
into the ACK buffer; OnReceiveRequest echoes it back). The client runs
OnReceiveAck on this payload — a datagram-ACK-shaped payload
(`40 0002 0002`) was tried 2026-09-17 and did NOT advance the client,
while the version echo at least made it stop resending and ACK our
datagram (2026-09-16 20:23 session).
- CT_ACKS (sys6): UNRELIABLE piggyback, flags 0x18 (both SEQ fields
omitted — inherited from the previous record on the channel), payload
`40 <last BE> <first BE> 06` (AHF_CONTINUOUS_ACK over the inbound
envelope-seq range we have received). This is the fix that broke the
V3 retry storm in first-light PR #5: without it the client's Carrier
never considers its datagrams delivered and never sends V3.
````

### rep.py:2042

````text
Envelope seq ECHO (first-light "Mixed Nuts" finding 2026-05-04): the
reply datagram carries the CLIENT's inbound envelope seq, not an
independent server counter. Without the echo the client keeps
retransmitting as if our reply never arrived.
````

### rep.py:2047

````text
A RELIABLE record with a mirrored/wrong relSeq (e.g. the client's own
0xFFFF) blocks the client's reliable-delivery queue forever — the
earlier mirror-the-request ACK kept the client in CONNECTING even
though it stopped resending (live capture 2026-09-16 20:23)."""
clock = int(time.time() * 1000) & 0xFFFFFFFF
clock_sync = MessageRecord(
channel=3,
payload=clock.to_bytes(4, "big") + bytes([SystemMessageId.SM_CLOCK_SYNC]),
sequence=0,
reliable_sequence=0xFFFF,
reliable=False,
connecting=False,
flags_override=0x20,  # DATA_CHANNEL only (unreliable, not connecting)
)
ack = MessageRecord(
channel=3,
payload=welcome + bytes([SystemMessageId.SM_CONNECT_ACK]),
sequence=1,
reliable_sequence=0,
reliable=True,
connecting=False,
flags_override=0x21,  # RELIABLE | DATA_CHANNEL
)
piggyback = MessageRecord(
channel=3,
payload=(
bytes([0x40])
+ _u16(ack_last)
+ _u16(ack_first)
+ bytes([SystemMessageId.SM_CT_ACKS])
),
sequence=0,  # inherited (flags 0x18 omits both SEQ fields)
reliable_sequence=0,  # inherited
reliable=False,
connecting=False,
flags_override=0x18,  # SEQUENTIAL_ID | SEQUENTIAL_REL_ID
)
return b"\x80\x01" + _u16(seq) + marshal_datagram(
[clock_sync, ack, piggyback]
)
````

### rep.py:2092

````text
Sliding, not pinned: while the session is younger than ``window`` this is the session's
first sequence (the strongest true claim), and after that it advances so the range never
exceeds ``window``. See ACK_WINDOW for the measured reason a pinned range breaks the
client at 32768.
````

### rep.py:2104

````text
def ct_acks_datagram(seq: int, *, ack_first: int, ack_last: int) -> bytes:
"""Standalone CT_ACKS (sys6) so the client's reliable V3 is marked
delivered. Without this, after the first RegistrationResponse the
client retransmits ch0 1115B for ~10s then
`@mm_csdkerr_disconnect (4)` (Game.log 2026-09-18 20:15:08→18)."""
rec = MessageRecord(
channel=3,
payload=(
bytes([0x40])
+ _u16(ack_last)
+ _u16(ack_first)
+ bytes([SystemMessageId.SM_CT_ACKS])
),
sequence=0,
reliable_sequence=0xFFFF,
reliable=False,
connecting=False,
flags_override=0x20,
)
return b"\x80\x01" + _u16(seq) + marshal_datagram([rec])
````

### rep.py:2197

````text
Envelope type 0x81 is LZ4-compressed (live client, 2026-09-17 21:04:
the first V3 is 269B compressed / 1124B decompressed). Parsing the
compressed body as records produced a stub session token and the
client disconnected.
````

### rep.py:2242

````text
# Live 2026-09-18 19:38: client accepted the FIRST RegistrationResponse
# then streamed ch0 blobs; treating every one as V3 re-emitted ~700
# responses → answer-once was introduced.
#
# UPDATE 2026-09-19 19:26 (InGame era): the ch0 1115B chunked blobs
# DECODED as V3 retry bodies (tagged format, "Javelin" sdk name in the
# payload). After every InGame timeout the client re-registers; we
# silently dropped retries (v3_done=True) so it restarted the whole
# login cycle — the UI "queue 0<->1" loop. Answer every V3-shaped
# record, throttled to 1 per 5s: handshake retries (1/s for 15s) get
# deduplicated, post-InGame re-registrations (90s apart) get answered.
# A record is a V3 registration only if it PARSES as one. The old test was
# `channel == 0 and size > 64`, which also matched the client's ordinary ch0
# game messages. Measured 2026-10-09 on a live session: of 17 ch0 records of
# size 256, exactly 2 parsed as V3 (one per connection) while 15 were game
# data — the same size. The server answered every one of them, so
# `v3-registered` fired ~8 times while the client logged "received
# registration response from REP" only twice, once per real connection.
# Answering a registration the client never sent makes it restart transport
# handling it is already past, and the client showed continuous
# OnLocalNetworkConnectionWarning until the transport dropped at ~35 s.
````

### rep.py:2285

````text
# Post-V3 flight (SelfIdent + LevelInfoChanged) is NOT sent here.
# The client needs time to process the V3 response first. Sending
# post-V3 in the same burst crashes the client (2026-09-17 20:43).
# See PeerSession.maybe_send_post_v3.
# Replica-layer handshake (2026-09-20): stock GridMate §7.3 Greetings
# does NOT apply — Javelin replica messages ride the typed stream, and
# a raw Greetings produced `Failed to unmarshal message` (18:58).
# Kept as a lever only if explicitly requested; default OFF.
````

### rep.py:2302

````text
# ACK data envelopes so reliable V3 retries stop. Do not ACK
# the client's own CT_ACKS/CLOCK_SYNC or we loop (seq 500 in
# 40s, live 2026-09-18 20:20). Empty replies after v3_done
# used to let ClientSDK hit disconnect (4) at 10s.
#
# ack_allowed coalesces these. The 0x40 form already covers a RANGE
# (ack_first..ack_last), so one datagram per window conveys the same
# information as one per inbound datagram. Measured 2026-10-09: the
# uncoalesced 1:1 reply made the server answer 286 datagrams in one
# second for 185 inbound, the client stalled under the flood, stopped
# sending, and its ClientSDK dropped the transport at 10 s of silence
# (`transportError 4`). See ACK_COALESCE_S.
````

### rep.py:2454

````text
# Reliable retransmission (2026-09-19 InGame-era fix): the client
# drops ~40% of the replay burst while loading (decoded CT_ACKS
# bitmaps) and GridMate reliable delivery requires the SENDER to
# resend lost datagrams. Track them until acked.
````

### rep.py:2620

````text
# Envelope 0x81 is LZ4-compressed (handle_app_data decompresses it too).
# The raw body is NOT a record stream, so parsing it directly yielded
# garbage: on 2026-10-11 a compressed client datagram decoded a bogus
# channel 4, raised IndexError inside parse_datagram, and the UDP loop's
# feed-error handler dropped the peer — the client then logged
# `transportError 4`. Decompress before the Carrier parse so the ACK
# decode and the channel-1 capture below see the client's real records.
````

### rep.py:2636

````text
# Full plaintext hex (no truncation): the V3 request (~832B) and
# 0x81 LZ4 bodies (~269B) do not fit in 96 bytes; truncated logs
# made them undecodable (2026-09-17).
````

### rep.py:2670

````text
# The client's channel-1 body carries its actor id at offset 8
# (measured: [hash4][0000][0x6f][16-byte entity UUID]...). Keep it
# so a position reply can address the same actor.
````

### rep.py:2698

````text
# Client already left. A later conn.send() of post-V3 on this
# DTLS session blocked the whole UDP loop (2026-09-18 17:03:23
# last log; 17:08 Play never reached dtls-established).
````

### rep.py:2757

````text
Before this existed, the periodic emitters were called from
on_app_data, which made the server's output rate proportional to the
client's input rate (measured Pearson 0.995) and made the replay stop
when the client went quiet. Reactive work — handshake replies, ACKs,
the V3 answer — stays in on_app_data, because that genuinely is a
response to an inbound datagram.
"""
if self.gone:
return
self.maybe_keepalive(server)
self.maybe_send_post_v3(server)
self.maybe_inject(server)
self.maybe_pump_replay(server)
self.maybe_pump_deferred(server)
self.maybe_heartbeat(server)
self.maybe_activity_stream(server)
self.maybe_state_stream(server)
self.maybe_input_response(server)
self.maybe_channel1_echo(server)
self.maybe_position_reply(server)
self.maybe_npc_duplicate(server)
now_mono = time.monotonic()
if now_mono - self.last_resend_pump >= RESEND_PUMP_MIN_INTERVAL_S:
self.last_resend_pump = now_mono
self.maybe_resend(server)
````

### rep.py:2791

````text
MEASURED 2026-10-19: the client's record dispatcher CREATES when the record's handler slot is
empty and UPDATES when it is present, so the same message is correct for both - the first send
creates and the rest update. No separate handshake is needed for a duplicate.
"""
if not NPC_DUPLICATE_SLOT or self.gone or not self.v3_responded:
return
if self.replay_queue or not self.greetings_after_replay:
return  # the client's object graph is not built yet
if self.npc_body is None:
return
if NPC_MAX_SENDS and self.npc_sent >= NPC_MAX_SENDS:
return
now = time.monotonic()
if now < self.npc_next_at:
return
self.npc_next_at = now + NPC_SEND_PERIOD_S
````

### rep.py:2857

````text
# THE REPLICATION COUNTER MUST ADVANCE, or the client drops the bundle before dispatching it.
#
# MEASURED 2026-10-19, and it is what made the first two attempts invisible: the duplicated body
# keeps the SOURCE record's counter (0x26 = 38) because `duplicate_entity` re-encodes the
# payload but not the prologue. The client's gate (`FUN_14643e7b0`) drops any unreliable
# replication whose seq is not strictly greater than `port[+0x78]`, and on a live session that
# high-water was **1216** - so every NPC bundle was discarded in the gate, never reaching the
# record dispatcher. The probe proved it: 81 distinct record ids arrived at `FUN_141717fc0` and
# **95 was not among them**, while the server logged the send every second.
#
# The state stream already solves exactly this (`with_replication_seq` above the high-water),
# so the NPC shares that counter: one monotone sequence for every bundle the server sends is
# what the client's single high-water tracks.
````

### rep.py:2985

````text
# The bundles that CARRY THE PLAYER'S POSITION, selected by the measured VALUE rather
# than by seq, because they sit BELOW `STATE_STREAM_MIN_SEQ` and so are not in
# `state_stream_all` at all. Their own timer, off unless the period is positive.
````

### rep.py:3000

````text
# The QUEUE is pre-filled ONLY in loop mode. In correction mode it must start EMPTY:
# it is filled by `_queue_movement_correction` with exactly one bundle, on a
# detection. Pre-filling it here was a real defect (2026-10-18): with the period at 0
# the timer never advanced, so a full queue drained at tick rate and the server
# re-sent 4-5 spawn records (46 KB each) per second, which made the local character
# invisible while every protocol counter stayed clean (0 unmarshal, 0 ValidationError,
# 0 transportError). Valid bytes, wrong message, at the wrong rate.
````

### rep.py:3012

````text
# The CORRECTION body. TWO shapes exist and only one is measured to be worth sending:
#
#   * minimal (record 1 + the position fragment only, 101 B): ACCEPTED by the client
#     with 0 errors and NO EFFECT (measured 2026-10-18). The dispatcher FUN_141717fc0
#     branches on a virtual call derived from the record's FIRST fragment, so a record
#     is not an unordered bag and a 1-fragment record does not take the path the spawn
#     record takes.
#   * hybrid (the 7154-byte record-1 bundle the client demonstrably APPLIES at 4 Hz,
#     plus the position fragment: 7256 B, record_id=1, fragment_count=10).
#
# The hybrid is what the correction uses: it keeps the composition the client already
# takes the right path for, and adds the field. The full 46 KB spawn record is never
# sent as a correction - that made the local character invisible (measured).
````

### rep.py:3133

````text
# The counter the client's replication gate compares is the
# record-id varint, not a raw byte. Read it through the
# verified parser so a multi-byte value cannot be misread.
````

### rep.py:3331

````text
# Replay fully streamed. 2026-09-20 19:11 lesson: re-sending
# r2/r4/r5 here DUPLICATES messages the client already has and
# collides out_msg_seq — the client died with
# @mm_csdkerr_registration_unmarshal_error + ValidationError.
# The raw Cmd_Greetings experiment also failed (Failed to
# unmarshal, num_bytes=1/90). Post-replay the server must send
# NEW typed messages (the official capture stops at r176; the
# missing ones are the server's replica updates W-direction
# counterparts). Nothing known to send yet — leave the stream
# quiet and rely on keepalives until that is RE'd.
````

### rep.py:3352

````text
This deliberately does NOT require the replay queue to be empty. The
emitters that keep the client's InGame activity clock alive
(heartbeat, input-response, activity stream) used to wait for the
replay to drain, and measured 2026-10-10 that is fatal: the replay is
~1090 chunks (24 of the captured bodies are 46 KB), so at the
recommended AZOTH_CHUNK_GAP_MS=20 it needs ~22 s, while the client's
watchdog tears the connection down at ~27 s of not receiving an
expected message. In that run the log contained ZERO `heartbeat` and
ZERO `input-response` events for the whole session, the client's
OnLocalNetworkConnectionWarning climbed to 22, and the transport
dropped with `transportError 4` at 00:30:14Z, 27 s after the spawn at
00:29:47Z.
````

### rep.py:3368

````text
REGRESSION, measured 2026-10-10 on a live run (this predicate used to
return `self.greetings_after_replay`, which is NOT "the post-V3 flight
went out"): that flag is only set when the replay queue drains, so the
concurrency fix above was a silent no-op and the failure returned. The
run logged replay-chunk 19:30:40Z..19:31:09Z (29 s), `replay-complete-
quiet` at 19:31:09Z, and the FIRST heartbeat at 19:31:09Z -- i.e. not
one ping for the whole replay window -- while the client's
OnLocalNetworkConnectionWarning burst 1 -> 104 between 19:30:44Z and
19:31:07Z. The honest predicate is `v3_responded`: the V3 registration
has been answered, so the flight is out and the state watchdog is
armed. `greetings_after_replay` keeps its real meaning and is still
used by `maybe_state_stream`, which MUST wait for the drain.
"""
return self.v3_responded
````

### rep.py:3393

````text
* the load gate replaces a fixed grace period with the client's own state, measured
at t+8..14 s rather than 60 s;
* the validator answers "could a player have moved like this" (anti-cheat);
* the tracker answers "does the server agree", comparing the claim with the
position the SERVER wrote — not with the client's accessor, whose 2-4 u difference
is an instrument offset and not a divergence.
````

### rep.py:3403

````text
# THE LIVE POSITION COMES FROM THE MOVEMENT BUFFER, not from the claim. The claim reads the
# spawn ANCHOR, which does not follow the player (measured: it stayed fixed through a 23 u
# walk). The buffer's newest entry does follow, verified 600 of 600 entries landing on the
# client's own accessor trajectory. `read_live_position` returns the anchor when the player is
# idle, so this degrades to the old behaviour rather than to nothing.
````

### rep.py:3437

````text
# THE SERVER'S OWN POSITION. Seeded from the position the server itself decided at
# spawn (the capture's, or an override), so the simulator starts from a value the
# server owns rather than from the client's first claim.
# PREDICTIVE: it derives its own expected position from consecutive server-held
# positions and reports how far the client's claim was from it. That is a prediction the
# server makes on its own, not a restatement of the client's word.
# YAW-AWARE: it predicts from consecutive server-held positions AND expresses the
# resulting velocity in the player's own frame, using the camera yaw the client
# reports in the same input sample (measured 2026-10-18: 1008 displacements classify
# as strafe/back/strafe/forward relative to it, i.e. it is a camera yaw).
# SEEDED IN THE WIRE FRAME, not the accessor's. `CAPTURED_PLAYER_POSITION` is what the
# client's accessor reported at capture time; the wire carries the same point offset by
# `MOVEMENT_FRAME_OFFSET` (measured 2026-10-18: wire = accessor + offset, constant to
# 0.000 u). Seeding with the accessor value while feeding wire values would put a
# permanent 4.03 u inconsistency in the simulator's own state.
````

### rep.py:3460

````text
# The policy turns the simulator's result into a DECISION, and its escalation is what
# gives the server a real lever: past `freeze_after` implausible claims the player state
# stream stops, which was measured to freeze the client's simulation (2026-10-13).
````

### rep.py:3483

````text
# THE TRUTH IS WHAT THE SERVER CURRENTLY HOLDS, and it MOVES. It used to be set once from the
# captured position, which made the tracker compare a live claim against a frozen seed - the
# same class of error as the anchor, one level up. The server's position is authoritative and
# follows the player, so the truth has to be read fresh every sample, in the WIRE frame (the
# same frame as the claim; the captured value is an ACCESSOR value and differs by
# `MOVEMENT_FRAME_OFFSET`, measured constant to 0.000 u).
````

### rep.py:3502

````text
# Logged on CHANGE only: this runs on every sample, and logging each one buried the
# session log during the provocation run (measured: hundreds of identical lines).
````

### rep.py:3681

````text
Deliberately not a stream: `state_stream_position_queue` is a one-shot here, consumed by
the next `maybe_state_stream` tick, and the tracker is rebaselined so the same divergence
is not corrected twice. The per-session cap is the guard that the 2026-10-18 1 Hz attempt
lacked - it sent 93 bundles before anyone noticed.
"""
if not self.state_stream_position:
log_event(
{
"event": "movement-correction-unavailable",
"reason": "no position-bearing bundle armed",
"hint": "set AZOTH_REPLAY_STATE_STREAM_POSITION_PERIOD_S>0 only to ARM; "
"the correction consumes the list as a one-shot",
}
)
return
minimal_body = getattr(self, "state_position_minimal_body", None)
````

### rep.py:3697

````text
# The hybrid body is the one to send: the record the client demonstrably applies, plus the
# position fragment. The minimal body is kept only as the fallback that documents what was
# already measured NOT to work, so a run that silently degrades is visible in the log.
````

### rep.py:3712

````text
# Log ONCE. This path runs on every sample while the divergence persists, so an
# unguarded log wrote hundreds of lines a second during a measured run (2026-10-18)
# and buried the session log it exists to inform.
````

### rep.py:3728

````text
# One send of the HYBRID bundle: the 7154-byte record-1 composition the client applies,
# plus the position fragment. A correction must never re-send the area spawn (48
# fragments), which is what made the character invisible in the measured run, and must not
# send the fragment alone, which is accepted but ignored.
#
# It must be a ReplayMessage, not a SimpleNamespace: `_send_state_bundle` calls
# `dataclasses.replace(msg, body=...)`, and replace() only accepts dataclass instances.
# A namespace raised `TypeError: replace() should be called on dataclass instances`,
# which the UDP loop caught, and the swallowed error then killed the session with a
# client `transportError 4` (measured 2026-10-18).
````

### rep.py:3762

````text
WHY THIS EXISTS: there is no inbound typed-message dispatcher at all, so every request
the client makes is acknowledged at the transport level and then ignored, and nothing
in the logs said so. Measured 2026-10-13: a session's client sent **43 distinct request
types** and the server answered none of them. Logging the first occurrence of each
(channel, type) pair makes that visible in every future session at a cost of at most a
few dozen lines, without flooding the log with the 14k channel-1 input records.
````

### rep.py:3806

````text
The receive half of the contract. Until 2026-10-14 the server had NO inbound typed
dispatcher, so every request was acknowledged at the transport level and then ignored,
with nothing in any log saying so (measured: 19 requests in a short session, 29 in a
richer one).
````

### rep.py:3874

````text
The client asks for contracts 2x in a measured session and the replay answers exactly
once, ever, because it sends each captured body a single time. This answers every time.
The captured body's target was measured to be byte-for-byte the target of the request
that asks for it, so no retargeting is needed; it is asserted rather than assumed, and a
mismatch is logged and left alone instead of being sent to the wrong facet.
"""
if not INBOUND_DISPATCH_ENABLED or self.contracts_response is None:
return
now = time.monotonic()
if now < self.inbound_answer_next_at.get(req.type_id, 0.0):
self.inbound_answers_suppressed += 1
return
body = self.contracts_response.body
sent = body
if req.target is not None:
start = len(body)
try:
_type_id, start = javelin_bundle.read_type_marker(body)
except Exception:
start = -1
if start >= 0 and len(body) >= start + REQUEST_TARGET_PREFIX:
captured = body[start : start + REQUEST_TARGET_PREFIX]
if captured != req.target:
log_event(
{
"event": "inbound-answer-target-mismatch",
"type": hex(self.contracts_response.type_id),
"captured": captured.hex(),
"request": req.target.hex(),
}
)
else:
sent = body
self.inbound_answer_next_at[req.type_id] = now + INBOUND_ANSWER_MIN_INTERVAL_S
self._send_replay_message(server, replace(self.contracts_response, body=sent))
self.inbound_answers_sent += 1
log_event(
{
"event": "inbound-answer",
"request": hex(req.type_id),
"response": hex(self.contracts_response.type_id),
"size": len(sent),
"n": self.inbound_answers_sent,
}
)
````

### rep.py:3925

````text
The replay drains ~8 s AFTER the client reports spawn (measured 2026-10-13), which is
exactly when the client's facets exist; sending these in the pre-spawn burst is what
produced 29 `facet target ID couldn't be found` errors in one millisecond. From then on
each held message is decided by `_deferred_decision`, so a response whose request the
client never sent is dropped instead of aimed at a target that does not exist, and a
response whose request it did send goes out. Request-gated messages wait up to
DEFER_DECISION_TIMEOUT_S for a late request before being given up on.
"""
if not self.deferred_replay or self.gone or not self.v3_responded:
return
if self.replay_queue or not self.greetings_after_replay:
return  # the client's object graph is not built yet
now = time.monotonic()
if self.defer_deadline is None:
self.defer_deadline = now + DEFER_DECISION_TIMEOUT_S
log_event(
{
"event": "replay-defer-start",
"held": len(self.deferred_replay),
"types": sorted({hex(m.type_id) for m in self.deferred_replay}),
"request_gating": REPLAY_REQUEST_GATING,
"deadline_s": DEFER_DECISION_TIMEOUT_S,
}
)
raw_seen = getattr(self, "inbound_types_seen", set())
seen = {t for (_channel, t) in raw_seen}
held: list = []
for msg in self.deferred_replay:
verdict = _deferred_decision(msg, seen, now=now, deadline=self.defer_deadline)
if verdict == "hold":
held.append(msg)
continue
if verdict == "drop":
required = RESPONSE_REQUESTS.get(msg.type_id, ())
self.deferred_replay_dropped += 1
log_event(
{
"event": "replay-response-suppressed",
"seq": hex(msg.seq),
"type": hex(msg.type_id),
"name": DEFERRED_RESPONSE_TYPES.get(msg.type_id, "?"),
"required_requests": [hex(r) for r in required],
"reason": "request-not-seen" if required else "facet-absent",
"n": self.deferred_replay_dropped,
}
)
continue
self._send_replay_message(server, msg)
self.deferred_replay_sent += 1
log_event(
{
"event": "replay-deferred-sent",
"seq": hex(msg.seq),
"type": hex(msg.type_id),
"name": DEFERRED_RESPONSE_TYPES.get(msg.type_id, "?"),
"n": self.deferred_replay_sent,
}
)
self.deferred_replay = held
if not held:
self._log_request_coverage(raw_seen)
````

### rep.py:4047

````text
# capture's R-direction pings arrive in order and the client
# advances its state on them; flags 0x20 made the client drop
# every post-replay heartbeat silently, 2026-09-30).
````

### rep.py:4109

````text
WHY THIS IS THE DEFAULT AND WHY IT MATTERS (measured 2026-10-13). The real server
never stopped sending type-0x08 state; our replay stops at seq 0xb0. Two symptoms
followed from that, and both are fixed by this method:
````

### rep.py:4113

````text
* MOVEMENT: the client only simulates the local player while it is receiving the
player's OWN state. With the stream off, the position sits at the historical
constant (9343.6416, 2786.7327, 87.538) and W does nothing; with it on, W/S/A/D
move the player in the correct directions.
* THE RED HUD CABLE: the icon is a client-side age of the ALC local client's
+0xAA8 stamp. The player's own state refreshes that stamp; nothing else we send
does (measured: the 0x1096/0x1097 input response is delivered 828 times with the
stamp frozen).
````

### rep.py:4146

````text
# The POSITION-bearing bundles. TWO modes, and the difference matters:
#
#   * LOOP (STATE_STREAM_POSITION_PERIOD_S > 0): refill and send forever. This is the
#     2026-10-18 1 Hz attempt. It fights the client's prediction and re-processes the
#     whole spawn record, so it is off by default and kept only for measurement.
#   * ONE-SHOT (correction): the queue is filled by `_queue_movement_correction` with
#     exactly one bundle and is NOT refilled here. A one-shot must never turn into a
#     loop by accident, which is what `STATE_STREAM_POSITION_PERIOD_S > 0` guards.
````

### rep.py:4163

````text
# Two rates, because the two kinds of state matter differently (measured):
# the LOCAL PLAYER's own record has to keep the ALC stamp younger than the
# cable's amber threshold (~2 s), while the rest of the world state only has
# to keep flowing at roughly the rate the real server used.
# THE CORRECTION LEVER. Measured 2026-10-13: with the local player's state stream off, the
# client's position is frozen and W does nothing. So withholding it IS the server's strongest
# available response to a client that keeps claiming impossible movement.
````

### rep.py:4205

````text
# Continue the counter above the client's high-water, or the bundle
# is dropped by the replication gate as already seen.
#
# This MUST re-encode the field as a varint instead of overwriting
# one raw byte. The counter is a prefix varint, so a value that
# needs two bytes (0x80 and up) would otherwise shift the whole
# fragment list and the client reports
# `Failed to unmarshal ... ValidationError`. That is exactly the
# failure DECOMP-BACKLOG section 12.3 measured and blamed on "any
# write to body[4]": the old code wrote `self.state_stream_seq &
# 0xFF`, and STATE_STREAM_SEQ_FLOOR defaulted to 0x80, whose high
# bit turns a one-byte varint into a two-byte one.
````

### rep.py:4267

````text
# THE POSITION OVERRIDE, on the position-bearing bundles.
#
# This is what turns "the server decided the starting point" into "the server decides
# where the player is". `apply_position_override` anchors on the measured CAPTURE value,
# so it fires only in a body that actually carries the position and cannot corrupt one
# that does not. The replacement is the same width as what it replaces, so the payload
# length does not change and the body is still re-encoded through the verified parser.
#
# `state_position_spec()` is called per send on purpose: with AZOTH_STATE_POSITION=file
# the position can be changed MID-SESSION, which is the only way to prove that authority
# holds over time rather than only at spawn. The written value is logged on TRANSITION so
# the log shows when the server moved the player instead of 20 identical lines a second.
````

### rep.py:4323

````text
# MEASURED 2026-10-14, and it is the difference between the heartbeat and this: the
# heartbeat is a TRANSPORT ping and must not wait for the replay (the client's watchdog
# tears the connection down after ~27 s without one), but this is a CLIENT-FACET RMI
# and the facet does not exist until the client is in the world. Sharing one predicate
# sent the first input-response 1 s BEFORE `player spawn succeeds`, which is exactly the
# two `TimeComponentClientFacet` dispatch failures a clean session still logged. The
# replay drains ~8 s after spawn at the default pacing, so waiting for it is the
# measured proxy for "the client's object graph is up".
````

### rep.py:4339

````text
# Address the reply from the client's OWN request when it has told us (measured: its
# 0x1098 carries the TimeComponent client facet's local id). That beats both the captured
# id and the file lever a Frida probe has to publish, because it is per-session and comes
# from the authority on the question. The env/file lever remains the fallback.
````

### rep.py:4376

````text
`[u32 BE crc32][u32 BE len][16-byte target][00 01][type][payload]` on channel 1
with flags 0x20 - the exact shape every client channel-1 record uses (measured
9997/9997 in one session). The captured body is `[00 01][type][target][payload]`,
so the type and payload are lifted out of it and re-framed with the target in
front. Returns False (so the caller can fall back) if the body does not parse.
"""
try:
wire_type, offset = javelin_bundle.read_type_marker(msg.body)
except Exception:
return False
if len(msg.body) < offset + 16:
return False
tgt = target if target is not None else msg.body[offset : offset + 16]
payload = msg.body[offset + 16 :]
inner = wrap_reply("client", tgt, wire_type, payload)
seq = self.out_msg_seq
self.out_msg_seq = (seq + 1) & 0xFFFF
rel = self.out_rel_seq
self.out_rel_seq = (rel + 1) & 0xFFFF
rec = MessageRecord(
channel=INPUT_RESPONSE_CHANNEL,
payload=inner,
sequence=seq,
reliable_sequence=rel,
reliable=False,
connecting=False,
flags_override=0x20,  # unreliable + DATA_CHANNEL, the client's own form
)
self._send_datagram(server, [rec])
self.input_response_sent += 1
return True
````

### rep.py:4562

````text
``flags`` overrides the default (0x21 single / 0x25 chunked). It exists because the
Carrier record's FLAG BYTE selects which gate the client runs, and the two gates are
not equivalent (decompiled FUN_14643e7b0, 2026-10-18):
````

### rep.py:4579

````text
# 2026-09-30: the duplicate LevelInfo (type 0x663) at replay seq 0x4d
# fires a SECOND LevelInfoChanged ~15 s after the first; from then on
# the message port reports clientContext == nullptr on EVERY bundle
# (no Cleanup() in the log — the duplicate swaps/replaces the context
# the port reads). Suppress the duplicate; the first (seq 0x10) stays.
# Allowlist env override for A/B: AZOTH_REPLAY_SEND_DUP_LEVELINFO=1.
````

### rep.py:4591

````text
# POSITION OVERRIDE (see STATE_POSITION). Anchored on the measured capture value, so it
# fires only in the bundle that actually carries the position - the 48-fragment spawn
# record - and leaves every other body, including the 9-fragment record the authoritative
# path recomposes, untouched. Logged with the replacement count so an A/B can tell the
# override ran rather than inferring it from the client's behaviour.
````

### rep.py:4611

````text
# THE SERVER-OWNED ENTITY, BY VALUE. Measured 2026-10-19: one entity's position is carried by
# TWO records - record 68 (replay seq 0x7a) CREATES it and carries the pair at payload offsets
# 159/227, and record 70 (seq 0xb0) UPDATES it at offsets 6/74. The creation record is BELOW
# the stream floor, so the replay sends it once; patching only the update record therefore
# moved an entity that had already been created at the capture's position, which is exactly
# what the first attempt did and why nothing appeared.
#
# Anchoring on the VALUE covers both records with one rule and cannot touch a body that does
# not carry this entity's position.
````

### rep.py:4645

````text
# MOVE A CAPTURED ACTOR (see MOVE_ACTOR_SEQ). This is the re-scope of the entity work: the
# bodies that render are the capture's own, and their position is a big-endian f32 pair inside
# a bundle the stream already re-sends, so moving one needs no new entity, no Transform and no
# registration - unlike creating one, which four independent measurements say is unreachable.
#
# APPLIED BY VALUE ON EVERY BUNDLE, NOT ONLY ON `MOVE_ACTOR_SEQ`'s OWN SENDS. Measured
# 2026-10-20, and it is the same defect the structure experiment already paid for: an entity is
# CREATED by the first bundle that carries it and only UPDATED by the rest, and the component
# maps are first-write-wins, so patching only the stream's copy leaves the body at the
# capture's position. The replay sends the first copy (seqs 0x2..0xb0, patched here too) and,
# for record 29, a sibling creation bundle exists as well - `0x77` carries the same pair at
# payload 238 while only `0xa1` is in the stream. Anchoring on the captured VALUE covers the
# creation bundle, the update bundle and the replay in one rule, and cannot touch a body that
# does not carry this actor's position. `MOVE_ACTOR_SEQ` is therefore only what RESOLVES the
# anchor, not what selects the sends.
````

### rep.py:4726

````text
# One chunk per datagram (the 2026-09-19 proven form: replay
# completed to rem=0 with NO BAD_PACKETS). The 4KB bundling
# experiment (2026-09-20) triggered client reason BAD_PACKETS
# (SM_DISCONNECT payload 0203) right after r37 — bundling several
# MF_CHUNKS records of one message per datagram breaks the
# receiver's reassembly. Loss is handled by maybe_resend instead.
````

### rep.py:4798

````text
# Reliable records ride this datagram: keep it for retransmission
# until the client's CT_ACKS bitmap covers it (GridMate WriteAckData).
#
# track_reliable=False is for records that carry a reliable WIRE flag
# but must not be retransmitted: periodic ones that supersede
# themselves. The post-replay 0x15d heartbeat is exactly that — it
# must stay flags 0x21 (flags 0x20 made the client drop it silently,
# 2026-09-30) but the client never ACKs it, so tracking it meant every
# heartbeat was retried to the 6-try cap. Measured 2026-10-09 over a
# 23-minute session: 1106 heartbeats produced 5437 resends — 46% of
# all outbound datagrams — and the resent 13-byte ch0 records were the
# single largest traffic class (5435). Losing one heartbeat is
# harmless because the next tick replaces it a second later.
````

### rep.py:4822

````text
2026-10-02 REVERTED: an earlier change also read p[3:5] as an ack
of OUR envelope seq. That is correct ONLY for the 0x40 continuous
form (where the elif below already covers it) and CORRUPT for the
0x8n bitmap forms (p[3:] is the bitmap): bogus seqs got marked
acked and maybe_resend suppressed legitimate retransmissions.
Live effect: a possession run came up with the manager context
setter never called (mgrSet 0 vs 2 in session 232). The resend
storm is benign in-flight retransmission, not a decode bug."""
for rec in recs:
if not rec.is_system or rec.system_msg_id != SystemMessageId.SM_CT_ACKS:
continue
p = rec.payload
if len(p) < 3:
continue
flags = p[0]
last = int.from_bytes(p[1:3], "big")
self.acked_seqs.add(last)
if flags & 0x80:
n = min(flags & 0x7F, len(p) - 3)
bitmap = p[3 : 3 + n]
for b in range(n):
for i in range(8):
if bitmap[b] & (1 << i):
seq = last - 1 - (b * 8 + i)
if seq >= 0:
self.acked_seqs.add(seq)
elif flags & 0x40 and len(p) >= 5:
first = int.from_bytes(p[3:5], "big")
for s in range(first, last + 1):
self.acked_seqs.add(s)
````

### rep.py:4939

````text
def maybe_keepalive(self, server) -> None:
"""CLOCK_SYNC ~1/s after V3 so ClientSDK does not disconnect (4)
at 10s of server silence (Game.log 2026-09-18 20:15:08→18)."""
if self.gone or not self.v3_responded:
return
now = time.monotonic()
if self.last_keepalive and now - self.last_keepalive < 1.0:
return
self.last_keepalive = now
pkt = clock_sync_datagram(self.next_out_seq)
self.next_out_seq += 1
log_event({"event": "keepalive", "seq": self.next_out_seq - 1})
self.send(server, pkt)
````

### rep.py:4956

````text
Same-burst as V3 crashes the client (2026-09-17 20:43). Waiting
for V3 *silence* never fires: after accept the client streams
ch0 1115B/161B blobs for the whole 2 min timeout (Game.log
2026-09-18 19:38:18→19:40:18, 700 bogus v3-registered). Tick
this from the UDP recv timeout as well as on_app_data.
"""
````

### rep.py:4962

````text
# Hypothesized SelfIdent+LIC (0x91/0x17 + 0x86/0x14) AV'd the
# client at NewWorld+0x6b6f1be (FUN_146b6f190: vtable+0x30
# returned NULL → `mov r15,[rax]`). Dump
# CrashDumps\NewWorld.exe.3664.dmp 2026-09-18 21:58:36.
# Do not emit until a captured body exists (first-light caveat).
````

### rep.py:5076

````text
# Experimental levers. Logged so an A/B run can be attributed
# from the log alone: on 2026-10-11 a run set
# AZOTH_REPLAY_START_MOVEMENT=1 but the config event did not
# record it, and the missing `start-movement` event could not be
# told apart from "the env never reached the world process".
````

### rep.py:5148

````text
# Windows: a sendto() to a client that already closed is answered
# with ICMP port-unreachable; the NEXT recvfrom() then raises
# WSAECONNRESET (10054) and we used to treat that as fatal —
# the whole REP process exited (2026-09-18 16:37:19), so the
# next Play sat in WaitingForREPConnection for 15s and popped
# Errors::connection_rep_registration_timeout.
````

### rep.py:5182

````text
# Log the traceback, not just the message. A tick error that
# repeats every second is invisible without it: 7395
# consecutive `OverflowError: int too big to convert` lines
# (2026-10-10) named no function, so the keepalive being dead
# for two hours looked like nothing at all in the log.
````

### rep.py:5225

````text
# A fresh ClientHello from a peer we already hold a session for:
# the client reused its source port after a previous session
# ended. Feeding the new handshake into the old DTLS state
# machine leaves it stuck — observed live 2026-09-27: the client
# retried its ClientHello 12 times from 127.0.0.1:27000, the
# server never replied and logged NO error, and the client gave
# up with `@mm_csdkerr_connection_failed` after 15 s in
# WaitingForREPConnection. That is the whole "flaky REP" story:
# the second and later world attempts in a session reuse a port
# the server still had a dead session for. Drop and rebuild.
````

### rep.py:5253

````text
# Log the TRACEBACK, not just the message. Measured 2026-10-11:
# a live session died with `transportError: 4` on the client and a
# bare `feed-error: IndexError: list index out of range` here, with
# no way to tell which parse step raised — the same blindness that
# kept the 16-bit overflow hidden for two hours (see the tick-error
# note). The loop must survive the error, so the exception is still
# swallowed; it just has to be identifiable next time.
#
# `traceback` is imported at module scope (line 36) and MUST NOT be imported
# here: a local import makes `traceback` a local name for the WHOLE function,
# so the other handler in this function (the tick-error one) raised
# `UnboundLocalError: cannot access local variable 'traceback'` before it could
# log anything - and that killed the world server outright (measured
# 2026-10-18: three consecutive sessions failed to reach the world because the
# process died at this exact line).
````
