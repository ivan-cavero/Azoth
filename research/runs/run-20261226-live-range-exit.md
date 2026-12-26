---
id: run-20261226-live-range-exit
date: 2026-12-26
title: Does a player disappear beyond the 50 unit range with both sessions alive?
result: refuted
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server: 9e4966eb6f52c5c7351b2a63f96ee8c1867a60afc994661835894bc7f7270d98
folder: .azoth/logs/runs/run-20261226-live-range-exit
findings: []
---

## Question

Does leaving the 50 unit visibility radius remove the remote body while both stay online?

## Setup

b30c49be, private 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c.
EAC stopped, no probes, debug efm and worldd. Start services, start and enter
A (26668; 51.6 s), then B (32336; 52 s). Use compare-now throughout.
A moved forward 1450 ms, then 4800 ms (5100 rejected: maximum 5000).
B backed up 2600 then 5000 ms past the gate. Continue moving B away
and sideways while walking A toward B's last known point. Bring B back
with efm key B 0x1e 4250. Both clients and services stopped after test.

## Result

Last B move for A at 11:03:33.195 UTC (9331.677,2811.097,82.336).
Both leave lines at 11:03:33.211. Both observers then reported zero nearby
actors. At 11:06:14.464 (+161.25 s) A saw B's name and body nearby,
although B was elsewhere by a stone wall. Manager XY estimates A
(9333.35,2805.52), B (9270.18,2812.58), about 64 units apart.
See range.log and last-visible.log. Rejoin for both at 11:06:28.450.
The stale body and name were gone from the old spot by 11:06:29.559.
Both processes remained in world; both nearby counts returned to one.

This reproduces stale visuals without disconnect or network loss.
The server uses RemoteActorChange::Absent for both exits (worldd
sessions/remote.rs, refresh_remote_actors). Test a removal fix against
both cases. Returning may have relocated the existing body; no evidence
distinguishes relocation from destruction and recreation.

## Photos

- near.png: B sees A before separation.
- gate.png: terrain blocks a reliable long-distance judgment.
- outside-shift.png: B moves independently while A sees the label.
- stale-body.png: body and label on A, B elsewhere (5 ms skew).
- return.png: same A view after re-entry (6 ms skew).

## Not tested

Reverse visual direction at the stale position, damage, client entity
identity, original server policy, stock client and packet dispatch.
