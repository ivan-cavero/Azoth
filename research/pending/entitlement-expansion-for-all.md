---
id: pending-entitlement-expansion-for-all
title: Keep the expansion entitlement for every player when entitlement state is authored
area: seasons-store
priority: normal
state: open
blocked_by:
system: seasons-store
sources: [finding-2026-12-28-expansion-entitlement-bitset]
---

The captured 3133 entitlement state already sets bit 1484
(`Ent_Xpack_RiseOfTheAngryEarth_Owner`, Rise of the Angry Earth) and all four
record-1 state variants carry it, so every player has the DLC now. When the server
stops replaying the captured entitlement bytes, author bit 1484 and
`entitlementsReceived` = 1 in its own 423-byte 3133 bitset. Also decide whether
the gateway `/entitlements` HTTP mock should return an expansion line item: the
client parses `lineItems` (0x1474c3db0) but the official DLC item shape is not
captured. Finished when own entitlement state keeps bit 1484 and a DLC-less 1.460
account enters with the expansion active.
