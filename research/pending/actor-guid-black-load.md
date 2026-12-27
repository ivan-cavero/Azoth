---
id: pending-actor-guid-black-load
title: Find why one actor GUID leaves the client on a black screen
area: identity
priority: normal
state: done
blocked_by:
system:
sources: [docs/archive/logs/status.md:45, research/docs/state-application.md:87, run-20261227-actor-guid, run-20261227-actor-guid-parity]
---

Finished when changing one byte at a time shows which byte causes it.

## Notes

- With ffeeddccbbaa99887766554433221100 the client stops after InGame with no GDERenderManager Init. Working GUIDs have byte 8 in 0x80..0xbf; this one has 0x77. The byte test is pending. State when collected: STATUS says the cause is not isolated and the byte test is pending. (`docs/archive/logs/status.md:45`)
- Actor ffeeddccbbaa99887766554433221100 leaves the client in a black load after InGame. Run a one-byte A/B on byte 8 (variant 0x80..0xbf) and on the last byte 00. State when collected: The section says cause not isolated and the one-byte test is pending. (`research/docs/state-application.md:87`)

- 2026-12-27 ([run](../runs/run-20261227-actor-guid.md)): both bad GUIDs (ffeed... and 1b2c...f90a)
  are odd in byte 0; all 19 known good GUIDs (incl. 12 retail actors) are even. 1b2c matches good
  V1 on version 7/variant 10, matches good V4 on last byte 0x0a, and has byte 8 0x93 inside the old
  working range 0x80..0xbf; byte 8 0x77 was not the rule over the full set. Server validation and
  generated-GUID fix implemented and unit-tested; the exact client check is not decompiled and no
  live one-byte test (1a2c... for 1b2c) was run, so pending stays open for the client cause/live bit test.


## Closed

- 2026-12-27 ([live parity run](../runs/run-20261227-actor-guid-parity.md)): changing only the lowest bit of the first byte flips loading: even 1a2c3d4e5f60718293a4b5c6d7e8f90a entered and 0111.../0b1b... (odd) stalled 120 s; new even 2e11... entered. Three odd/even twins and one new even matched the parity rule 4/4. ffeeddcc... (0xff, odd) is consistent with the earlier black load. The separator is confirmed; WHY the client rejects an odd first byte remains unknown (not decompiled).
