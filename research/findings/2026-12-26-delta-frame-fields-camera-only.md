---
id: finding-2026-12-26-delta-frame-fields-camera-only
date: 2026-12-26
title: The 0x635 delta frames decode to camera fields and input words; the 0x490 frame carries no literal feet or boom distance in the logged samples
status: current
replaced_by:
evidence: [decompile, capture, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033, 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x635]
functions: [0x142a26320, 0x142a26d30, 0x142a29250, 0x142a19110, 0x1408779b0, 0x142a29020, 0x142a28f30, 0x142a24660, 0x142a1e3a0]
cards: [msg.action-list-receive-input-from-client]
runs: [run-20261224-camera-position]
source: run-20261224-camera-position
---

## What was measured

Static: stock NewWorld.exe `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033` (SHA-256 rechecked 2026-12-26) was decompiled with Zword. No live probe was run; capture replay uses the private client `97f17df3...` log.

The 0x635 frame list is the message's state block (0x142a29020, 30 bytes in all 119 payloads) followed by a one-byte frame count at body offset 0x2e and N delta elements. The writer is `0x142a26320` (RUNTIME_FUNCTION entry; chained fragments run to 0x142a26d2f) and the reader is `0x142a26d30`. Element size is 0x490. The first element is serialized against the default element built by `0x142a1e3a0`; every later element is serialized against the preceding element in the list. Each element starts with a 3-byte presence mask (little-endian bits, written at the end by seeking back), then an unconditional u16 BE frame id at element 0x0a, then only the fields whose mask bit is set, in this order:

- bit0: element 0x00 u64 flags, prefix-varint (sub_140877c30);
- bit1: 0x08 u8; bit2: 0x0c u8/bool; bit3: 0x28 u8;
- bit4: 0x2c f32 quantized to u16 BE over [0, 10] (g_147f41134 = 10, 65535 levels);
- always: subobject at 0x30 (0x142a29250): one-byte count; pairs of its u32 words packed into one 64-bit varint (an odd last word as a u32 varint), then four u8 axes. Each axis is `trunc(clamp((x + 1) * 128, 0, 255))` from element 0xa8/0xac/0xb8/0xbc (constants -1, 128, 255); 0x80 means zero;
- bit5: 0xc0 raw f32 = 0.05 marker;
- bit6: 0xd0 quaternion (16 B) reduced by sub_1408779b0 to two raw f32, yaw then pitch (8 B);
- bit7: 0xe0 subobject (0x142a19110): x f32, y f32, then height quantized to u16 over [-100, 1000] (height = value/65535*1100 - 100), 10 B;
- always: subobject at 0x110 (0x144165d30): a single 0x03 byte when empty, otherwise 18 B;
- bit8: 0x140 subobject (0x1435e7850), variable.

After those come flags-controlled fields and three vector counts; none of the three vectors was non-empty in any of the 119 payloads (0x400, 0x420, 0x440). In every loaded newest frame flags bit18 writes one byte (element 0x35c) and mask bit11 writes one byte (element 0x470). No mask bit8 (0x140), no element 0x28, no 0x380, no 0x474 and no 0x100-vector write was present.

## Sample replay (measured)

All 119 payload hex records in `.azoth/logs/runs/run-20261224-camera-position/world.log` parse with no remainder: 55 from peer 127.0.0.1:27000 and 64 from peer 127.0.0.1:27001; 109 carry the 0x3d4ccccd marker and 10 are pre-load bodies. 575 elements total (109 loaded bodies with 5 frames; ten pre-load bodies with 1..5). Decoded newest x, y, yaw and pitch match the verbose line at the same timestamp in all 109 marker payloads (maximum difference < 2e-4). The existing parser's "newest-first buffer" samples are not a separate field: they are the x/y of each following frame's 0xe0 position. Example len=353 peer 27000: frame x offsets 103, 155, 206, 259, 310 (strides 52/51/53/51), exactly the five frames.

Contrast per peer:

- Peer 27000, the seven stationary camera rows (06:35:49..06:36:33; feet constant (9350.1836, 2773.2563, 87.5899)): only yaw/pitch, x/y and the height u16 move with the camera; the fixed fields are flags 0x020404f0, 0x08=15, 0x0c=1, 0x2c=167 (0.02548), axes [128,128,128,128], element 0x35c=1, 0x470=1. The 19 u32 action words toggle bits such as 128/512/2048. There is no field equal to the feet and no field carrying the 3.0/0.5/1.66 camera offset.
- Peer 27001, walking (06:33:13 onward): x/y move; 0x2c takes values 254..335 (about 0.039..0.051); the 19 action words gain values such as 8192 and 2; the rest is identical. Still no feet field.
- Across all 119 payloads: the 0x110 subobject is empty (0x03) in every frame; the three vectors are empty in every frame; the axes are [128,128,128,128] in every frame; the newest frame has 19 action words.

## Inferred and limits

- The 19 u32 words at element 0x30 are inferred to be input action words (their values are action-like bits and change with held keys), not named here.
- The serializer defines more fields (non-empty 0x110, 0x140, 0x28, 0x380, vectors and 0x470/0x474/0x478 fields); these were default or never set in the 119 payloads. A feet position or boom distance in one of those untouched fields, or in a state not captured, is not ruled out.
- No wall, aiming, crouch, mount or inventory capture exists; no live probe was run.

## Server consequence

`0x635` is C2S, client-owned, roughly 20 Hz and fire-and-forget. In every observed state the newest frame carries the camera position at element 0xe0 and the quaternion-derived camera yaw/pitch at 0xd0; it carries no literal feet position and no boom distance. The existing "movement buffer" is the frame history of those camera positions, not a second input track. A correct server must keep feet invariant while the camera moves and must not take the camera as the feet; with a wall or inventory open it currently has no measured value to replace `CameraToFeet`. The next experiment is a per-peer wall/inventory capture that logs the same frames and checks whether non-empty 0x110/0x140 or other masks appear; the regression remains a stationary player with the camera against a wall and the inventory open, server feet within 0.1 u of the client's `0x140c9d600` reading. Blocks `pending-camera-distance` and advances `pending-input-delta-baseline`.
