---
id: pending-efm-routes-and-meeting
title: Send test clients to a place with efm, without hitting walls or houses
area: client-manager
priority: next
state: open
blocked_by:
system:
sources: [user request 2026-12-28, run-20261228-movement-live]
---

Finished when one `efm` command takes two clients from any point of the town to a named test place, leaves
each in the other's view, and says plainly when it could not, five times out of five, with no agent
choosing keys or reading pictures to steer.

## Why

- User request, 2026-12-28, while watching a live test: tests are slow because the agent does not know where
  structures and collisions are. It walks into a house by mistake and works out each turn by hand.
- Measured in `run-20261228-movement-live`: both tries at the wall scene missed the wall.
- Today `efm` has `key`, `look` and `button`. Every kit rebuilds movement from timed keys and mouse counts.

## What the user asked for

- Tell both clients to meet at given map coordinates, and have them walk there without getting stuck.
- Put both in each other's view: the server knows where each one is and where they look.
- Have one client follow the other.
- Places known by name for tests, such as the ramp to the right of the door.

## Steps, smallest first

1. **Go to a point.** Walk in a closed loop: read the place and the camera, turn, walk, correct, stop. Give up with
   a clear reason when the player stops advancing. No timed blind keys.
2. **Known routes and places.** Build them from places where recorded players really walked, so they are known to be
   free. Name a few: flat ground, entrance ramp, a real wall, stairs.
3. **Meet, face and follow.** On top of 1: distance and angle between both clients, checked from both sides.
4. **Test scenes** say "at the ramp, 3 m apart, facing" and no longer carry their own steering.
5. **Free path finding** only if 2 is not enough. It needs collision or navigation data of the structures. Our terrain
   data has the ground and no buildings; whether the game files hold usable navigation data is not known.

The user also wants, 2026-12-28: places and routes in the game's own coordinates, and to know where there is collision
and where there is not. The same data would help the server: it does not know walls, and in `run-20261228-final-live`
(scene `wall`) others saw a player up to 2.55 m from their true place beside one. Find out which game files hold the
collision of structures, for one town first, before choosing how to use it in `efm` and in the server.

To check first: whether the server can place a player at a point on request. It would replace most walking in
tests, but not in tests of walking itself, and must never be reachable by a normal client.

## Progress (2026-12-30)

- Added `efm places` (tracked `platform/client-manager/places.json`: spawn, ramp, wall),
  `efm ensure CLIENT...` (start if needed, retry `login_timeout`, reuse in-world),
  `efm go CLIENT X Y [--tol] [--timeout]` (closed-loop place/yaw, short W steps, screen
  summaries from `capture::preview`, jump/detour/backtrack fallbacks),
  `efm face CLIENT OTHER|X Y`, `efm meet A B --at PLACE|X,Y [--distance] [--tol] [--timeout]`,
  and `efm place CLIENT X Y` over the local world control channel.
- Server logs `movement-place` (actual body feet, height, look, moving) when it changes and
  every 1.5 s while standing; `efm players` and `progress` prefer it over the input camera
  approximation. Local control gained generation-conditional `place`.
- Live smoke ([run](../runs/run-20261230-arsenal-smoke.md)): ensure entered both in 58/54 s
  (sequential), go moved 1.5–1.8 m in 1.2 s, face aligned in 0.2 s, meet 3 m around
  (9344, 2785) in 2.8 s with both `sees=1`. `place` changed the server body, but the owner's
  next input frame put it back 26 ms later: use it for observers only for now, or resolve a
  sticky placement.
- Left: wall/ramp/house and recovery exercises; parallel `meet`; persistent owner place or
  a client-side move; scenario runner and reusable recordings (next phase).

## Progress (2026-12-30, scenario runner)

- Added `efm run NAME [--out DIR]`, `efm scenarios`, tracked `platform/client-manager/scenarios/`
  JSON, reusable actions (wait, key, look, face, go, button, click, move, wheel, dodge, wear,
  picture), optional input-timeline recording and `pair::verdict`, auto identity heuristic and
  result/actions JSON. `efm ensure` now runs clients in parallel threads (launch lock still
  serializes launches).
- Live `efm run wall` ([run](../runs/run-20261230-scenario-wall6.md)): reached the recorded wall in
  3.4 s and wrote recording + verdict; verdict FAIL with 0.94 m height gap at rest at the wall.
  Auto identity median off 0.21 m; not jump-verified. Earlier `go` slid along the wall; progress
  now requires getting closer to the target, but the return from the wall still timed out.
- First scenario `scenarios/wall.json` is tracked and runnable; `ramp` and multi-action weapon
  scenarios still to add.

## Progress (2026-12-30, jump identity and wall pass)

- Scenario identity now verified by a jump before scene probes: unique jumping body on both
  clients, own height rise, watcher own still, remote place within 1.0 m (probe words are 32-bit
  chunks). Live `wall10` ([run](../runs/run-20261230-scenario-wall10.md)) wrote jump identity and
  `efm run wall` passed fresh: go reached wall in 5.8 s, verdict PASS delay 142 ms height 0.08 m.
- Turning now waits for the camera to settle after `look` (partial frames made the adaptive gain
  oscillate); `go` progress requires getting closer to the target, which fixed sliding along the
  wall, but the return still times out in some wall positions.
- Next: `go` route/detour around walls (named routes), `--both-ways`, ramp scenario.

## Progress (2026-12-31, routes, both ways, ramp and refactor)

- Named routes in `places.json`: `wall-return` (wall to spawn) and `ramp-walk` (recorded ramp
  trajectory). `efm go X Y --route NAME` walks waypoints then target; `efm routes` lists them.
- `efm run NAME --both-ways` swaps clients/actor and step clients; both wall runs returned from
  the wall: [wall-both](../runs/run-20261230-wall-both.md) (A returned 9.0 s, B 4.0 s; B verdict
  PASS, A FAIL 1.37 m at rest).
- `scenarios/ramp.json` reaches the ramp by route (12.2 s) and runs dodge, wear and aim actions
  ([ramp5](../runs/run-20261231-scenario-ramp5.md), 22.4 s, ok true, no recording).
- Client-manager code organized: `guide/` (places, walk, meet, place, ensure), `scenario/`
  (mod, action, record), `cli.rs` helpers; `go` captures one vision scene per step; step/move
  helpers and both-ways use one `Ways` enum. Tests/clippy/fmt green.

## Progress (2026-12-31, Console redesign and reliable probes)

- Everfall Console visual pass following `DESIGN.md`: brass rule page headers, serif
  monograms and headings, measured figures in ink panels, monospaced meta, one brass action,
  refined tabs/services chip, and a new read-only **Arsenal** page (Ctrl+6) listing named
  places, routes, scenarios and recent `result.json` runs with scenario, verdict, actions,
  time and folder. Demo scene covers it; e2e smallest-window and keyboard tests pass.
- `efm run` now stops recording probes through `input-timeline --stop-file` once actions end
  (and after the jump window in identity calibration), instead of waiting the full estimated
  program duration. Probe release rebuilt.
- `go`/guide place reading waits up to 6 s through a transient missing fresh place or game
  port after a client reload before returning `no_place`.
- Live validation: [wall-probe-stop2](../runs/run-20261231-wall-probe-stop2.md) passed the wall
  verdict (delay 142 ms, worst moving 2.43 m, height 0.35 m) with probes stopping at action end
  (13.3 s recording instead of the full estimated window); jump identity fell back to auto identity
  (median 0.41 m). First retry [wall-probe-stop](../runs/run-20261231-wall-probe-stop.md) failed in
  ensure because A left the server after entering the world.
