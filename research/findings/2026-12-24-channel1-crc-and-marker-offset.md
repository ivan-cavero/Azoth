---
id: finding-2026-12-24-channel1-crc-and-marker-offset
date: 2026-12-24
title: Every 1.460 channel-1 input record passed the length and CRC check, with the 0.05 marker at body offset 91 in the dominant form
status: current
replaced_by:
evidence: [capture]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x635]
functions: []
cards: [msg.action-list-receive-input-from-client]
runs: []
source: scripts/wire/logwire.py
---

## The channel-1 client container (2026-12-24)

The deleted `scripts/wire/logwire.py` docstring recorded the 1.460 re-confirmation of
the client channel-1 container:

- Over a 1.460 session, 229,304 of 229,304 channel-1 records passed both the length
  and the CRC check.
- Each is `[u32 BE crc32][u32 BE len][16-byte target][00 01][prefix-varint type][body]`
  (the same shape measured in `docs/archive/1.400/JAVELIN-PROTOCOL.md` section 1f).
- The position is located by the 0.05 f32 BE marker `3d 4c cc cd` and read at
  `marker + 12` as two big-endian f32, because the movement block's body offset is not
  stable: it was 103 on 1.400 and 91 on 1.460 for the dominant form. A fixed offset
  would silently read the wrong field.

The decoding now lives in `reverse/everfall-re`'s `export::corpus` and in
`everfall_wire::parse_action_list_input`; the deleted file was removed after its
export users were ported.
