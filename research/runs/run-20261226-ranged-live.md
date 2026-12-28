---
id: run-20261226-ranged-live
date: 2026-12-26
title: Two clients see musket aim, aimed shot and reload on the three signal layers
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: e9ed8cf26b33cdd74160c7cbbfdfa32ab14d98be3ac432f5ca3c64c10703c2a6
folder: .azoth/logs/runs/run-20261226-ranged-live
findings: [finding-2026-12-26-ranged-aim-shoot-reload-static]
---

## Question

Does the server's new ranged pose make the other client play the musket's aim (three
layers), aimed shot and reload sequences that the owner's client plays?

## Setup

- D:\Dev\Azoth working tree with the ranged animation change; worldd debug rebuilt and
  services restarted; EAC absent. EFM_AGENT=night.
- Fresh clients A (light, Azoth_Dev: sword + musket) and B (heavy, Azoth_Dev_2) entered
  together with `efm start A B` / `efm enter A` / `efm enter B`; both saw each other.
- Concurrent `efm probe A|B -- everfall-probe input-timeline --seconds 10` while A pressed
  key 2 (musket, 80 ms), waited 1 s, held right mouse 1800 ms and clicked left 120 ms at
  +0.8 s. Raw timelines: live2-A-musket.json, live2-B-sees-musket.json.
- Earlier run in the same folder (live-A-sees-musket.json, live-B-musket.json) showed
  hipfire state 32:73 and confirmed the aim layer was not sent before the change.

## Result

- Owner A (musket, light): layer 0 604 -> 4028 (aim idle) while aiming; layer 1 state 35
  3543 (ready) then 4248 (aim); layer 2 state 45 405 (AimPose). Aimed shot: layer 1 state
  35 1534 for 6 frames (~300 ms) with layer 2 still 405, then reload state 38:887 for
  12 frames (~600 ms), then 38:1715 for 18 frames (~900 ms), back to 604.
- Observer B saw remote A play the same layers: 30:4028, 35:4248, 45:405, 35:1534 with
  45:405, 38:887, 38:1715. The server sent the third layer for the first time (card
  codec.alc-replicated-state has slayer layers 0..3; only layers 0/1 were set before).
- Hipfire (earlier run, right button released before the left click) played state 32:73
  with layer 2 state 45:415 on the owner; server maps that path too (state 32:73/45:415).
- Units: `cargo test -p everfall-world` 96 passed (incl. a_musket_aims...,
  musket_aim_shoot..., hipfire...); `cargo clippy --workspace --all-targets -D warnings`
  clean; `cargo fmt --check` clean.

## Not tested

- Bow and blunderbuss live; their aimed-shot/reload substate durations are estimated.
- Server shot claim (0x635 list 2) is still skipped: the server animates from keys, does
  not own ammo/ray/damage yet; reload input bit (R is bound to reload, ability2 and
  attack_special3; candidate bits 282 and 332) is not named.
- Fire staff aim/block, moving while aiming, exact ready/lower transitions on the server.
