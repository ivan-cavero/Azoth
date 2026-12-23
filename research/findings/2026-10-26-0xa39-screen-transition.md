---
id: finding-2026-10-26-0xa39-screen-transition
date: 2026-10-26
title: `0xa39` is the screen-transition message, and its 20-byte body ends in a screen id
status: current
replaced_by:
evidence: [capture, static-data, inference]
builds: []
wires: [0xa39]
functions: []
cards: [msg.objectives-notify-open-ui-screen]
runs: []
source: research/atlas/meanings.md:2203-2244
---

### `0xa39` is the screen-transition message, and it carries the screen id

`ObjectivesComponentServerFacet_NotifyOpenUiScreen` fired 20 times across the panel plan and
its distribution tracks the panel, not the key. Decoded to the byte — 48-byte payload,
container `[crc32][u32 0x28][16-byte player UUID]`, then `00 01` + `b9 28` (prefix varint
`0xa39`), then a 20-byte body:

```
body[0:8]   = 18 0f 8d 4e 57 36 97 c6    constant across every record
body[8:16]  = the first 8 bytes of the player UUID, REVERSED
body[16:20] = a screen id
```

The chronological sequence is the contract, and it is self-consistent:

| Time | Screen id | Window | Reading |
| --- | --- | --- | --- |
| 21:15:33 | `93adaabb` | idle-before | the screen the player was already on |
| 21:15:38 | `a1126b78` | map-close | **HUD** |
| 21:15:41 | `002f27e8` | journal-open | |
| 21:15:41 | `6cb0696c` ×2 | journal-open | journal is two screens (map + list) |
| 21:15:45 | `a1126b78` | journal-open | back to HUD |
| 21:15:49 | `1fe4393e` | social-open | |
| 21:15:53 | `a1126b78` | social-open | HUD |
| 21:15:57 | `75407dab` | guild-open | |
| 21:16:01 | `a1126b78` | guild-close | HUD |
| 21:16:04 | `6282c070` | guild-close | |
| 21:16:05 | `6282c070` | seasons-open | season rewards |
| 21:16:08 | `a1126b78` | seasons-open | HUD |
| 21:16:12 | `ea562b4e` | token-open | |
| 21:16:16 | `a1126b78` | token-open | HUD |
| 21:16:35 | `278d2a6b` | emote-open | |
| 21:16:39 | `a1126b78` | emote-open | HUD |

`a1126b78` is the HUD: it appears after **every** dismissal, 8 times. Each panel transition
is a pair — a panel id, then the HUD id. The ids are not CRC32 or FNV-1a of any panel name
tried (32 names × 3 hashes × 6 affixes): they are runtime screen-class identifiers, so
**measured** for the values and **unknown** for how the client derives them.

The map, warboard, raid and equipment-set windows produced **no** `0xa39` at all, which
matches the earlier result: those panels are local.
