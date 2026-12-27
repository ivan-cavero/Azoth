---
id: run-20261227-identity-observe-live
date: 2026-12-27
title: Live observe-mode identity checks for five real entries
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: d877d776ebad1629daa999bf8ec5377b8396b11252b45cf8ea74c4e42463f5f2
folder: .azoth/logs/runs/run-20261227-identity-observe-live
findings: []
---

## Question

In observe mode only (EVERFALL_IDENTITY_MODE=observe), what do five entries report:
A; B; A back to menu and in again in same process; A after 15 s network cut; A after 5 min
idle in menu? Copy only "identity:" lines; table match initial/refreshed/none.

## Setup

- origin/main da0a10af; efm a5347a08..., worldd d877d776..., gateway e7126d5e....
- Random local secret and loopback compare port set only in the shell that starts services;
  secret never printed. Observe only (no enforce).
- Private-patched 97f17df3...; EAC absent; times UTC.

## Result

Identity lines copied only (identity-lines.txt in run folder). All entries verified=no (observe only; enforce not used). Secret never printed; variables only in the service-launching shells.

| Entry | UTC of identity line | status | ticket-match | character-match | world-match | elapsed_ms |
| --- | --- | --- | --- | --- | --- | --- |
| A initial (A1, PID 15268) | 15:54:40.104 | ok | refreshed | yes | yes | 0 |
| B initial (B1, PID 13388) | 15:55:29.344 | ok | refreshed | yes | yes | 0 |
| A back to menu and in again, same process (PID 15268, no close) | 16:03:50.435 | ok | refreshed | yes | yes | 0 |
| A after 15 s network cut (PID 21792, re-entered via menu) | 16:12:27.350 | ok | refreshed | yes | yes | 0 |
| A after 5 min idle in menu, same process (PID 24236, 303.6 s idle) | 16:22:37.449 | ok | refreshed | yes | yes | 0 |

- All five: **refreshed, character-match=yes, world-match=yes, verified=no, elapsed_ms=0**. No initial, none or mixed case.
- A2 menu re-entry: exit via Esc -> gear menu -> "Ir al menu principal" -> confirm "Si"; same PID 15268; title/char select; JUGAR; identity line refreshed.
- A3: relay 15s cut; auto retry failed in step1c; error 55 popup -> OK -> 30s load -> space -> JUGAR -> refreshed identity line. Pre-trial A3 with PID 23684 had lines=0 because relay.ts path typo (kept below).
- A4: same process idle 5 min at character select; JUGAR -> refreshed identity line; initial A4 line at 16:16:44.100 also refreshed.
- Full identity lines (7 lines including A3/A4 initials) in identity-lines.txt; only identity: lines copied. Gateway listener showed identity compare listening; no secret/UUID printed.

## Not tested

- First entry A3 pre-trial (relay.ts missing path) produced no identity line; repeated.
- Enforce not used; no direct check of menu re-entry timeout beyond 5 min measured (5 min 3.6 s wall idle).
- Only local observe mode; no gateway restart/replay attack.

## Trials log

- entry-A1 | A_pid=15268 world_listener=[[gw] identity compare listening 127.0.0.1:51433] | identity_line=[status=ok ticket-match=refreshed character-match=yes world-match=yes verified=no elapsed_ms=0] at=15:54:40.104 | lines=1 | utc=15:54:54.249
- entry-B1 | B_pid=13388 | identity_line=[status=ok ticket-match=refreshed character-match=yes world-match=yes verified=no elapsed_ms=0] at=15:55:29.344 | lines=1 | utc=15:55:44.312
- entry-A2-menu-reentry | A_pid=15268 same_process=True stage=entering_world | identity_line=[status=ok ticket-match=refreshed character-match=yes world-match=yes verified=no elapsed_ms=0] at=16:03:50.435 | lines=1 | utc=16:03:51.879
- entry-A3-after-15s-cut | A_pid=23684 cut_window=15.01s | initial_identity_lines=0 after_cut_identity_line=[none] at=none lines=0 | final_stage=disconnected | utc=16:08:50.818
- entry-A3-after-15s-cut | A_pid=21792 cut_window=15.02s | initial_identity_lines=1 after_cut_identity_line=[status=ok ticket-match=refreshed character-match=yes world-match=yes verified=no elapsed_ms=0] at=16:12:27.350 lines=1 | final_stage=disconnected | utc=16:12:27.687
- entry-A4-menu-idle-start | A_pid=24236 same_process=True exited_to_menu_via_Ir_al_menu_principal | menu_ready_at=16:17:35.259 wait=300s | utc=16:17:35.262
- entry-A4-after-5min-menu-idle | A_pid=24236 same_process=True idle_wait_s=303.6 | identity_line=[status=ok ticket-match=refreshed character-match=yes world-match=yes verified=no elapsed_ms=0] at=16:22:37.449 lines=1 | stage=entering_world | utc=16:22:38.833
NEXT: step 3 login order (origin/main 8a261293) after fetch/ff and rebuild efm
