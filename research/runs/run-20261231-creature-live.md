---
id: run-20261231-creature-live
date: 2026-12-31
title: Server-owned test creature stands, walks its route, resets and rejoins for two live clients
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 1218657f549a1affc1a58ec5ef5397769b8eed65ec59893c11485541e6d2fd4c
folder: .azoth/logs/runs/run-20261231-creature-live
findings: [finding-2026-12-31-test-creature-zone]
---

## Question

Do two clients agree on one server-owned `Test Creature` in the spawn zone: first standing still,
then moving; does leaving and re-entering its area keep one identity per observer; can it be reset
without damage?

## Setup

- Debug `everfall-worldd.exe` (`1218657f...`) from the changes adding `TestCreature` in
  `everfall-sim`, the worldd adapter, zone visibility, tick advance and `creature reset` control;
  debug `efm` with `efm creature reset`.
- Kit copy `.azoth/logs/runs/run-20261231-creature-live/`; services started with the wardrobe,
  A and B entered the world as Azoth_Dev / Azoth_Dev_2; both near spawn. Identity jump checks
  logged extra bodies (the creature is also seen as an actor) but the owner/watcher link still
  showed the same positions and was not needed for this test.
- `scenes/creature-route/A.json` and `B.json`: parallel 12 s `input-timeline` probes; at
  ~2 s `efm creature reset` was called (reset at wall ms 1798750340956). World log saved as
  `world-1798763598982.log`.

## Result

- Both probes saw the route body on both clients; the route body in client memory was a single
  actor per observer (A pointer `0x2078f9bf9c0`, B pointer `0x2087db149c0`, client-local).
- Relative to reset, both saw it at `9343.59,2789.29,z 87.46` at +0.3, +0.8, ..., +2.8 s
  (standing); then moving through `9344.5,2789.3` (+3.8 s), `9345.2,2789.4` (+4.3 s),
  `9346.0,2789.4` (+4.8 s), `9346.8,2789.5` (+5.3 s), reaching `9347.49,2789.49,z 87.55`
  at +5.8 s; it stood there until ~+7.3 s and returned to the origin at +9.8 s and stood.
  A and B positions agreed within ~0.1 m at the sampled moments (e.g. +3.8 s A 9344.48 vs B
  9344.51; +4.8 s 9345.99 vs 9346.11; +9.8 s 9343.60 vs 9343.59).
- Before reset both probes saw the creature around `9344.6-9344.9` (mid-route); reset moved it
  back to `9343.59` on both, keeping the same body pointer and no leave/enter.
- `efm creature reset` printed `{"result":"Test creature reset"}`; the world log had
  `test-creature reset`.
- Both peers got `remote-actor enter` for `actor=54455354435245415455524530303031 name=Test Creature`
  (peer 127.0.0.1:27001 and :27002 after re-entry; earlier peers 27000/27001).
- A walked forward twice 4.5 s to `9353.79,2766.32` (25.1 u from centre): world log
  `remote-actor leave ... (peer 127.0.0.1:27001)`. A walked back to `9338.1,2798.3` (10.4 u):
  `remote-actor rejoin ... (peer 127.0.0.1:27001)` and `remote-actor enter ... x=9347.349
  y=2789.493 z=87.562 name=Test Creature` with the same actor GUID.
- Both clients moved to the menu once during the long pause; both re-entered and were used again
  for the leave/rejoin test. Clients and services were closed after the run.

## Not tested

- The real creature model/slice; this uses the remote-player slice, so the body looks humanoid.
- Damage, death, respawn, loot and AI; reset is before any damage system.
- Another zone, or a moving creature while an observer enters/exits at the same moment.
- Full-size pictures; this run used probes and the world log, not a visual judgment of the body.
