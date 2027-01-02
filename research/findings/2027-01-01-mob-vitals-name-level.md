---
id: finding-2027-01-01-mob-vitals-name-level
date: 2027-01-01
title: A mob's name and health bar come from Vitals group 0; the vitals row CRC selects the localized name
status: current
replaced_by:
evidence: [decompile, capture, static-data, live]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c, 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x8]
functions: [0x14671f310, 0x14167beb0]
cards: [codec.vitals-component-replicated-state]
runs: [run-20270101-turkey-test10, run-20270101-turkey-test11, run-20270101-turkey-test12, run-20270101-turkey-test13]
source: live turkey Vitals tests, client constructor 0x14671f310, record-90 Vitals key 41, javelindata_vitals localization and categories datasheet
---

## Question

How does the client get a mob's name, health bar and level, and how is a mob different from a
player here?

## Answer

The nameplate, health bar and level are not part of the slice body or the ALC state. They come
from `VitalsComponentReplicatedState` (type 15), on the turkey's Vitals component key **5**.
The displayed name is the localized `<vitalsRow>_VitalsName` string selected by `vitalsId`,
the CRC32 of the lowercase vitals row ID. A player row `player` shows "Jugador"; a turkey row
`turkey_11` shows "Pavo" in the Spanish client. Health is `HealthAmount` / `maxHealth` with
`healthChangeFlags` bit 0 set; the category and level are `vitalsCategoryId` and `vitalsLevel`.

### Vitals group 0 on the wire

Type 15 is a masked state: group mask `01` (group 0), then field masks (7 bits per byte, bit 7
continues after the fields of that byte), then the selected fields in registration order.

- Field mask `ff` selects fields 0..6: `HealthAmount` f32be, `StaminaAmount` f32be,
  `vitalsData` 18 bytes (flags, u64 clock, u64 second, tail 0xff), `healthChangeFlags` u8,
  `HealthMax` f32be, `HealthTickRate` f16be, `StaminaMax` f32be.
- The following mask byte selects fields 7..13: `StaminaTickRate` f16be, `vitalsId` u32be,
  `vitalsCategoryId` u32be, `vitalsLevel` u32be, `invulnerability` (bool),
  `displayImmuneWhenInvulnerable` (bool), `maxHealth` u16be (the real divisor of the health
  bar).
- The record-90 remote-player Vitals (key 41) is 48 bytes with first mask `01 ff` and second mask `43`
  (fields 7, 8 and 13); its `vitalsId` is `0x98197a65` = CRC32("player"), its
  `maxHealth` is 11490 and its `HealthAmount` is 11489.66. Creatures add fields 9 and 10:
  category and level.
- Constructor `0x14671f310` registers `HealthAmount`, `StaminaAmount`, `ManaAmount`,
  afflictions, `vitalsData`, `healthChangeFlags`, `HealthMax`, `HealthTickRate`,
  `StaminaMax`, `StaminaTickRate`, `ManaMax`, `ManaTickRate`, `vitalsId`,
  `vitalsCategoryId`, `vitalsLevel`, `invulnerability`,
  `displayImmuneWhenInvulnerable`, `maxHealth`. Only group 0 is needed for a creature.

### Name and data tables

- `javelindata_vitals.loc.xml` has `<row>_VitalsName` entries: `player_VitalsName` = Player,
  `Turkey_11_VitalsName` = Turkey (Spanish "Pavo"), etc. The client resolves the name from
  `vitalsId` (CRC32 of the lowercase row id).
- `javelindata_vitalscategories.datasheet` has `VitalsCategoryID` rows; `Turkey` is one
  (icon `LyShineUI\\Images\\Missions\\Kill\\Turkey.PNG`, group BASE). Its CRC32 is
  `0xa4a49b67`.
- CRC32 values measured: "player" `0x98197a65`, "turkey" / category "Turkey" `0xa4a49b67`,
  "turkey_11" `0x01b45e36`.

### Live measurement

- Without Vitals the turkey had no nameplate or health bar.
- With Vitals on key 5 and `vitalsId` player (0x98197a65), category 0, level 5, health
  80/100: name "JUGADOR", red health bar (~80%), yellow bar and level badge "5"
  (`run-20270101-turkey-test10`).
- With `vitalsId` turkey_11 (0x01b45e36), level 11, health 80/100, category 0: name "PAVO"
  and red health bar (~80%), model visible (`run-20270101-turkey-test11`).
- With category `Turkey` (0xa4a49b67) the name "PAVO" and red health bar remained
  (`run-20270101-turkey-test12`). The level badge was not observed on the turkey row at that
  distance; the player row showed its badge, so the field is sent and read; whether a critter
  nameplate shows a level badge or only on target/hover is open.

### Live health change, death and reset

- `run-20270101-turkey-test13`: with the Vitals group 0 payload updated by worldd,
  `efm creature damage 20` (80/100) visibly shortened the PAVO bar to about 80%,
  `efm creature damage 80` (0/100, `vitalsData` first byte 1) emptied the bar and removed
  the name, and `efm creature reset` restored the full red bar at the origin. The body stayed
  in place at zero health; no death animation was sent.

## Server consequence

- The test creature sends GdeMetadata (key 0), ALC (key 2) and Vitals (key 5), with the
  turkey_11 row, turkey category and level 11. Health is dynamic in the simulation (max 100);
  worldd re-encodes the Vitals payload and touches its timestamp when the health changes, and
  reset restores health, alive state and origin.
- A real mob needs its Vitals state keyed to its slice's Vitals component; name and level are
  not extra fields of the body slice, they are selected by the vitals row/category and level.
- To change health later, update the Vitals state fields and `healthChangeFlags` bit 0 and
  update `maxHealth` with `HealthMax`/health.

## Not tested

- Level badge on a creature row target/hover; death animation/pose (see
  [2027-01-02-turkey-death-pose](2027-01-02-turkey-death-pose.md)); automatic respawn; B client
  observing damage/death live; per-level stats from the row; another creature slice or category.
