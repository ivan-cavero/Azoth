---
id: run-20270101-turkey-test6
date: 2027-01-01
title: Turkey slice with GDE and key-1 PositionInTheWorld crashes the client in DamageReceiver
result: failed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 02fd969fd2fdc54d8b6e45c2b65e5b9b6f3f9d4deb7574320ebdc0f16916b09b
folder: .azoth/logs/runs/run-20270101-turkey-test6
findings: [finding-2027-01-01-mob-body-slice-and-state]
---

## Question

Does the custom turkey state reach the client when render accepts a record without ALC?

## Setup

- Temporary server: turkey GDE GUID; template kept GDE and added type-13 PositionInTheWorld on key 1; `render` was relaxed to allow a custom slice without ALC. A entered (B not started).

## Result

- A entered the world and crashed ~3.7 s after the remote actor entered: NewWorld.exe 0x0683c714.
- The crash is in `DamageReceiverComponentClientFacet` vtable slot +0xb0 (0x14683c670), reading a type-13 state whose vtable is `PositionInTheWorldReplicatedState`. On the turkey slice, component key 1 is DamageReceiver, not PositionInTheWorld.

## Not tested

- Other slices; B.
