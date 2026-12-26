---
id: run-20261226-ghidra-serve
date: 2026-12-26
title: Can Ghidra stay open on the existing stock project?
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: stock
server:
folder: .azoth/logs/runs/run-20261226-ghidra-serve
findings: []
---

## Question

Can long investigations share one local headless worker?

## Setup

Release everfall-ghidra SHA-256 345c3886fea1c99d67f4b7200e7cfea9b6bb9716a922412626c9a0657a9cffaf.
Checked --help, serve --help, ghproj/azoth.gpr and azoth.rep, and Ghidra 12.2
support/analyzeHeadless.bat. Build selected by the wrapper's executable hash.
No game server involved.

## Result

status returned unknown command; campaign status showed phase counts.
An old ready and stop remained without server.pid or live worker.
Started serve once in a persistent terminal. Get-Process showed wrapper
29720, launcher 7704 (server.pid), Java 28380. New ready at 11:02:20,
17 seconds after server.pid. decomp-server.log confirmed read-only
NewWorld.exe and DECOMP-SERVER ready. Get-NetTCPConnection showed zero
TCP listeners for these processes. Left running; check live PID and
fresh ready before reuse. No game server change.

## Not tested

No decompilation request, campaign execution, import, shutdown or reboot.
