---
id: run-20270101-turkey-test
date: 2027-01-01
title: Turkey slice with full record-90 remote-player state crashes client A on world entry
result: failed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 2baa968d28137affa93aa6b8e4c287b49aa128b2df03945167a7396ba1da6714
folder: .azoth/logs/runs/run-20270101-turkey-test
findings: [finding-2027-01-01-mob-body-slice-and-state]
---

## Question

Does the real `slices/characters/turkey.dynamicslice` body render when the test creature carries
its slice GUID and the full record-90 state?

## Setup

- Temporary server: test creature `GdeMetadata` slice GUID `AC1BA460-B4D7-53A3-AD65-2CA0CDE85624`,
  record 90 template kept; kit `run-20261231-movement-fix3` copy; services started; A launched
  and entered.

## Result

- A reached `In the world` 49.6 s after launch and exited before 11 s later; Windows reported
  APPCRASH NewWorld.exe 1.460.6033.60291, 0xc0000005, offset 0x030715da. Game.log ended at the
  loading warning with no slice error. B was never started.

## Not tested

- Anything visual; retry with GDE+ALC only in `run-20270101-turkey-test2`.
