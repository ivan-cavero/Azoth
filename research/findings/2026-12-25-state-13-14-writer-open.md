---
id: finding-2026-12-25-state-13-14-writer-open
date: 2026-12-25
title: State 13 to 14 is gated on wrapper+0x382 and the log at 0x14644bbb6; its writer is still open
status: current
replaced_by:
evidence: [decompile]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x651, 0x8]
functions: [0x14644b330, 0x145a934f0, 0x146461030, 0x145a916f0, 0x145aa0b30, 0x145a934a0, 0x145a934b0, 0x145a934c0, 0x145a934d0, 0x145aa3520, 0x14646e720, 0x14643fa70, 0x14644c540, 0x146cd6dc0, 0x146d0d220, 0x140546550, 0x140546a00, 0x145dbbfd0, 0x146c61e70, 0x143dd7c80, 0x14752f310]
cards: [flow.world-entry.rung.spawn]
runs: []
source: static analysis of build 30fe6461 round 3
---

## Measured

Build 30fe6461, stock NewWorld.exe SHA-256
30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033.
All addresses are VAs of that build.

### State 13 to 14 transition

- The state machine 0x14644b330 indexes jump table g_14644bd6c by **state - 1**
  (v1 = state ^ 0x80000000; v3 = v1 + 0x7fffffff). Entry 12 (state 13) is
  0x14644bb7d; entry 13 (state 14) is 0x14644bc6c.
- State 13 path: 0x14644bb7d `lea rcx,[rbx+0x130]`; 0x14644bb84 `call 0x145a934f0`;
  test al; if zero jump to 0x14644bc6c. If nonzero: 0x141026220() nonzero, then
  vfunc [rdx+0x30] nonzero; log "GameConnectionWrapper: player spawn succeeds, in game"
  (string 0x1484ffee8) at 0x14644bbb6; if state != 0xe, 0x14644bc03
  `call 0x146461030(rbx,0xe)` and 0x14644bc08 `mov dword ptr [rbx+0x1530],0Eh`.
- Getter 0x145a934f0 is `movzx eax, byte ptr [rcx+0x252]; ret`. It is called only
  from 0x14644b330 (site 0x14644bb84, callers index partial). With rcx = rbx+0x130,
  the flag is carrier base wrapper+0x130 offset +0x252 = **wrapper+0x382**.
- Carrier getters/setters measured: 0x145a934a0 (cmp [rcx+0xA0],2), 0x145a934b0
  (cmp [rcx+0xA0],0), 0x145a934c0 ([rcx+0xA0] in 1..2; caller 0x14646e720),
  0x145a934d0 (cmp [rcx+0xE0],2), 0x145a916f0 (movzx [rcx+0xBC8]), 0x145aa0b30
  (mov byte [rcx+0xBC8],1; caller 0x14645d920). 0x145aa3520 is a carrier method
  using +0xB0, +0xCB8, +0xDF8, +0xC3C, +0xE00, +0xCB0, +0xCA8, +0xDD8, +0xB84.

### Store scan for the writer

- .text byte scan: 0x52 0x02 0x00 0x00 (=0x252) occurs 286 times; 0x82 0x03 0x00 0x00
  (=0x382) occurs 73 times.
- `mov` stores with disp 0x382: mov byte [rax+0x382],1 at 0x146cd73d5 in 0x146cd6dc0;
  mov byte [r15+0x382],1 at 0x146d0d276 in 0x146d0d220; mov [rsi+0x382],al at
  0x1405469a6 in 0x140546550; mov [rdi+0x382],r8b at 0x140546c4c in 0x140546a00;
  word stores mov [rdi+0x382],ax at 0x143ed8622, 0x143edb84f, 0x145bcbf52,
  0x145bcc09c, 0x145bdbfaf. No or/and/xor/add/sub/inc with mem:disp=0x382 hits.
