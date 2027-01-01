---
id: pending-zone-test-mob
title: Place a repeatable test creature in one zone before combat
area: world-content
priority: normal
state: done
blocked_by:
system:
sources: [user request 2026-12-26]
---

Finished when two clients agree on one server-owned creature, first standing still and then moving; leaving and
re-entering its area keeps one identity per observer, and it can be reset without damage.
This comes before hits. Death and respawn stay in [mobs](mobs.md).

- 2026-12-31 done live ([run](../runs/run-20261231-creature-live.md), [finding](../findings/2026-12-31-test-creature-zone.md)):
  one fixed server-owned `Test Creature` (actor `TESTCREATURE0001`) in the spawn zone (radius
  20 u), standing 3 s then walking the measured open route 9343.6,2789.3 <-> 9347.5,2789.5 at
  1.5 m/s, with a 1.5 s stand at each end; both clients agree within ~0.1 m, leave/re-enter keeps
  the same actor, and `efm creature reset` puts it back at the origin without damage. The body
  is now the real turkey slice (`AC1BA460-B4D7-53A3-AD65-2CA0CDE85624`), visible on both clients
  and moving with its ALC state ([run](../runs/run-20270101-turkey-test9.md)); damage and respawn
  are still open.

- 2026-12-26: type-10 `GdeMetadataReplicatedState` (38 B) is the same shape for all 13
  actor-declaring records in the 79 official bundles: `00 0A 01 03`,
  `A660EEEB-EBC7-5CB7-BE6B-AB11EB831731`, `00 00 00 02`, actor id. No second slice
  GUID differs there; extra type-10-shaped GUID hits are unvalidated candidates (not
  proven fragments/slices). Meaning of `01 03`/`00 00 00 02`, slice selection and a
  creature candidate remain unknown; see
  findings/2026-12-26-gde-metadata-replicated-state.md. Item stays open.


## Closed

- 2026-12-31: fixed server-owned Test Creature in the spawn zone; two clients agree, leave/re-enter
  keeps the same actor GUID, `efm creature reset` resets it without damage ([run](../runs/run-20261231-creature-live.md)).
  Body is a remote-player-slice placeholder; real creature slice/model and combat remain open.
- 2027-01-01: real turkey body is live in the test creature ([run](../runs/run-20270101-turkey-test9.md), [finding](../findings/2027-01-01-mob-body-slice-and-state.md)); custom creature slices use their own component keys, with ALC remapped to turkey key 2. Damage and respawn remain in [mobs](mobs.md).
