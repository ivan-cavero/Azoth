---
id: run-20270101-turkey-test9
date: 2027-01-01
title: Real turkey slice renders, moves and resets; both clients see the server-owned creature
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: c2ff65ea189dfaeac27e5c4531bf0c43576b036500ee72b92bc450dc030ff76e
folder: .azoth/logs/runs/run-20270101-turkey-test9
findings: [finding-2027-01-01-mob-body-slice-and-state]
---

## Question

Does the turkey slice render, follow its server route and reset with GdeMetadata plus the remapped
ActionList (ALC) state?

## Setup

- Server: test creature `slice_guid` = turkey slice GUID `AC1BA460-B4D7-53A3-AD65-2CA0CDE85624`;
  custom slice record keeps GdeMetadata (type 10) and ALC (type 11), remapping ALC key 16 -> 2
  (the turkey slice's ActionList component key). Kit copy `run-20270101-turkey-test9`;
  client A entered, then B started and entered.

## Result

- A stayed in world; the turkey was visible as a real turkey body (screenshot
  `turkey-visible.png`), moving along the route; timeline probe saw its actor matrix at the
  server position (e.g. x=9346.89 y=2789.46 z=87.55).
- `efm creature reset` returned it to 9343.6, 2789.3; screenshot `turkey-reset.png` shows the
  turkey back at the route origin. No damage was applied.
- B entered and its timeline probe saw the turkey actor at its live position (9343.59, 2789.29,
  87.46 while at the origin end of the route). Both clients see the same server-owned actor.
- No client crash.

## Not tested

- Movement animation belonging to a turkey-specific action set (the state record reuses the
  captured ALC layout with server pose fields), pathfinding/combat, death and respawn.
