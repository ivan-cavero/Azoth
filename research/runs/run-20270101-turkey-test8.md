---
id: run-20270101-turkey-test8
date: 2027-01-01
title: Repeat of the turkey crash with the previous server binary
result: failed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: ed63dad5629716ad3c2530db4f5304557cd4e68b295acc5ee692e1a82bda6ff2
folder: .azoth/logs/runs/run-20270101-turkey-test8
findings: [finding-2027-01-01-mob-body-slice-and-state]
---

## Question

Confirm the custom-slice render build before the key remap.

## Setup

- The build step ran while the previous world server still held `everfall-worldd.exe`, so the run used the same server hash as test7; A started and entered.

## Result

- Same result as test7: client A crashed on the custom turkey record at 0x0683c714.

## Not tested

- None; superseded by test9.
