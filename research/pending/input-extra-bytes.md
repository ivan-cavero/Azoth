---
id: pending-input-extra-bytes
title: Explain the 15 bytes added to the input when a panel opens
area: reverse
priority: normal
state: done
blocked_by:
system:
sources: [docs/archive/logs/interaction-contract.md:65, research/findings/2026-10-26-channel1-body-shape-tracks-ui.md, research/findings/2026-10-26-field-offset-trap.md]
---

Finished when the writer has been read, and the bytes have a meaning.

## Notes

- L3 next blocker: explain the 15 bytes inserted before the 0x635 position marker when inventory or skills opens (283 to 298 B, marker 91 to 94), on build 30fe6461. State when collected: meanings.md:2942 still lists the meaning of the 15 inserted bytes as unknown. (`docs/archive/logs/interaction-contract.md:65`)
- Open question from `finding-2026-10-26-channel1-body-shape-tracks-ui`: What the 15 inserted bytes mean.
- Open question from `finding-2026-10-26-channel1-body-shape-tracks-ui`: What the width and semantics of the repeated `0x04`/`0x00` field are (one byte of a bitfield, or an enum).
- Open question from `finding-2026-10-26-channel1-body-shape-tracks-ui`: What the other nine differing offsets are.
- Open question from `finding-2026-10-26-field-offset-trap`: Where a `q`/`tab` distinction is encoded, if anywhere: in the 15-byte UI block or in the record encoding.

## Closed

- 2026-12-24: they are members of each frame that its option bits turn on, read from the writer
  `0x142a26340` (`finding-2026-12-24-input-frames-carry-the-actions`). Their names are not known.
