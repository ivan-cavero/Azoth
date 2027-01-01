---
id: run-20270101-turkey-test10
date: 2027-01-01
title: Adding Vitals to the turkey gives it a nameplate and health bar
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: e8450f1a7367cd1cdc452282a96371467cf0f32dd6fd3c82d32f951ca1724f2d
folder: .azoth/logs/runs/run-20270101-turkey-test10
findings: [finding-2027-01-01-mob-vitals-name-level]
---

## Question

Does a VitalsComponentReplicatedState on the turkey's Vitals component (key 5) draw a nameplate
and health bar?

## Setup

- Server: custom slice record kept GDE, ALC, and Vitals; Vitals remapped to turkey key 5;
  payload used group 0 with health 80/100, `vitalsId` = player row 0x98197a65, category 0,
  level 5.
- A entered; screenshot `vitals-player-row.png`.

## Result

- A stayed in world. Looking at the turkey showed a nameplate with name "JUGADOR" (localized
  player row name), a red health bar at ~80%, a yellow bar, and a red level badge "5".

## Not tested

- Other vitals rows/categories; client B.
