# Memory patches of the 1.400 client

Two patches deleted on 2026-12-23. Their addresses belong to build 1.400 and were not
checked on 1.460. The text below is each script's own description, copied without changes.
The code is in git: `git show 08083967:scripts/patch/<name>.py`.

## patch-portray-predicate

```text
Force the portrayal predicate FUN_146165f20 to always pass (return 1).

WHY (measured 2026-09-28, build 1.400). Portrayal (FUN_14178db00) calls this
predicate FIRST with the entity key; on 0 it only logs and returns, so no
GameSystemData is inserted and no actor is ever built. Live: 94 portrayals,
0 creates, and record-1's key (0xBF85314BBC4A951A, even, high32 != 0) fails
under EVERY version branch (v==1 needs high32==0, v==2 needs key%8==1 or odd).
The key is ambient state (slot+0x7f0), never set from the bundle, so the
local player can never pass without this patch.

The predicate's other callers are all offline-id checks on the same
portrayal/replication path; forcing 1 means "treat every id as
offline-capable". Table misses stay safe (they just skip).

Patch: 0x146165F89 `41 1B?? ` — the exact bytes are read live; we patch the
function ENTRY to `mov al,1; ret` (B0 01 C3) which is 3 bytes and safe:
  146165f20  push rbx        (53)
  146165f22  sub rsp, 0x30   (48 83 EC 30)
Patching entry: B0 01 C3 + NOP (4 bytes: 53 48 83 EC -> B0 01 C3 90).

Direct memory write (same technique as services/launcher/runtime-tools/patch-predicate-flag.py). Run AFTER
the game window exists, BEFORE entering the world. In-memory only, private
runtime only. Restore by restarting the game.

Usage:
  python scripts/patch-portray-predicate.py
  python scripts/patch-portray-predicate.py --revert
```

The description above says it patches the function entry. The code did something else: it
changed the fail return at `0x146165FA4` from `32 C0` (`xor al, al`) to `B0 01` (`mov al, 1`),
because the entry carried a jump that the script's comments attribute to Easy Anti-Cheat.

## patch-teardown-guard

```text
Skip the streaming-manager teardown that kills the freshly loaded world.

Measured live 2026-09-26 with Frida (`reverse/probes/client/frida-predicate-probe.py`), first
world attempt of a fresh process. The archived diagnosis in STATUS.md blamed the
virtual predicate `[*(pGame+0x60)+0x28]->vtable[0x88]`; that is WRONG:

    init-enter {'predicateArg': 0}      <- the predicate returns 0
    cleanup-enter {'frames': ['0x5a951c1', '0x644bafa', '0x1038fee', '0x646cfdd']}

`LoadContextAndLevel` (0x146448CD0) therefore never takes `jne 0x1464490e1`
(0x146448F72). The real `[ClientContext] Cleanup()` comes from the chain

    0x14646c720 -> 0x141038fe0 -> 0x14644b980 -> 0x145a95160

where 0x141038fe0 is the `streamingGDEManager` shutdown (the log line
`[streamingGDEManager] Shutting down and releasing regions`) and 0x14644b980
decides with a single guard:

    14644bad7  mov rcx, qword ptr [rsi + 0x1e0]   ; list begin
    14644bade  cmp rcx, qword ptr [rsi + 0x1e8]   ; list end
    14644bae5  je  0x14644bbd1                    ; EMPTY -> skip the teardown
    14644baeb  mov rcx, qword ptr [rcx]           ; first element
    14644baee  add rcx, 0x130                     ; its ClientContext
    14644baf5  call 0x145a95160                   ; ctx->failed = 1; Cleanup()

and 0x145a95160 does exactly the pair seen in Game.log:

    145a951a8  mov byte ptr [rbx + 0x1a2], 1
    145a951bc  call 0x146455e90                   ; ClientContext::Cleanup

The list is NOT empty during the world attempt, so the teardown runs and the
context that was just initialized dies in the same millisecond. Every later
state bundle is then dropped with
`HandleUnexpectedMessage skipping ReceiveStateBundle ... clientContext == nullptr`,
so the local player actor never appears: black screen, then
`connection_player_timeout` at ~120 s.

This patch turns the `je` into an unconditional `jmp` to the same target, so the
teardown is skipped for every element of that list. In-memory only, private
runtime only (no EAC) — see research/docs/EAC.md for the scoped ban. Restore by
restarting the game; nothing is written to disk.

Usage: python scripts/patch-teardown-guard.py
```
