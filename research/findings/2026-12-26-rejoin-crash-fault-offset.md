---
id: finding-2026-12-26-rejoin-crash-fault-offset
date: 2026-12-26
title: The rejoin crash offset 0x70b1742 is the fatal-error handler's null write; the assertion is C3DEngine::RegisterEntity's main-thread check
status: current
replaced_by:
evidence: [decompile, static-data, live]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033, 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: []
functions: [0x1470b1730, 0x1470b1742, 0x14712eca0, 0x146bfa5a0, 0x1406a8df0, 0x147101c70, 0x146ba39e0]
cards: []
runs: []
source: research/pending/client-rejoin-crash.md
---

## What is now proven (static + local crash records)

The WER fault offset `0x70b1742` in the 2026-12-24 crash is **not** where the bad call was made.
It is the last instruction of the Lumberyard fatal-error teardown, a deliberate null write.

- **Crash record (private copy, SHA-256 `97f17df3...`).**
  `C:\ProgramData\Microsoft\Windows\WER\ReportArchive\AppCrash_NewWorld.exe_38aa24ad9f7fee3e8f12dcfca5956df847b89057_ce39eec2_45ba81dd-ccdb-41de-bee7-ca53dc96fef2\Report.wer`
  gives version `1.460.6033.60291`, Exception Code `c0000005`, Exception Offset
  `0x70b1742`, Fault Module `NewWorld.exe`. Windows Application event 1000
  (24/12/2026 10:57:12 local = 09:57:12Z, UTC+1) gives PID `0x7DF0` (32240) and path
  `D:\Games\New World Private\runtime\Bin64\NewWorld.exe`; event 1001 gives bucket
  `1541378576729124891`. The per-client log that belongs to this process is
  `.azoth/sessions/a-134425773440008574/Game.log` (not the fresh-A copy in the run
  folder): it logs the error banner at `09:56:41.283` and
  `C3DEngine::RegisterEntity should only be called on main thread.` at `09:56:41.284`.
- **Fault site on stock `30fe6461...`** (same bytes at file offset 118164784 in the
  private copy; verified with PowerShell byte reads of both executables):
  `0x1470b1730` is a 29-byte function:
  `sub rsp,28h; mov byte [rcx+8],1; mov rcx,rdx; call 0x147101c70;
  xor eax,eax; mov dword [rax],1; add rsp,28h; ret`.
  `0x1470b1742` is `mov dword ptr [rax],1` with `rax = 0`; the preceding call
  `0x147101c70` formats and writes `@Log@\error.log`. Its only caller is `0x14712eca0`
  (vtable slot at `0x1485e40d0 + 0x100 = 0x1485e41d0`), the fatal-error reporter that
  formats the message, prints the `*ERROR` banner, calls `OutputDebugStringA` /
  `MessageBoxA("Lumberyard Error")`, then calls `0x1470b1730` and `TerminateProcess(1)`.
  So the access violation is the shutdown path after the error, not the trigger.
- **Assertion site.** The string
  `C3DEngine::RegisterEntity should only be called on main thread.` is at
  `0x1485977a0`, referenced only at `0x146bfa5d5` inside `0x146bfa5a0`.
  `0x146bfa5a0` compares `[g_14a7bb460 + 0x128]` with `0x1472073c0()` (current
  thread id); on mismatch it calls `0x1406a8df0(message)`. `0x1406a8df0` formats the
  string and calls the logger/fatal slot `+0x100` with `%s` (the fatal reporter chain
  above). When the check passes, registration continues in `0x146ba39e0`.
  `0x146bfa5a0` is C3DEngine virtual slot `+0x130` (`0x148593dd8 + 0x130 = 0x148593f08`);
  `0x146b90a20` / `0x146b97a80` set that vtable at offset 0.

## Measured vs inferred

- Measured: fault offset, exception code, process id, the message string, the
  assertion/check function, the fatal reporter and its deliberate null write; identical
  bytes at the fault site in stock and private copies.
- Inferred: that the exact observed `FATAL ERROR` sequence went through
  `0x146bfa5a0 -> 0x1406a8df0 -> 0x14712eca0 -> 0x1470b1730`; the Game.log text and
  the static branches match, but no live stack was captured.
- Unknown (blocker): which client thread made the off-main-thread `RegisterEntity`
  call, and its caller. The WER event 1001 names its temporary dump
  (`...\WER\Temp\WER.44696d97-...tmp.dmp`), but that temp file is gone and
  `ReportArchive` holds only `Report.wer`.

## Server consequence

- The server owns presence state and emits one `0xa4` (`ClientAddEntryMsg` + actor GUID)
  plus record 90 on Present and one `0xa8` (`ClientRemoveEntryMsg`) on Absent; the
  client owns entity/slice registration and the thread it runs on. The 2026-12-24
  server log shows exactly one leave and one re-enter per observer, matching the
  non-crashing fresh-A sequence; there is no double-enter or wire-shape difference to
  fix on the server side.
- Invariant to keep: after a `0xa8` Absent, the next Present for the same actor is
  `0xa4` + record 90 again, never record 90 alone; per-observer presence is keyed by
  actor GUID and cleared on Absent. The smallest regression test is a two-client
  rejoin with a Frida probe on `0x146bfa5a0` recording thread id and return address
  (or Windows LocalDumps enabled) to identify the caller before any server change.
- What remains unknown and blocks a server workaround or a real fix: the off-main-thread
  caller (see pending-client-rejoin-crash). A new actor GUID for a reconnecting peer is
  only a hypothesis to test, not yet a contract change.