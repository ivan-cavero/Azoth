---
id: run-20270101-turkey-test7
date: 2027-01-01
title: Turkey slice with key-1 PositionInTheWorld and record-90 fragments except ALC crashes the same way
result: failed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: ed63dad5629716ad3c2530db4f5304557cd4e68b295acc5ee692e1a82bda6ff2
folder: .azoth/logs/runs/run-20270101-turkey-test7
findings: [finding-2027-01-01-mob-body-slice-and-state]
---

## Question

Does keeping the other record-90 fragments avoid the key-1 PositionInTheWorld crash?

## Setup

- Temporary server: turkey GDE GUID; kept record-90 types 6234, 1525, 3935, 15, 4236, 1195, 1528, 899, 3152, 4878, 5620, 10, 4176, 3183, 603 and added type-13 PositionInTheWorld on key 1; A entered.

## Result

- A entered the world and crashed ~3.6 s after the remote actor entered at the same offset, 0x0683c714 (DamageReceiverComponentClientFacet).
- The extra record-90 fragments do not fix the slice's component keys: only keys 1..17 of the turkey root component table exist, and key 1 is DamageReceiver there.

## Not tested

- Remapped record-90 keys; B.
