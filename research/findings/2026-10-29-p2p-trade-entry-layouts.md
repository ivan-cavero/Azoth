---
id: finding-2026-10-29-p2p-trade-entry-layouts
date: 2026-10-29
title: P2P-trade requests `0x7a`, `0x106a` and `0x1ef` have static layouts with no live record yet
status: current
replaced_by:
evidence: [decompile]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x7a, 0x1ef, 0x106a]
functions: [0x14259f180, 0x142e915a0, 0x1440aaac0]
cards: []
runs: []
source: research/atlas/meanings.md:2467-2478
---

### The field layouts of the P2P-trade entry points (`0x7a`, `0x106a`, `0x1ef`), decoded statically

Decoded 2026-10-29 **fresh** on build `30fe6461...` with the same method. `P2PTrade` is genuinely request/response (9 server replies); these three are requests whose fields are named positionally only. Writer and reader agree; **no live record**, so each row stays `partial`. Evidence: `.azoth/logs/run-20261029-trade-msg/trade-field-layouts.md`.

| wire | message | writer / reader | body |
| --- | --- | --- | --- |
| `0x7a` | `P2PTradeComponentServerFacet_UpdateOfferedCoin` | `FUN_142e915a0` / `FUN_1440aaac0` | **24 B**: head + one `u64` BE (`+0x20`, asserted `<= 1e9`) |
| `0x106a` | `P2PTradeComponentServerFacet_LockInOffer` | `0x14259f170` / `0x14259f180` | head-only **16 B** |
| `0x1ef` | `P2PTradeComponentServerFacet_ConfirmTrade` | `0x14259f170` / `0x14259f180` | head-only **16 B** |

**What the server must do:** read the head (and the offered-coin `u64` for `0x7a`), update the trade offer / lock in / confirm, then reply with the trade snapshot; a wrong length desynchronizes the stream. Client build `30fe6461...`.
