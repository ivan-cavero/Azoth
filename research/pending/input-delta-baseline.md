---
id: pending-input-delta-baseline
title: Decode the full 0x635 input and not only its movement block
area: protocol
priority: later
state: done
blocked_by:
system:
sources: [research/findings/2026-10-26-field-names-not-encodings.md, research/findings/2026-11-09-0x635-delta-input-container.md, research/findings/2026-12-19-channel-1-movement-read-only.md, research/findings/2026-12-26-delta-frame-fields-camera-only]
---

Finished when the baseline of the delta frames is read and a live body decodes without opaque bytes.

## Notes

- Open question from `finding-2026-10-26-field-names-not-encodings`: Whether the 41-byte stride holds for a second body size is unproven.
- Open question from `finding-2026-10-26-field-names-not-encodings`: Whether the 283-byte body carries movement state or the jump did not register cannot be separated by this corpus.
- Open question from `finding-2026-10-26-field-names-not-encodings`: What the 257 constant offsets in 0x635 mean (tags, reserved bytes, or unchanged values) needs a one-thing-at-a-time session.
- Open question from `finding-2026-10-26-field-names-not-encodings`: The rich grown 0x635 form's extraction path remains unexercised.
- Open question from `finding-2026-11-09-0x635-delta-input-container`: The reference baseline the delta frames are taken against remains unread, so the server cannot decode client input.
- Open question from `finding-2026-11-09-0x635-delta-input-container`: The application evidence for this input is stated as unknown.
- Open question from `finding-2026-12-19-channel-1-movement-read-only`: A live F1c full 121 B body hex is still missing.
- Open question from `finding-2026-12-19-channel-1-movement-read-only`: The 1.460 accessor/frame-offset check remains partial.
- Open question from `finding-2026-12-19-channel-1-movement-read-only`: The delta reference baseline remains unread.

## Closed

- 2026-12-24: each frame is a delta against the previous one in the same message, and the first against zero.
  1992 of 1992 live payloads are read to the end
  (`finding-2026-12-24-input-frames-carry-the-actions`). The head keeps members without a name.

- 2026-12-26, `finding-2026-12-26-delta-frame-fields-camera-only`: the reference baseline is now measured as the default 0x490 element from 0x142a1e3a0 for the first (newest) frame and the previous element in the list for later frames (writer 0x142a26320 / reader 0x142a26d30, frame prefix 3-byte mask + u16 BE id). All 119 payloads in `run-20261224-camera-position` parse with no remainder (109 marker bodies, 575 frames); observed fields are decoded in the finding. Still unexercised: non-empty 0x110, 0x140, 0x28, 0x380, vectors 0x400/0x420/0x440, 0x100 and 0x470/0x474/0x478 state; the card stays candidate.
