---
id: run-20270101-turkey-test3
date: 2027-01-01
title: Turkey slice with GDE metadata only lets client A enter the world but no turkey is visible at spawn
result: inconclusive
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 3a9ae1ef74bfa34966c0e77a330ab3583d2e416c1f96c16ba1b70882325f1e35
folder: .azoth/logs/runs/run-20270101-turkey-test3
findings: [finding-2027-01-01-mob-body-slice-and-state]
---

## Question

Does `GdeMetadata` with the turkey slice GUID create a renderable entity when no player ALC
fragment is sent?

## Setup

- Temporary server: turkey GDE GUID, template `retain_types(&[10])` for the test creature;
  fresh kit copy `run-20270101-turkey-test3`; services started; A started and entered (B not
  started). Screenshot copied to `turkey-a.png`.

## Result

- A entered the world in 42.4 s and stayed in world (`stage=in_world`, 2 s after enter).
  `Game.log` had no Slice warning/error after entry. At spawn the screenshot showed the normal
  street with no turkey visible (no transform/position was sent).
- No ALC, no position update; whether an entity was created at the slice default place was not
  inspected in memory.

## Not tested

- Client B, any other creature slice, memory/position of the GDE-created entity.
