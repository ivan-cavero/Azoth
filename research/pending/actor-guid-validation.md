---
id: pending-actor-guid-validation
title: Reject actor GUIDs that the client cannot load
area: server-core
priority: normal
state: done
blocked_by:
system:
sources: [docs/archive/logs/status.md:45, research/docs/state-application.md:87, run-20261227-actor-guid, run-20261227-actor-guid-parity, run-20261227-actor-guid-review]
---

Finished when `everfall-worldd` refuses a bad GUID at start, with a test.

## Notes

- Reject or warn on GUIDs outside the observed working form (byte 8 in 0x80..0xbf, last byte not 00) once the byte test confirms it. State when collected: STATUS says validation is not implemented; it depends on the pending byte test. (`docs/archive/logs/status.md:45`)
- Working GUIDs so far have byte 8 in 0x80..0xbf. The caution is documented but not enforced in the config parser. State when collected: Stated as not implemented; it should wait for the one-byte test that identifies the real rule. (`research/docs/state-application.md:87`)

## Closed

- 2026-12-27 ([run](../runs/run-20261227-actor-guid.md)): done in worktree
  `actor-guid` (uncommitted): one property separates all 19 known good (7 local/captured +
  12 retail captures) from both known bad GUIDs: first byte even (bit 0 clear). Version/variant,
  byte 8, last byte, sign bits, marker bytes, truncation, spawn 43-chunk shape and varint lengths
  do not separate. worldd now rejects configured/CLI odd or zero first-byte GUIDs with a clear
  error naming the odd first byte, and generates unique even nonzero random GUIDs with no list.
  Tests added for all hypothesis values and errors; workspace tests, fmt and clippy green.

## Live proof and commit (2026-12-27)

- [Live parity run](../runs/run-20261227-actor-guid-parity.md): changing only the low bit of the first byte flipped the client result 4/4: even 1a2c... entered in 40.4 s and 2e11... entered in 40.7 s; odd 0111... and 0b1b... stalled 120 s at WaitingForPlayerSpawn. Six generated actors with no actor list (A, B and four sims) all entered, unique and even/nonzero. WHY the client rejects the odd bit is still not decompiled.
- Published in server commit 3cad62f5 (origin/main): configured odd or all-zero GUIDs are refused at startup; generated GUIDs are OpenSSL-random, even first byte, nonzero, checked against configured/live/shown actors; session limit default 50 (EVERFALL_MAX_SESSIONS).
