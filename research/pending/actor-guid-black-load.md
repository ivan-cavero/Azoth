---
id: pending-actor-guid-black-load
title: Find why one actor GUID leaves the client on a black screen
area: identity
priority: normal
state: open
blocked_by:
system:
sources: [docs/archive/logs/status.md:45, research/docs/state-application.md:87]
---

Finished when changing one byte at a time shows which byte causes it.

## Notes

- With ffeeddccbbaa99887766554433221100 the client stops after InGame with no GDERenderManager Init. Working GUIDs have byte 8 in 0x80..0xbf; this one has 0x77. The byte test is pending. State when collected: STATUS says the cause is not isolated and the byte test is pending. (`docs/archive/logs/status.md:45`)
- Actor ffeeddccbbaa99887766554433221100 leaves the client in a black load after InGame. Run a one-byte A/B on byte 8 (variant 0x80..0xbf) and on the last byte 00. State when collected: The section says cause not isolated and the one-byte test is pending. (`research/docs/state-application.md:87`)
