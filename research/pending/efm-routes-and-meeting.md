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
