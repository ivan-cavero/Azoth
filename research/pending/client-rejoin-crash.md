---
id: pending-client-rejoin-crash
title: Find and fix the client crash when a remote actor re-enters the world
area: replication
priority: next
state: done
blocked_by:
system:
sources: [finding-2026-12-24-rejoin-crash, run-20261224-a-rejoin-crash, finding-2026-12-26-rejoin-crash-fault-offset, finding-2026-12-27-remote-return-crashes-dumps, finding-2026-12-27-remote-enter-differences, finding-2026-12-27-real-client-crashes-shared-character, finding-2026-12-27-announced-login-race-shared-character, finding-2026-12-27-reconnect-displacement-and-world-key, run-20261227-leave-crash-isolation, run-20261227-leave-crash-fix-validation]
---

**Timing correction: fault is at the START of the 2-3 s silence (crash handling); wake-burst and resend-trigger conclusions withdrawn.**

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
- 2026-12-26, [forced kill and close returns](../runs/run-20261226-forced-kill-returns.md): on worldd 9c0699b1... normal close and forced kills of B and A returned with the observer alive >60 s, spawn place, one copy, no crash (plus one idle-menu re-entry). Earlier in the same session 3 observer crashes happened 3.6-4.0 s after a remote-actor leave/enter/rejoin (A twice: 0xc0000005 at 0x49255b1 and 0x69df6c0; B once: 0xc0000374 ntdll+0x118095), each Game.log ending with OnLocalNetworkConnectionWarning 0.13-0.17 s before; dumps/WER preserved. Not the 122 ms entry crash site; cause unknown, still open.
- Another crash, not this one: a client died during its first load at 17:05:36Z (`NewWorld.exe+0x5e7105f`), with nobody returning.

- 2026-12-27: **Reproducible again: 3 observer crashes in about 11 minutes** (21:10:57, 21:16:56, 21:21:57 UTC on 2026-12-26), all 3.6-4.0 s after a remote-actor event on private client 97f17df3... Each has a LocalDump; cdb unwinds give three distinct sites: null table entry at index 3 of [rcx+0xAE8] in 0x144925580 (RVA 0x49255b1); bad area-tree read at 0x39cf91d2dc70 in 0x1469df050 (RVA 0x69df6c0); heap corruption noticed at free from 0x1467d4f30 (RVA 0x67d5081). Common cause not proved. See [dumps finding](../findings/2026-12-27-remote-return-crashes-dumps.md). Item stays open.
- 2026-12-27: no datagram left the observer for 2.458-2.988 s after each remote event; the client then ACKed and crashed 126-172 ms later. Resends during silence: 132, 264, 203. The late-ACK fix 3cb2b981 would not have avoided them. First two clean cycles (M f1af21ac) had no gap and no resends. See [finding](../findings/2026-12-27-remote-return-crashes-dumps.md).
- 2026-12-27 final static pass: 0x08 high-water gate at port+0x78 accepts equal; current server 0xa4/0xa8 and 0x08 all reliable; stop replay idempotent; stale record90 lower seq dropped. Pending reliable heap at port+0x88 can block on an old duplicate because 0x146457150 checks equality only. Ranked causes and server rules are in the finding. Open; cause unproven.
- 2026-12-27 static queue check: confirmed equality-only front loop (0x146457150), direct equal still applies, timeout does not pop front, reset clears; current 0x08 head=1 uses high-water not heap; ACK on arrival. Rule: resend only oldest unacked per port avoids future duplicates. Static only; crash cause still open.
- 2026-12-27 follow-up ordering: application reliable queue 0x14644c540 holds above-expected only for flag-0 0x08; ours head1 use high-water. Lower carrier ordering unknown (medium confidence); no log case of resent 0x08 with missing effect. See finding.

## PC/tool freeze check 2026-12-27

- Inbound gaps from world logs: crash1 A 2.517 s (then 7.819 s after crash); crash2 A 2.989 s (then 5.977 s); crash3 B 2.458 s (then 5.743 s). Other client had no gap in crash2/crash3. Setup M2 had both clients silent 30.253-36.356 (A 6.103 s, B 6.062 s; earlier 2.0-2.3 s gap too), then final datagrams and stop; both had crashed at 30.317-30.330.
- worldd periodic lines continued through every freeze. No System events in +-40 s; only app crash events. Free memory unknown.
- No common efm command: crash1 none in 5 s; crash2/3/setup had efm enter complete 1.75-4.68 s before freeze. Clean cycles used same entry command (20 cycles) without freeze.
- Conclusion: follows remote-actor event/client crash, not whole-PC stall; confidence high. See [finding](../findings/2026-12-27-remote-return-crashes-dumps.md).

- 2026-12-27: three-player live run ([run](../runs/run-20261227-three-players.md)) crashed observer A 4/4 after a simulated player left on origin/main bbe75d21 (NO musket commit); so the musket commit is not REQUIRED for the crash. Cause still open.

## Update 2026-12-27 late: overtaking ruled out; 12 dumps

