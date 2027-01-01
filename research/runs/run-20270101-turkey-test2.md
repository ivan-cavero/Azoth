---
id: run-20270101-turkey-test2
date: 2027-01-01
title: Turkey slice with GDE and ALC state only still crashes client A on world entry
result: failed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: a42d6475dfd28fa0900798875eee10a05dd47dec2e9ab494b5a2dcce24fef97e
folder: .azoth/logs/runs/run-20270101-turkey-test2
findings: [finding-2027-01-01-mob-body-slice-and-state]
---

## Question

Does dropping the player components from record 90 (keeping only GDE metadata + ALC) stop the
turkey-slice crash?

## Setup

- Temporary server: turkey GDE GUID, `Bundle::retain_types(&[10, 11])` on the test creature
  template; fresh kit copy `run-20270101-turkey-test2`; A launched and entered.

## Result

- A reached `In the world` 42.9 s after launch and exited before 11 s later; APPCRASH
  NewWorld.exe, 0xc0000005, offset 0x030715da. Same fault as the full record. B was not started.

## Not tested

- GDE-only retry in `run-20270101-turkey-test3`.
