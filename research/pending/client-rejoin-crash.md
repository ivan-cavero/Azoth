---
id: pending-client-rejoin-crash
title: Find and fix the client crash when a remote actor re-enters the world
area: replication
priority: next
state: open
blocked_by:
system:
sources: [finding-2026-12-24-rejoin-crash, run-20261224-a-rejoin-crash, finding-2026-12-26-rejoin-crash-fault-offset]
---

Finished when a client that stays in the world survives another player leaving and re-entering,
with a fresh run and no `C3DEngine::RegisterEntity` assertion.

## Notes

- 2026-12-24: A crashed 122 ms after remote-actor enter for the returning B (finding-2026-12-24-rejoin-crash).
  Same server and fresh A did not crash.
- The server currently sends remote-actor leave on timeout, then remote-actor enter on reconnect.
  Verify whether a double enter/leave or a client-side network-thread registration is involved.

## Progress (2026-12-25)

- Not changed: the entry state machine analysis (finding-2026-12-25-entry-states-and-limits) places this crash after
  the client was already InGame, 122 ms after remote actor enter; not a rung/order problem. Still open, not tested.

## Progress (2026-12-26)

- Source review of `Sessions::connect/remove`, `sessions/remote.rs::refresh_remote_actors/show`
  and `rep/stream.rs::queue_remote_change`: leave is queued before a returning actor's presence,
  a reconnect before the tick still keeps `Absent` then `Present`, and an unchanged refresh does
  not emit a second enter. No server-side order bug found; behavior not changed blindly.
- Added diagnostic: `PeerState::seen_actors` and a `remote-actor rejoin actor=<hex>` line
  immediately before the unchanged `remote-actor enter` line when an observer sees an actor it
  was shown before. Test `rejoined_actor_is_logged_and_refreshes_do_not_repeat_enter` covers
  first sight, leave before rejoin, rejoin before enter and no repeated enter
  ([run](../runs/run-20261226-close-timeout-and-rejoin-diagnostics.md),
  [finding](../findings/2026-12-26-close-silence-limit-and-rejoin-diagnostics.md)).
- Next live test: keep A in world, let B leave/close, restart B and re-enter; check worldd log for
  `remote-actor rejoin actor=001122...` before `remote-actor enter`. If A crashes again, save A's
  Game.log and crash timestamp next to that line to tell a previously-seen-actor rejoin from a
  first-time enter. Actor reuse after B leaves is verified in `sessions.rs` test
  `reconnect_reuses_the_free_actor_when_the_other_player_stays`.

- 2026-12-26: static + local-log pass split proven facts from probable cause; see below and
  finding-2026-12-26-rejoin-crash-fault-offset.

### Proven (2026-12-26)

- **The fault offset is not the bad call.** WER offset `0x70b1742` (private copy `97f17df3...`,
  PID 32240 = 0x7DF0, c0000005) is `mov dword [rax],1` with `rax=0` inside `0x1470b1730`, the last step of
  the Lumberyard fatal-error reporter (`0x14712eca0`): it already printed the `*ERROR` banner and
  `FATAL ERROR: message:C3DEngine::RegisterEntity should only be called on main thread.` to
  `.azoth/sessions/a-134425773440008574/Game.log` at `09:56:41.284`. The same bytes are at stock
  `30fe6461...` file offset 118164784 and in the private copy.
- **The assertion is the main-thread check in C3DEngine::RegisterEntity.** String at `0x1485977a0`,
  xref `0x146bfa5d5` in `0x146bfa5a0` (C3DEngine vtable `0x148593dd8` slot `+0x130`, entry in
  `0x148593f08`). It compares `[g_14a7bb460+0x128]` with `0x1472073c0()` (current thread id); on
  mismatch it calls `0x1406a8df0` -> fatal reporter. Registration on the main thread continues in
  `0x146ba39e0`.
- **No server double-enter or wire-shape bug found.** In `.azoth/logs/world.log`:
  `09:40:29.369 Closed silent peer 27000`; `09:40:29.375 remote-actor leave actor=001122...` to A
  (peer 27001); `09:51:31.829 session actor=001122... peer 27002` (closed `09:54:02.858`);
  `09:55:30.195 session actor=001122... peer 27000`; `09:56:41.162394/.162414 remote-actor enter`
  to B (27000) and A (27001); to A at `09:56:41.164` 33-byte ladder (`0xa4`), `09:56:41.168` 681-byte
  ladder (record 90); A's fatal log `09:56:41.284` (122 ms after enter). The same 33/70/681/718-byte
  sequence was sent to fresh A at `10:02:55` when it did not crash.
