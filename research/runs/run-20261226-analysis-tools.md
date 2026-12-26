---
id: run-20261226-analysis-tools
date: 2026-12-26
title: Can two providers save records and reuse a measured Zword query?
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: stock
server:
folder: .azoth/logs/runs/run-20261226-analysis-tools
findings: []
---

## Question

Can the archivist write research, reuse analysis and separate tool latency from reasoning?

## Setup

OpenCode edit rules: deny * then allow research/**. Tarka DeepSeek V4.1 Flash
and OpenDesign DeepSeek V4.1 Flash Eco 1214 each wrote and read a unique
temporary marker under research/runs. Parent verified and removed both.
OpenDesign lacked tools.patch; tools.write worked. Tarka used Bun.write.
Search records for 1470b1730, then follow docs/runbooks/zword.md using
the stock hash above and VA 0x1470b1730. Measure Date.now() around MCP
calls with an existing store. See timings.json. No world server involved.

## Result

Both provider writes persisted. Independent function_at (partial) and
instructions_at (complete) each took 24 ms in one parallel batch.
Five alternating decompile/read_decompilation pairs took 51/14, 37/60,
9/6, 4/9 and 7/5 ms. Median 9 ms for each; no speedup established.
Text complete, analysis partial. Saved artifact
`b0305d750de56a2f772c856d905ee1fe4256e1698190930afa3ef4eac41b87bf`,
graph `47d4a8754b9fa0a9b3a4f88fbeb337cb82b025ab6a272fd28142a2c2d528e1ac`.
Two concurrent identical helper calls shared one request and one timing
entry. A subsequent call reopened the artifact. A separate OpenDesign
session with a callback that fails on a miss reused the same pin in 6 ms.
The summary flagged the shared query (one decompile, two reads).
Project-local permissions were subsequently expanded for general, explore,
research, verify and everfall-internals. The F:/Azoth API returned edit and
shell allow after earlier denies for each role. Protected file exceptions
remain; the home-directory API is not the project configuration.

Cold-query coordination: two PowerShell processes using FileMode.CreateNew
on the same synthetic claim returned owner and busy. The owner wrote a
test pin before release; a subsequent claim returned cached. Test marker
removed. This measures coordination, not cold analyzer latency.
No new game semantics.
Zword discovery rejected a limit outside 1–20 during actor removal research.
Catalog prose gives the range; the generic uint annotation only says minimum 0.
Verified default discovery (10 rows), limit 20 (20 rows) and continuation at
offset 20 (20 rows). This checks tool discovery only.
The movement aggregation script failed on stats.Aq.add: JSON.stringify(new Set())
had already converted the collection to a string. Keep a Set until aggregation
finishes, then serialize its entries. The recovered analysis is recorded in
finding-2026-12-26-delta-frame-fields-camera-only.
See run-20261226-ghidra-serve for the persistent Ghidra worker.

## Not tested

Cold import, other functions, whole-session speed, concurrent cold MCP
decompilations and full shell isolation. Edit rules
govern editor calls; unrestricted shell is a separate capability.
