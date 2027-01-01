---
id: run-20270101-turkey-test11
date: 2027-01-01
title: The vitals row ID selects the mob name: turkey_11 shows PAVO and its health bar
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 1ed9b8d1852ed7ede0fc229b0fead535a61f3fdac2c6095168db4e7c75b44654
folder: .azoth/logs/runs/run-20270101-turkey-test11
findings: [finding-2027-01-01-mob-vitals-name-level]
---

## Question

Does the localized VitalsName follow the vitals row ID, and can a turkey row show its own name?

## Setup

- Server: custom slice record with Vitals key 5; `vitalsId` = CRC32("turkey_11") = 0x01b45e36,
  level 11, health 80/100, category 0.
- A entered; looked at the turkey; screenshot `vitals-turkey-row.png`.

## Result

- A stayed in world. The nameplate above the turkey showed "PAVO" (localized `Turkey_11_VitalsName`
  in the Spanish client) and the red health bar at ~80%. The model stayed visible and moving.
- The level badge was not visible in that view; the field was still sent.

## Not tested

- Whether the level badge appears for a creature row when targeted/hovered; category row; B.
