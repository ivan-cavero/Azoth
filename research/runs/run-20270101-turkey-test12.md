---
id: run-20270101-turkey-test12
date: 2027-01-01
title: Valid turkey vitals category keeps the PAVO nameplate and health bar
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: ede9ba54494a6ca5caf4609fa6f13cfc9b454e424e450f5d17a6a97e4750fe09
folder: .azoth/logs/runs/run-20270101-turkey-test12
findings: [finding-2027-01-01-mob-vitals-name-level]
---

## Question

Does the valid turkey vitals category (CRC32("turkey") = 0xa4a49b67) keep the nameplate and
health bar working?

## Setup

- Server: Vitals key 5; `vitalsId` = 0x01b45e36, `vitalsCategoryId` = 0xa4a49b67, level 11,
  health 80/100.
- A entered; screenshot at the route end while facing the turkey (`vitals-turkey-category.png`).

## Result

- A stayed in world. The turkey model was visible at the route end with the "PAVO" name and red
  health bar. The level badge was not seen in the screenshot at that distance.
- The client log and actor still replicated; no crash.

## Not tested

- Hover/target level row; B; damage update of health.
