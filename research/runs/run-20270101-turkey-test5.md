---
id: run-20270101-turkey-test5
date: 2027-01-01
title: Turkey slice with GDE and a PositionInTheWorld fragment enters the world without a visible turkey
result: inconclusive
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: be27e717aaff5216d21b8eac76b73726195680d42d9b1d2867d0198aca3dd760
folder: .azoth/logs/runs/run-20270101-turkey-test5
findings: [finding-2027-01-01-mob-body-slice-and-state]
---

## Question

Does GdeMetadata plus a type-13 PositionInTheWorld fragment make the turkey slice visible?

## Setup

- Temporary server: turkey GDE GUID, template kept GDE (type 10) and added an unrecovered type-13 fragment on key 1 with the measured record-70 position and rotation layout; fresh kit copy; A entered, B not started.
- Screenshot saved as `turkey.png` in the run folder; timeline probe checked nearby actors.

## Result

- A entered the world and stayed; no crash and no turkey visible.
- The custom update still failed `MissingMovement` in `render` because it had no ALC fragment, so no record reached the client; the actor probe saw only the normal nearby actors.

## Not tested

- B; client entity memory.