- `mov` stores with disp 0x252: mov byte [rbp+0x252],1 at 0x143dd815e in 0x143dd7c80
  (stack object); mov byte [rbx+0x252],1 at 0x1473ee772 in 0x1473ee6d0 (Wwise
  SoundSeedWoosh, from earlier finding); mov byte [r14+0x252],1 at 0x1475308d3 in
  0x14752f310; 13 register stores at 0x140f4c8a2, 0x140f8044c, 0x142fe003a,
  0x142fe0435, 0x142fe0690, 0x142ffce6d, 0x143fe2788, 0x143fe2b07, 0x145dbc132,
  0x146c62118, 0x14752748e, 0x147527851, 0x147527b12.
- Computed offsets: lea reg,[reg+0x252] only 0x142ffce94 (0x142ffce66); lea
  reg,[reg+0x382] none; add reg,0x382 only 0x145b59f34 (fn 0x145b59e87) and
  0x145c750df (fn 0x145c74ff0); add reg,0x252 none.
- Regions: no literal disp32 0x382 in 0x1463e0000-0x1464a0000 (wrapper code);
  in 0x145a80000-0x145ab0000 the only disp32 0x252 is the getter at 0x145a934f3.

### Candidates checked and discarded as writer (not matched to wrapper)

- 0x146cd6dc0: Node chunk parser ("Unknown version ... of Node chunk").
- 0x146d0d220: allocates 0x1050, vtable g_1485a87f0, sets +0x380/+0x382/+0x383,
  copies "From Sandbox" (string 0x1485b1218) to +0x3a0; size below state +0x1530.
- 0x140546550 / 0x140546a00: class with vtable g_147f02bc8; +0x380 word/bytes and
  +0x384; 0x140546a00 clears +0x382, 0x140546550 copies it.
- 0x145dbbfd0: GridMateAllocatorMP init; word [rcx+0x250]=0 then byte
  [rcx+0x252]=byte [rdx+0xa0], SRWLock at +0x2b8.
- 0x146c61e70: constructor zeros 0xa78 bytes and sets word +0x250, byte +0x252=0
  (size below +0x1530).
- 0x143dd7c80: writes +0x252 on a stack frame (rbp), not an object.
- 0x14752f310: writes [r14+0x252]=1 while parsing "type" (string 0x65707974).

### Correction

The client-functions record `player_spawn_succeeds_path` gives function 0x14644a070.
function_at places 0x14644a070 inside 0x146449f90 (LoadContextAndLevel, end
0x14644a44a, offset 224). The spawn-success string xref (0x1484ffee8) is 0x14644bbb6
inside 0x14644b330. The state machine 0x14644b330 is the function that logs and
moves state 13 to 14.

## Inferred

- The writer of wrapper+0x382 (carrier+0x252) is not a literal disp32 store in the
  wrapper class region (0x1464xxxx) nor in the carrier method region found
  (0x145a80000-0x145ab0000). It is likely reached through a computed pointer or
  through the spawn bundle path (0x14643fa70 is the ReceiveStateBundle handler;
  0x14644c540 is its callee, which calls 0x1463f2f60, 0x146425520, 0x14143e290);
  no causal link from 0x08 to the byte was proved.

## Not tested

- No live watchpoint was run on this round.
- The two add reg,0x382 functions (0x145b59f34 add site in 0x145b59e87, 0x145c750df
  add site in 0x145c74ff0) and 0x142ffce66 were not decompiled further.
- The store that sets wrapper+0x382 during a normal entry is unknown; whether it is
  the 0x08 spawn bundle, another record, or a timer/callback is not measured.

## Server consequence

- The client owns state 13 to 14: it must see wrapper+0x382 (carrier+0x252) nonzero
  and the local-player object from 0x141026220()/[vtable+0x30] nonzero. The server
  cannot fake the state transition; it must deliver whatever makes the client set
  the byte (the spawn bundle is the current candidate, pending) and keep the ladder.
- Invariant: 0x651 advances 12 to 13; state 13 then waits for the byte and the local
  player; a load-screen dismissal (max 45 s) is not InGame. The smallest regression
  probe is a normal entry with a watchpoint on wrapper+0x382 to name the exact PC.
- Unknown and blocking a perfect server model: the writer of wrapper+0x382; link
  pending-loading-stuck. The server currently has no way to assert the byte; proper
  implementation needs the exact record/field that sets it (next experiment:
  watchpoint on wrapper+0x382 during entry, EAC off).
