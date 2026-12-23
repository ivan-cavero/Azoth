---
id: finding-2026-10-25-coatlicue-client-messages
date: 2026-10-25
title: CoatlicueClientMessages resolved; two replay types are CalendarConnected and TimingConfigurationConnected
status: current
replaced_by:
evidence: [decompile, static-data]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: [0x146437730, 0x146437b30, 0x1469a5fa0, 0x1469a6050]
cards: []
runs: []
source: research/atlas/meanings.md:1605-1631
---

### `CoatlicueClientMessages`, fully resolved

| Member | Wire | Index |
| --- | --- | --- |
| `CalendarConnectedMsg` | **`0x40a`** | 1034 |
| `CoatlicueTimingConfigurationConnectedMsg` | **`0x1be`** | 446 |
| `DistributionManagerConnectedMsg` | `0x2b9` | 697 |
| `MessageReceiptMsg` | `0x40b` | 1035 |
| `State` | `0x2bd` | 701 |
| `TerrainGlobalManagerConnectedMsg` | `0x2ae` | 686 |
| `TractGlobalManagerConnectedMsg` | `0x288` | 648 |
| `WorldQueryConnectedMsg` | `0x44` | 68 |

Two independent routes agree. The registration walk above gives this table, and
the seven non-`State` GUIDs sit contiguously in `.rdata` at `0x84fc998..0x84fca88`
in exactly this member order, immediately after the `CoatlicueClientMessages::State`
descriptor. Spot-checked by hand: the `CalendarConnectedMsg` wrapper `0x1469a5fa0`
calls `0x146437730`, whose `lea r11,[0x1484fd998]` at `0x1464377e1` is the
`979e13fb-…` string; the `CoatlicueTimingConfigurationConnectedMsg` wrapper
`0x1469a6050` calls `0x146437b30`, whose `lea r11,[0x1484fd9c0]` at `0x146437be1`
is the next string, `1e718638-…`.

So the two unnamed types the replay carries at seq `0x04` and `0x05` are
`CalendarConnectedMsg` and `CoatlicueTimingConfigurationConnectedMsg`. Both are
76 bytes and both are server→client, which fits two "connected" notices arriving
right after the registration response.
