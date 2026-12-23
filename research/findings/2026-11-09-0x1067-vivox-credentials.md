---
id: finding-2026-11-09-0x1067-vivox-credentials
date: 2026-11-09
title: `0x1067` carries three Vivox strings and one bool byte, with the realm third
status: current
replaced_by:
evidence: [decompile, capture, static-data]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x1067]
functions: [0x1402b0720, 0x140876f20, 0x143f2be50, 0x143f2be80, 0x143f67570]
cards: []
runs: []
source: research/atlas/meanings.md:3515-3556
---

## `0x1067` hands the client its Vivox credentials, and the field order was wrong (2026-11-09)

`VoiceChatComponentClientFacet_OnVoiceChatServiceRegistered`. The body is 82 bytes:
the shared head, then **three** prefix-counted ASCII strings, then **one byte**.
Codec pair from object vtable `0x1482e38e0` (name accessor `FUN_143f2c280`,
writer `FUN_143f2be50`, reader `FUN_143f2be80`). Client build `30fe6461...`;
record `0x65_T0x1067_R.bin`.

| # | offset | value | what it is |
| --- | --- | --- | --- |
| 1 | `0x10` | `https://nwxp.www.vivox.com/api2/` | Vivox API server |
| 2 | `0x31` | `amazon9050-ne83` | login token |
| 3 | `0x41` | `@nwxp.vivox.com` | **realm** |
| 4 | `0x51` | `00` | one bool byte |

`16 + (1+32) + (1+15) + (1+15) + 1 = 82`, which is the whole body and leaves
nothing over. These are plain ASCII, so unlike an `Opaque` run they can be
asserted as *values* in the test, not merely as widths.

**The correction.** A reading in circulation had this as `api-server`,
`achannel` (the realm string), `send-uri` (the empty value). Two things wrong:

- `@nwxp.vivox.com` is the **realm**, and it is the **third** string. The reader
  calls `FUN_140876f20` three times - from object `+0x78`, then `+0x50`, then
  `+0x28` - and the writer independently routes the `+0x28` member to the third
  stack block via `FUN_1402b0720`. Both sides agree the realm is last.
- The trailing empty value is **not a string at all**. The reader's fourth step
  is a single raw byte (`object +0x20` tested against zero, written through the
  stream raw slot `+0x40`) and the writer passes the same byte as the fifth
  argument to `FUN_143f67570`. There are three string calls, not four.

**Where the names come from.** `research/docs/CLIENT_CONTRACT.md` already
documents the live wording: `Login .amazon9050-ne28.<characterId>+B.` and
`SIP sip:confctl-d-amazon9050-ne28.<grid>@nwxp0euc1.vivox.com`. The captured
token's `amazon9050-` prefix and the realm's `@<domain>` role both line up with
that, which is the second signal for both names. The captured token lacks the
character id the live form appends, so the card says *token*, not *login string*.

**Named only as far as measured.** `service_flag` is `layout-only`: one byte, value
`0`, and the reader hands it to a state setter. Calling it "voice enabled" would
be a guess wearing a name, so the card does not.