- **Per-player records (all local):**
  - Crashed A: `.azoth/sessions/a-134425773440008574/Game.log` (1238 lines, last write 09:57:25Z).
    InGame `09:18:37.040`; 26 `remoteplayer.dynamicslice` warnings `09:19:23.919` (first B enter
    `09:19:21.803`); no new slice warnings on re-enter; FATAL `09:56:41.284`; network warnings
    `09:56:43`, `09:56:49`, `09:57:12`; last inbound packet from A `09:57:25.870`; server closed it
    silent 30 s at `09:57:55.871`; WER event 1000 `10:57:12` local (=09:57:12Z), report folder
    `10:57:24` local. The copy in `.azoth/logs/runs/run-20261224-a-rejoin-crash/Game.log` is fresh A,
    not this process.
  - B original + failed same-process return: `.azoth/sessions/b-134425773548332494/Game.log`.
    In world with A; 26 slice warnings `09:19:23.614`; disconnected `09:40:00.033`; same-process
    reconnect `09:51:30.267` stuck in `WaitingForPlayerSpawn` and failed `09:53:33.525`
    `connection_player_timeout` (menu-reenter-stuck); quit `09:53:45.728`.
  - B fresh: `.azoth/sessions/b-134425796271646671/Game.log`. Start `09:53:47.656`, InGame
    `09:56:09.802` (actor 001122); enter of A `09:56:41.162` -> 26 slice warnings `09:56:41.424`;
    `Player Name: Azoth_Dev_2 / Player Actor: 0A1B...` `09:56:41.647`; no crash; no new slice warnings
    when fresh A re-entered at `10:02:55`; disconnected `10:16:41.688`.
  - Fresh A: `.azoth/sessions/a-134425799916908171/Game.log`. InGame `10:02:07.800`; enter of B
    `10:02:55.289` -> 26 slice warnings `10:02:59.870`; no FATAL (`10:22:39` Disconnected).

### Probable cause (inferred, not yet proven)

- Client-side re-registration path: when a previously seen remote actor re-enters, the client calls
  `I3DEngine::RegisterEntity` from a non-main thread while rebuilding its `remoteplayer.dynamicslice`
  entity/slice. The server's `0xa4` + record-90 bytes and ordering are identical to the non-crashing
  cases, so the trigger is client state/threading, not a server duplicate.
- Not deterministic: B's fresh client received the symmetric re-enter of A at `10:02:55` without a
  crash and without new slice warnings. Candidates to separate: slice was still resident vs
  unloaded/evicted (A had 21 min present + 16 min absent; B ~74 s present + 5 min absent), an async
  slice/prefab job, or duplicate actor/entity state. No evidence yet picks one.

### Blocker

- No call stack / thread id: event 1001's attached temp dump (`...\WER\Temp\WER.44696d97-...tmp.dmp`)
  no longer exists; `ReportArchive\AppCrash_NewWorld.exe_38aa24ad9f7fee3e8f12dcfca5956df847b89057_ce39eec2_45ba81dd-ccdb-41de-bee7-ca53dc96fef2`
  contains only `Report.wer`. No live clients were used in this phase.

### Reproducible checks (static, local)

```powershell
# fault offset and exception in WER
$d='C:\ProgramData\Microsoft\Windows\WER\ReportArchive\AppCrash_NewWorld.exe_38aa24ad9f7fee3e8f12dcfca5956df847b89057_ce39eec2_45ba81dd-ccdb-41de-bee7-ca53dc96fef2'
Select-String -Path "$d\Report.wer" -Pattern '^Sig\[[367]\]|Exception'
# same fault-site bytes in stock and private copies (RVA 0x70b1730 -> file offset 118164784)
foreach($p in 'D:\Games\New World\Bin64\NewWorld.exe','D:\Games\New World Private\runtime\Bin64\NewWorld.exe'){
  $b=[IO.File]::ReadAllBytes($p); ($b[118164784..118164815] | % { $_.ToString('x2') }) -join ' ' }
# zword: find_string "RegisterEntity should only be called on main thread" -> 0x1485977a0 -> 0x146bfa5a0;
# instructions_at 0x1470b1730 count 8 -> mov [rax],1 at 0x1470b1742 after xor eax,eax;
# decompile 0x14712eca0 (fatal reporter calls 0x1470b1730), 0x146bfa5a0 (thread id compare), 0x1406a8df0
```

### Next experiment (needs a live agent)

- Two private clients, A in world, B leaves via idle timeout and rejoins on a fresh process; enable
  Windows LocalDumps for NewWorld.exe (or run a Frida probe, EAC not running, only through `efm probe`)
  hooking `0x146bfa5a0` entry to record thread id, return address and stack, and preserve
  `.azoth/sessions/a-*/Game.log` plus `world.log`. Repeat both directions 3x to test the B-symmetric
  non-crash and whether slice residency/time is the difference.
- Server contract now: keep per-observer presence keyed by actor GUID; on Present send `0xa4` + record 90
  once when the actor is absent, on Absent send `0xa8` and clear it. Do not omit the re-enter; do not
  send record 90 alone. A fresh actor GUID for a reconnecting peer is an untested workaround, not a contract.

- 2026-12-26, [live A/B](../runs/run-20261226-live-close-rejoin.md): A and B each restarted once with peer port reuse. Both observers survived and saw the returning actor move. Intermittent crash still open.

- 2026-12-26, [stop list](../runs/run-20261226-live-stop-removal.md): 17 more returns of a player, 10 by distance and 7
  after a new entry, without a crash. The server now frees the actor's slot before it comes back; whether that was the
  cause is not known. Still to test, moved from peer-close-ghost: a killed process, a network cut, and how long a player
  who lost the connection should stay in the world.

- 2026-12-26, [returns](../runs/run-20261226-returns.md) and [network cuts](../runs/run-20261226-network-cuts.md): 3 more
  returns of B with A in the world and no crash, on a server without the stop list: after the idle exit, after about 10 s
  without network, and from the menu after a real 30 s cut. The cut is now measured: 5 s does not disconnect; about 10 s
  shows the error and comes back alone; 30 s fails its one retry and the player enters again from the menu.
- **Still to test: at least 2 more returns with A in the world**, on the server with the stop list, one of them with B
  killed by force. If A crashes, save its Game.log and the dump before restarting. The cause is still not known.
- Another crash, not this one: a client died during its first load at 17:05:36Z (`NewWorld.exe+0x5e7105f`), with nobody returning.
