---
id: run-20261226-two-client-load-dodge
date: 2026-12-26
title: Two private clients see each other's Fast and Slow dodges; review of the uncommitted equip-load work
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 68bdf14147fd4b972c91967eaedf60ec22deab699702fd3c40094ec19035a4f7
folder: .azoth/logs/runs/run-20261226-two-client-load-dodge
findings: [finding-2026-12-25-equip-load-and-dodge-by-load, finding-2026-12-25-dodge-sequence-ids, finding-2026-12-25-paperdoll-slot-flags-and-weight-filter, finding-2026-12-25-weight-and-fast-slow-dodge-live]
---

## Question

Do the uncommitted server changes work live with two clients: does the worn weight pick the
dodge class, and does the other client receive and play the mover's own Fast/Slow sequence
instead of the old Normal one?

## Setup

- D:\Dev\Azoth working tree with the 36 uncommitted files + new equip_load.rs (reviewed);
  services started by `efm services start` (gateway release + worldd debug rebuilt with the
  changes), EAC absent. EFM_AGENT=night.
- Clients A (light, Azoth_Dev) and B (heavy, Azoth_Dev_2) launched fresh with `efm start A B`
  and entered with `efm enter A`/`efm enter B`; both saw each other (server log remote-actor
  enter both ways). Screenshots/sheets: compare-spawn.png, compare-sep.png.
- Probes: `efm probe A|B -- everfall-probe input-timeline --seconds 8 --out ...` on both at the
  same moment while one client walked W 1100 ms and pressed shift 80 ms. Raw timelines:
  fresh-A-fast.json / fresh-B-sees-fast.json (A Fast), fresh-A-sees-slow.json /
  fresh-B-slow.json (B Slow).
- Full artifacts under .azoth/logs/runs/run-20261226-two-client-load-dodge/ (timelines, probe outputs,
  compare sheets, captures). Earlier attempts with both clients on the same character name
  (both Azoth_Dev, same outfit) recorded remote idle; fresh A (Azoth_Dev) + B (Azoth_Dev_2)
  is the clean measurement.

## Result

- Server computed A light load -> Fast and B heavy load -> Slow, and logged remote-actor
  motion RunStart/Dodge(Ahead)/Run/RunStop/Idle to the observer in both directions.
- A (Fast, sword+shield sheathed/unarmed fast row) dodged ahead: own script sequence 4844
  (10 frames; also 1404/2793/3049 run/idle related); B's remote A script played the same
  4844 (11 frames) instead of Normal 4840.
- B (Slow, heavy armour, unarmed slow row) dodged ahead: own sequence 708 (10 frames); A's
  remote B script played the same 708 instead of Normal 4840.
- Side-by-side sheets at spawn and after moving B show both clients drawing the other
  player; compare-spawn.png 17 ms apart, compare-sep.png 13 ms apart.
- Anomalies recorded, not attributed: during the session one client crashed while loading
  4 s after InGame (WER APPCRASH c0000005 at NewWorld.exe+0x7cf4f8, 163 reliable records in
  flight); another crashed 20:00 after entering (APPCRASH at NewWorld.exe+0x672ddf0, also
  seen as the known 20-min exit). Not part of this question; see pending/loading-stuck.

## Not tested

- Live Overburdened dodge/jump and exact 13.0/23.0/50.0 boundary weights; live stamina cost;
  mid-roll gear change with the new server build (unit tests cover it).
- `bonusEquipLoad != 0` (server passes 0).
- Clean re-entry with the new fresh `level_context_key` (only unit-tested by this point).
