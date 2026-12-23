---
id: finding-2026-12-19-channel-1-movement-read-only
date: 2026-12-19
title: The channel-1 movement block is measured and read-only while the 1.460 delta frames stay opaque
status: current
replaced_by:
evidence: [capture, live, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: []
cards: [msg.action-list-receive-input-from-client]
runs: [session-20261018T0924Z-desync-verified]
source: research/atlas/meanings.md:3330-3427
---

## The channel-1 movement block is read-only measured, while the delta frames stay opaque (2026-12-19)

This updates the container-only state above. Two body regions are now named; the five-record
1.460 delta container and its frames stay as described above.

**Container (measured).** Every channel-1 record carries
`[u32 BE crc32][u32 BE len][16-byte target][00 01][prefix-varint type][body]`: `len` bounds
everything after the eight-byte header exactly, `crc32` is zlib/IEEE CRC-32 over it, `target`
is the local actor GUID (`1a954abc4b3185bfbe37c3d8592618e0` in the lab fixtures and the run-F
heads), the type varint is two bytes `b5 18` = 1589 = `0x635`, and the body starts at payload
offset 28. The new read-only Rust parser validates all four fields fail-closed before reading
the body.

**Movement block (measured on the 2026-10-14/18 lab captures and on the full 1.460
python-stream payloads; the four field meanings are measured, while a live 1.460 moving capture
and application remain partial).** The body is variable-length, so the block is located by the
unique f32 BE marker `0.05` (`3d 4c cc cd`), not by a fixed offset: measured at body offset 91
in the dominant 311-byte payload and 93 in a 313-byte payload, and 0 of 213,202 lab records
carried more than one marker. In the same installed 1.460 build
(`30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`),
`.azoth/logs/runs/run-20261203-python-raw/python-stream.jsonl` holds 2,069 channel-1 `0x635`
records: 337 markerless pre-load, 1,732 single-marker, 0 with more than one marker. Four
big-endian f32 follow: `+4` camera yaw in radians (measured from +Y; forward is
`(-sin(yaw), cos(yaw))`), `+8` camera pitch in radians (recorded, not used for planar movement),
`+12` world x, `+16` world y. The real `LOADED_311` fixture carries yaw -2.9299 rad (-167.87
deg) at +4 and pitch -0.0122 rad (-0.70 deg) at +8; `services/world/tests/test_alc.py` and
`alc.py::MovementState.camera_yaw/camera_pitch` pin that order (the 2026-10-18
`the_movement_block_is_pitch_yaw_x_y_20261018` prose that labels +4 pitch/+8 yaw contradicted
its own measured ranges and the fixture; corrected 2026-12-19 in
`research/atlas/client-functions.json`). The named fields end at `marker + 20`. Bytes
`marker + 20..+28` are an unnamed variable trailer, **not two measured-zero f32**: the 1.460
payloads carry values such as `2bc1030000000101`, `2c1c030000000101` and
`2bd3030000000101`. `MOVEMENT_BLOCK_SIZE = 28` is kept only as the conservative cut bound
matching `alc.py` (a body cut at 20..27 still fails closed as `TruncatedMovementBlock`); only
the four floats at +4/+8/+12/+16 are named or exposed. A body with no marker is the idle/pre-load
form and yields no movement sample.

**Buffer (measured, 20 Hz, newest first).** Starting at `marker + 12` are `(x, y)` pairs: the
first is the newest sample or the spawn anchor; up to five entries total (newest plus up to four
older) are found by scanning `[prev + 50, prev + 128)` bytes for a finite plausible pair
(`0 <= coord <= 65536`) within 20 wire units of the previous entry. The 1.460 python-stream
measured strides span 51..122 bytes (dominant 80..88): e.g. payload 488 B/body 460/marker 112
has samples at body offsets 124, 205, 285, 365, 445 (strides 81/80/80/80), and payload 521
B/body 493/marker 117 has samples at 129, 217, 304, 391, 478 (strides 88/87/87/87); a few 421-428
B records reach 115-122. The earlier `[prev + 50, prev + 80)` window missed those moving
samples. Equal consecutive pairs are accepted: the stationary 351/353 B forms at marker 91
repeat the same `(x, y)` pair in up to five frames at 51..53-byte strides, so `samples > 1` is
not motion. Each further entry is `[f32 BE x][f32 BE y]` followed by a variable delta trailer,
not a fixed 63..64-byte stride. The loaded 1.460 form is one anchor entry: payload 311 B, body
283, marker 91 (1,424 of 2,069 records; newest 9341.410/2783.580, yaw -0.7456, pitch -0.2923);
the moving surface ranges 353..556 B; the 400-556 B range includes bodies with 3, 4 or 5
samples (e.g. 488 B and 521 B carry five; other 407/410/421/428/449/454 B forms carry three or
four), and the 351/353 B forms carry five identical samples at the anchor (51-53 B strides). The
2026-10-18 accessor validation (600/600
entries within 0.5 u over 120 messages during a 23 u walk) measured the 1.400-era capture, and
`wire = accessor + (-2.2002, +3.3777)` is partial for 1.460 until re-polled; the server stays
in the wire frame. Note: `services/world/src/azoth_world/javelin/alc.py` is the frozen reference
and still scans `[prev + 50, prev + 80)` and comments marker+20/+24 as zero f32;
`everfall-wire` is the updated measurement and `services/world` is not edited here.

**1.460 run F, F1b and the remaining partial edge.** Installed build
`30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`, evidence
`.azoth/logs/runs/run-20261219-journal-F/netd.log`: 7,197 channel-1 records (7,193 flags 0x20,
4 flags 0x08), payload lengths 94..154 B only: 94 (148), 109 (1), 119 (1), 121 (7019), 124 (1),
139 (1), 154 (26); only 16-byte heads were kept per record. Run F1b
(`.azoth/logs/runs/run-20261219-f1b-movement/`) shows 119/121 B payloads with bodies 91/93 and
markers 63/65, one sample each, with `malformed=0`; the earlier statement that "the 121 B body
is assumed no-marker" is withdrawn: both 119 and 121 B carry a marker and one anchor sample.
`everfall_wire::parse_action_list_input` is read-only: it validates the container, returns the
movement block/buffer when present with the widened `[cursor + 50, cursor + 128)` window, and
keeps the rest of the body opaque with id `msg.action-list-receive-input-from-client.body`; it
emits nothing and changes no authoritative behaviour. F1c in `everfall-netd` adds first-time
payload hex per `(payload_len, marker_offset, samples)` shape (1024-byte bound, at most 128
shapes with an omitted counter) and `EVERFALL_INPUT_VERBOSE=1` per-record short lines; its
`InputState` moving compares the current position with ~20 records earlier (~1 s at 20 Hz),
enters after 3 consecutive windows with net displacement >= 3.0 u, exits after 10 low-net
records (~0.5 s) at <= 1.5 u, resets on a >20 u teleport, and is not driven by `samples > 1`;
no live run was made for F1c (run A1 below is the later live verbose run). The delta frames
above stay opaque, so this card remains `candidate` / `layout`.

**1.460 run A1, 2026-12-19.** Evidence `.azoth/logs/runs/run-20261219-f1e-variants/`: installed
build `30fe6461...`, private DTLS-patched copy `97f17df3...` (not stock), `everfall-netd` SHA-256
`26D857C6CB797B8A0897AB529C7B9FCBFF0E6E66F2C4B33D3391CDCEA40DE445` with args
`9000 1a954abc4b3185bfbe37c3d8592618e0` (no catalog) and `EVERFALL_INPUT_VERBOSE=1`, in a clean
environment (BG3 closed, foreground `New World`, no XInput contamination). With the four record-1
stream variants `0x98/0x9a/0x9c/0x9e` rotating at 4 Hz, channel-1 `0x635` settles at rest on the
loaded form **311 B** (`body=283`, `marker=91`, `samples=1`, x=9341.4336 y=2790.1025) at
20:47:48.056Z, ~11.6 s after InGame, without input. A clean 4.5 s W hold (20:48:58.7–20:49:03.2)
yields moving forms **401–409 B** (`body=373..381`, `marker=101`, `samples=5`, 94 verbose
`moving` lines, 0 malformed; first `len=409 body=381 marker=101 samples=5 x=9343.0186 y=2786.8442`
at 20:48:59.488Z), braking **351/341 B** (`marker=91`, `samples=5/4`), and post-W idle
`len=351 body=323 marker=91 samples=5`; position moves from `(9341.4336, 2790.1025)` to
`(9351.5010, 2769.4297)`, **22.9939 u** net. This confirms that the widened `[cursor + 50, cursor + 128)`
window and the measured strides read the live 1.460 moving frames, and it withdraws the pending
"400+ B moving payload under W" gap. Still partial: a live F1c full 121 B body hex, the 1.460
accessor/frame-offset check, and the delta reference baseline; server-side position authority is
not yet validated.
