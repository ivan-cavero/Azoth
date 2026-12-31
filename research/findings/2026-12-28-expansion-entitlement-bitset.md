---
id: finding-2026-12-28-expansion-entitlement-bitset
date: 2026-12-28
title: Entitlement bytes are a bitset over EntitlementIndex; bit 1484 is Rise of the Angry Earth and every client receives it
status: current
replaced_by:
evidence: [static-data, capture, decompile]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: [0x14616d7b0, 0x1474c3db0]
cards: [codec.entitlement-entitlements, codec.entitlement-entry, codec.entitlement-replicated-state]
runs: []
source: datasheet extraction with everfall-pak, wiring fixture cross-check, and Zword strings/decompile on stock 30fe6461, 2026-12-28
---

## Question

Does the 1.460 client need the Steam Rise of the Angry Earth DLC, and how does every
player on Everfall get the expansion entitlement without changing the client?

## Result

**Measured:**

- `javelindata_expansions.datasheet` (SharedDataStrm-part7.pak) has two rows: `None`
  and `Expansion2023`, whose `EntitlementId` is
  `Ent_Xpack_RiseOfTheAngryEarth_Owner` (MaxDisplayLevel 70, MaxEquipGS 800,
  MaxTradeskillLevel 250).
- `javelindata_entitlements.datasheet` gives that UniqueTagID
  `EntitlementIndex` 1484, IsEnabled true. The 3,342 rows go up to index 3539.
- The 423-byte `entitlements` member of state fragment type 3133 is a little-endian
  bitset indexed by `EntitlementIndex`: byte `i/8`, mask `1 << (i & 7)`; bit `i`
  set means the account holds EntitlementIndex `i`. 423 bytes = 3384 bits.
  - The fixture `research/fixtures/wire/state-fragment-3133.hex` has 638 set bits;
    all 638 map to a row of `javelindata_entitlements` within 0..3383. Example rows:
    bit 4 VenetianArmor, bit 5 VenetianSword, bit 90 Marks of Fortune, bits
    223..227 preorder entries.
  - Bit 1484 (`Ent_Xpack_RiseOfTheAngryEarth_Owner`) is 1; every neighbor from 1478
    to 1490 is 0. Rows 1485..1490 are store emotes/mount attachments.
  - 156 table rows have index 3384..3539, past this 423-byte run; why is not known.
- All four captured record-1 state bundles `0x98`, `0x9a`, `0x9c` and `0x9e`
  carry the identical fragment 3133: 423 bytes, 638 bits set, bit 1484 = 1 and
  `entitlementsReceived` = 1. The server decodes and re-emits them for every
  session, so every client entering Everfall already receives the expansion bit
  whatever its own Steam account owns. The entitlement bytes are still captured
  replay, not server-authored.
- The gateway HTTP mock for `/players/{persona}/games/new-world/platforms/steam/entitlements`
  answers only one `lineItems` entry, BaseGame `STEAM_APP_ID.1063730`. The client
  parses that response (`lineItems` reader 0x1474c3db0, partial decompile); which
  client screen reads HTTP entitlements rather than the 3133 bitset is not known.
- `Ent_Xpack_RiseOfTheAngryEarth_Owner` is referenced by the data-definition
  function 0x14616d7b0 at 0x146180e20; no separate Steam check is needed on our
  server. For context, the Steam DLC app id is 2487480 and the expansion became
  free in the base game on 2025-10-13 (official news; not measured here).

**What the server must do:**

- To give every player the DLC, keep bit 1484 of the 3133 `entitlements` bitset
  set and `entitlementsReceived` = 1. The captured state already does this. When
  the server authors its own entitlement state instead of replaying the capture,
  write that bit explicitly (and the 423-byte size).
- No client patch, extra DLC install or Steam DLC ownership is needed on a player
  whose 1.460 install has the content paks.
- If the store or character UI later depends on the HTTP entitlements list, decide
  whether the gateway should add the expansion line item; its official shape was
  not captured.

## Not tested

Not checked live with a DLC-less Steam account while another agent held two live
clients; no mount or expansion zone was exercised; which client UI feature reads
bit 1484 (versus the HTTP lineItems) was not proven.