- Live test: withheld chunk of spawn, stop list, remote create after later complete 0x08 applied 3/3 each; overtaking/heap block ruled out for these.
- Added 3 origin/main 2008f40f crashes: row10 0x1439c7a at 2.913 s; row11 0x7e9578 at 0.846 s; row12 0x7cf4f8 at 1.503 s (only A+sim, two actors enough). All 12 crashes were 0.067-0.172 s after a 2.0-3.0 s client silence ended.
- 0x1439c7a appears 3x, 0x7e9578 2x. Apparent 0.85 vs 2.9 s is not a fixed timer after leave: it is when the 2.0-3.0 s silence ends (leave can fall before or during silence). Tests in finding. Still open.

## Final timing correction 2026-12-27

- **Fault at start of silence** (was: freeze then crash on wake). enteronly-T1: remote enter 06:21:48.032; slice warnings 06:21:48.285; identity logs 48.444; WerFault first seen 48.606 (0.573 s); last A datagram 48.871; silence until51.618; event1000 at51.695 offset0x69e0430; WER EventTime51.784; dump header sec56, mtime56.814. No leave. Event1000 is ~3.1 s late; silence is WER/crash handling.
- Across dumps: event1000 0.067-0.184 s after first resumed datagram, WER +0.12-0.20, dump write 4-8.9 s after silence start. Remove wake-burst/resend triggers.
- First0.6 s after create: slice creation warnings at +0.252 s, actor identity at +0.411; fault by +0.573. Owner of buffer whose count comes from record90/0xa4 unknown.
- Additional crashed rows: twoactor3 05:35:48.672 0x2a73a3; none-T1 05:56:39.019 0x7cf4f8; stop-only 05:59:42.580 0x69df6c0; enteronly 06:21:51.695 0x69e0430. Open.

## Game.log warnings / post-create race 2026-12-27

- 26 identical Slice Transform warnings per remoteplayer slice load (asset A660...:64) in all crashes, enteronly, surviving baseline1/twoactor1, clean reused A/B, retail. Normal empty prefab warnings, not crash-specific; no warning kind exclusive to crash in +1 s. Two printers 0x1416797d0/0x1417888b0; lookup0x1413fb700.
- Remote create: warnings +0.252 s, identity +0.411, WerFault +0.573. A own loading finished 8.5-292 s before remote enter in crashes and survivals, so not own-loading race. Spatial tree owner/insertion/wire bounds unknown. Ordered hypotheses: worker race vs partially built slice; stale spatial node; crash-handler timing is not cause. See finding.

- 2026-12-27: all five real-client crashes shared one character UUID/name (`11111111...` / `Azoth_Dev`)
  for both clients, while the 20 clean cycles used `Azoth_Dev` and `Azoth_Dev_2`; enter alone (no leave)
  reproduced A's crash at +0.57 s with a simulated duplicate character. See
  [shared-character finding](../findings/2026-12-27-real-client-crashes-shared-character.md) and
  [remote-enter differences](../findings/2026-12-27-remote-enter-differences.md). The server now enforces
  one live session per character: a living session (<=1500 ms since its last datagram) stays and the
  newcomer gets `Closed: duplicate-refused`; a silent session is replaced with `Closed: duplicate-character`.
  The replication layer logs and skips a remote whose character id is the observer's own, and the sim
  client defaults to its own character with `--character UUID`. Unit/integration tests pass; whether
  this fixes the real-client crash still needs a live enter-only test (do not claim it yet).
- 2026-12-27 identity isolation ([run](../runs/run-20261227-leave-crash-isolation.md)): fresh A + simulated enter-only crashed 2/3 same-identity trials at fault 0.51-0.57 s after enter (offsets 0x69df5b0, 0x69e0430, 0x7cf4f8), no leave needed. Different UUID/name/outfit survived 6/6; different UUID with A's name survived 6/6; same A UUID with different name crashed at 0.554 s (0x7cf4f8); real B own identity 6/6 survived. Character UUID equal to A's own is the trigger; name and outfit not enough.
- 2026-12-27 final fix validation ([run](../runs/run-20261227-leave-crash-fix-validation.md)): origin/main ba7a91cf (08d88527 latest-V3-wins + ba7a91cf login race) live: sim forced to A's character closed A, A auto-reconnected in 2.07-2.14 s with popup retry, no menu; with sim reconnects both kicked in a ~2.2 s loop (8 closes) without crash; own-character sim 5 rounds same A clean, one copy, no crash; 6 fresh real pairs registered different characters 6/6 (swapped 4/6) no crash; two real + sim own char 10 min, all saw all, no crash. Temporary worlds.json (only world 001 ACTIVE) put all on shared world 001; no code switch added. Pending closed. Follow-up note: swapped pairs make B's return collide with A's character (kick loop); 6d3296fe changed the rule to a living session (<=1500 ms) staying and refusing the newcomer, live-validated in [run one-session-per-character](../runs/run-20261227-one-session-per-character.md) (30/30 refusals, A unaffected, refused client retries ~2.1 s and enters when free); swapped login fixed live 6/6 in [run login-order-live](../runs/run-20261227-login-order-live.md); not crashes.

## Closed

- 2026-12-27: fixed and live-validated on 08d88527 + ba7a91cf (runs run-20261227-leave-crash-isolation and run-20261227-leave-crash-fix-validation); no crash in all four steps. 6d3296fe living-session rule live-validated in run-20261227-one-session-per-character.
