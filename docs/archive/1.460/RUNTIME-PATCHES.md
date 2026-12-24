# Runtime patches of the 1.460 client

The old launch path (`Start-NwPrivate.ps1` and `services/launcher/runtime-tools/`) changed the
private client in memory after launch. `efm` applies none of these patches. The only change it
needs is the DTLS patch on disk (`efm install patch`).

The text of each section is the script's own description, copied without changes. Paths and
commands in it are historical. The code, with the exact bytes of every site, is in git:
`git show 03edb7fb:services/launcher/runtime-tools/<name>.py`.

## What the launcher script had measured

From the comments of `Start-NwPrivate.ps1`:

- 2026-11-09: attaching Frida 5 s after `OnCampfireLoginComplete` killed the client. Attaching
  45 s or 4 minutes after it did not.
- 2026-11-09: patching while the client was still loading ended at the start of D3D12.
- 2026-10-07: the client finds `Game.log` and its saved data through the Windows known-folder
  API and ignores `LOCALAPPDATA` and `APPDATA`.
- The client empties `Game.log` at every launch.
- 2026-10-22: a running client keeps `steam_api64.dll` open, so copying it again fails.
- 2026-10-22: forcing the spawn ladder killed the client 34 s after launch.
- It launched the game with `EOS_USE_ANTICHEATCLIENTNULL=1` and the argument `+lc_listWorlds`.

## build_sites

```text
Build-scoped patch sites and the byte check every memory patch shares.

Every VA in this directory is valid for exactly one client build (AGENTS.md:
"Identify the exact client build before relying on an address or offset").
Two rules keep a stale address out of a live process:

* a site is looked up by the SHA-256 of the executable, never by a bare global
  constant, so an unknown build stops the tool instead of patching a guess;
* every site carries the exact bytes that must be there before the write, and
  a read compares them first, so a site that moved refuses the patch instead of
  corrupting a function.

`--check` in each tool uses this module to read the private executable ON DISK
and report site, expected bytes and current bytes without starting the game.
This module only ever reads files; it never opens the game process.

Derivation history lives beside each site in the tools themselves and in
`reverse/tools/bytepat.py`, whose named anchor patterns re-derive a site from a
stable neighbouring instruction instead of from its old address.
```

## frida-anticheat-patch

```text
Patch the ClientSDK anticheat gate (Frida, OUR runtime).

The client disconnects with `Errors::connection_server_requires_anticheat`
immediately after the V3 handshake. Interceptor.attach/replace on these
sites did NOT fire (2026-09-18 live: error still 6ms after socket up
with the hooks loaded). Byte-patch like frida-trust-patch.py: the
patched opcodes persist after detach.

Ten sites. Each is listed with the ORIGINAL bytes that must be there before the
write; a site whose bytes do not match is reported as `mismatch` and the tool
exits non-zero instead of claiming success (it used to print "applied" with all
ten sites mismatched).

  1-2. ClientSDK vtable anticheat getters (build 1.400 → 1.460, both moved
       +0x1130):
       FUN_145A8DDD0 → FUN_145A8EF00  entry `40 53 48`
           OmniSDK session status, then [obj+0x25c]; returns 1 when the SDK is
           up AND [obj+0x25c]==0. Patched to `mov al,1; ret`.
           Corpus 145a8ef00-145a8ef2a confirms both reads.
       FUN_145A8DE00 → FUN_145A8EF30  entry `48 8B 89` (mov rcx,[rcx+0x228])
           thunk: if [obj+0x228] jmp [[obj+0x228]]+0x90, else al=1.
           Patched to `mov al,1; ret`. The 1.460 bytes are the documented 1.400
           shape verbatim (offset 0x90 decoded from the bytes).
  3.  OmniSDK session status, build 1.400 FUN_1479B61E0 → FUN_1479B7820,
      entry `48 89 5C 24 08`. Returns 100 ("SDK not initialized." /
      session.cpp) when the SDK is down, else a session state. Patched to
      `xor eax,eax; ret` = "fine". Corpus 1479b7820-1479b79d7.
      Confirmed by the preserved caller: the 1.460 getter above calls
      0x1479B7820, exactly as the 1.400 getter called the session status.
  4-9. FUN_146193620 → FUN_1461948e0: six `sete [rbp+0x6f]` after
      `cmp ecx, 0x102`. Each stores 1 whenever the JSON value is a bool
      (type 0x102), including JSON `false`. Force every stored byte to 0.
      The 1.460 function is the one that reads the `enable-anticheat` key
      (strings at 0x1484CC640 / 0x1484CC658), and the six sites keep their
      1.400 relative spacing exactly (0xE1, 0x1C4, 0x1BD, 0x4DA, 0xDD).
  10. FUN_1444F5700 → FUN_1444F6840: official skip is `this[0x130]=1; ret` when
      the global+0x244/245/246 flags are set. That path means "EOS is not
      running". Combined with enable-anticheat stored 0, ClientSDK
      must not demand an anticheat session. Without the S3/store fix
      this is the SAME encoding as the resolve-fail path and still
      raises @mm_csdkerr_server_requires_anticheat.
      Corpus 1444f6840-1444f6972 shows the three global flag reads and the
      `this[0x130] = 1; return` in the same order as 1.400.

All sites were re-derived on 2026-10-22 for build 30fe6461 with the named
anchors in `reverse/tools/bytepat.py` (anticheat-impl, anticheat-thunk,
omnisdk-session-status, anticheat-json-bool, eos-skip-entry) and confirmed in
the corpus, never from the old addresses: `0x145A8DDD0`, `0x1479B61E0`,
`0x1461936E3` and `0x1444F5700` all land inside different instructions in 1.460.

Usage:
  python services/launcher/runtime-tools/frida-anticheat-patch.py          # attach, patch, detach
  python services/launcher/runtime-tools/frida-anticheat-patch.py --check  # static, no game
  python services/launcher/runtime-tools/frida-anticheat-patch.py --stay   # keep the session open
```

## frida-eos-stub

```text
Stub the EOS AntiCheat ClientSDK resolver (Frida, OUR runtime).

The ClientSDK resolves every `EOS_AntiCheatClient_*` export through one
resolver function: `FUN_1444f79e0` on 1.400, `FUN_1444f8b20` on 1.460. EOSSDK.dll
is not loaded on the private runtime, so GetProcAddress fails and registration
dies as `@mm_csdkerr_server_requires_anticheat` / `@eos_unknown_error` 4 ms after
the REP socket comes up.

This replaces the resolver: every Get*Interface / Create slot returns a fake
handle; BeginSession/EndSession/Initialize/Tick return EOS_Success (0). The
script MUST stay attached (NativeCallbacks die on detach).

BUILD IDENTITY (2026-11-09). The resolver is looked up by the SHA-256 of the
executable and its prologue is byte-checked before the replace, so a build that
moves the function stops this tool instead of writing into the wrong instruction.
The 1.400 VA `0x1444F79E0` is deliberately NOT a row here: on 1.460 those bytes
are a `call qword [rip+0x39d2a1a]` inside another function, and replacing that
instruction killed the client at `Initializing Render Module RenderD3D12`
(0xc0000005, ntdll+0x166447, measured 2026-11-09). A 1.400 lab would have to
re-derive its prologue from the corpus before adding the row.

The transform-registration and slice-probe hooks that used to live in this file
were all 1.400 VAs. On 1.460 every one of them lands mid-instruction (measured
2026-11-09), so they are gone; their measured results stay in
`research/atlas/client-functions.json`.
```

## frida-rep-force-ladder

```text
Force GameConnection past WaitingForActorGameConnection (Frida).

After V3 the client sits in state 0xB until carrier[+0xA0]==2
(FUN_145a92370). CLOCK_SYNC keepalives stop the 10s ClientSDK
disconnect but the 2 min connection_game_timeout still fires
(Game.log 2026-09-18 20:23:49). These three getters are the
11→12→13 ladder:

    0x145A92370  [carrier+0xA0]==2     actor game connection
    0x145A905C0  [carrier+0xBC8]       spawn point found
    0x145A923C0  [carrier+0x252]       player spawn

Byte-patch each to `mov al,1; ret`. Patches persist after detach.
```

## frida-trust-patch

```text
DTLS verify-bypass: patch the game's cert pinning in memory (Frida).

The client's DTLS layer enforces OpenSSL validation against an EMBEDDED
self-signed `CN=New World` cert, so no CA we control can ever validate the
REP handshake. The verify path is selected by one conditional jump; forcing
it unconditionally selects the permissive callback (always-trust).

Site (VERIFIED byte-identical on build 1.400.6031.6004151 — see
docs/archive/1.400/REP-PROTOCOL.md and `bytepat.py dtls-verify`):

    1.400  0x145dce8ad: 48 83 BF 88 02 00 00 00   CMP qword ptr [RDI+0x288], 0
    1.400  0x145dce8b5: 0F 84 19 01 00 00         JZ  0x145dce9d4   <- patch here
    1.460  0x145dcf9ed: 48 83 BF 88 02 00 00 00   CMP (same bytes)
    1.460  0x145dcf9f5: 0F 84 19 01 00 00         JZ  (same bytes, moved +0x1140)
    patched:           E9 1A 01 00 00 90         JMP (identical on both builds)

The instruction did not change between builds; only its address moved. The 1.460
site was re-derived with `python reverse/tools/bytepat.py dtls-verify`, which
keys on the stable CMP that precedes the JZ, and then read back.

If the private exe already carries the patch ON DISK
(`scripts/patch-dtls-disk.py apply`), this script exits without attaching: there
is nothing left to do in memory, and the probe-free path is the one that reaches
InGame. Re-derive with `python reverse/tools/bytepat.py dtls-verify` before
trusting the VA on a newer client.

Usage:
  python services/launcher/runtime-tools/frida-trust-patch.py          # attach
  python services/launcher/runtime-tools/frida-trust-patch.py --spawn  # spawn private exe
  python services/launcher/runtime-tools/frida-trust-patch.py --revert # restore bytes
```

## patch-exit-to-menu

```text
Stop the client's 20-minute "exit to main menu" delegate from leaving the world.

WHY. Measured live 2026-10-11: a clean session reaches `player spawn succeeds` and
then, at **20 min 0.4 s** exactly, logs

    [Game] CGame exiting to main menu
    [ClientContext] Cleanup()

with `transportError` 0 and `ActorContainerDisconnect` 0 — a clean logout, not a
network failure. It is armed at the spawn transition and fires on a tenth of a
second, so it is a deadline, not a watchdog.

The prior patch (`reverse/probes/client/frida-patch-exit-once.py`) NOPed
`0x141004230` and **did not stop the exit**. The static pass
(`.azoth/night/subagent-20min-exit-real-path.md`) explains why: `0x141004230` is
one statement inside the teardown delegate `FUN_141004100`, not the teardown.
After it, the same call continues to the statement that actually leaves the
world:

    141004230  e8 ...            call CGame::ActorContainerDisconnect   <- old patch
    14100425F  ff 90 d8 01 00 00 call qword ptr [rax + 0x1d8]          <- the real exit
                                     -> FUN_141037b20 (logs "exiting to main menu"
                                        and calls ClientContext Cleanup())

NOPing `0x141004230` therefore removed only the `ActorContainerDisconnect` log
line; the delegate fell straight through to the exit virtual — exactly the
refuting Game.log (`ActorContainerDisconnect` 0, `exiting to main menu` 1,
`Cleanup()` 1, same 20:00.4 timing).

This patch NOPs the six bytes of the exit virtual call. The preceding
disconnect notification and the `conn+0x730` free still happen (harmless).

This is the same class of in-memory, private-runtime sandbox affordance as
`patch-timeout-watchdog.py`, not a protocol fix: the proper fix is to satisfy
whatever the server is supposed to send to keep the session alive. Restore by
restarting the game. Private runtime only (no EAC).

Usage:
  python services/launcher/runtime-tools/patch-exit-to-menu.py
  python services/launcher/runtime-tools/patch-exit-to-menu.py --revert
  python services/launcher/runtime-tools/patch-exit-to-menu.py --timeout 240
```

The description gives the 1.400 address. On 1.460 (`30fe6461...`) the call is at `0x1410043FF`,
0x1A0 further on, with the same bytes. `ff 90 d8 01 00 00` occurs 156 times in that image, so
the site was found by its neighbours, each of which occurs once: `48 8b 01 33 d2` before it and
`83 3b 02` after it. No run with this patch on 1.460 is recorded here. Deleted on 2026-12-24;
the code is in git: `git show 92cf1499:services/launcher/runtime-tools/patch-exit-to-menu.py`.

## patch-predicate-flag

```text
Give ClientContext::Initialize the "ok" flag it needs to not self-clean.

WHY (measured, not guessed). LoadContextAndLevel (1.400 0x146448CD0, 1.460
0x146449F90) reads a virtual predicate three times and feeds the FIRST result to
Initialize as its 7th argument:

    1.460  14644a14c  call qword ptr [rdx + 0x88]   ; predicate (receiver = pGame+0x28)
    1.460  14644a152  movzx ebx, al                 ; ebx = result1
    ...
    1.460  14644a18a  mov byte ptr [rsp + 0x30], bl ; -> 7th arg of Initialize
    1.460  14644a1a8  call 0x14171c670              ; ClientContext::Initialize

Inside Initialize the flag is the ONLY thing between the "Initialize()" log and
the "Cleanup()" log:

    1.460  14171c851  cmp byte ptr [rsp + 0x110], 0   ; == the caller's [rsp+0x30]
    1.460  14171c859  jne 0x14171c863                 ; NON-ZERO -> skip
    1.460  14171c85b  mov rcx, rdi                    ; rdi = the context argument
    1.460  14171c85e  call 0x1416841c0                ; logs "Cleanup()" on the SAME ctx

Measured live with Frida (reverse/probes/client/frida-predicate-probe.py, first world attempt
of a fresh process): the predicate returns 0. So Initialize takes the cleanup
branch on the context it was just handed, and every later state bundle is
dropped with `clientContext == nullptr` — black screen, no local player actor,
`connection_player_timeout` at ~120 s.

THE ARCHIVED PATCH IS INVERTED. scripts/patch-context-gate.py wrote
`31 DB 90` (xor ebx, ebx) at 1.400 0x146448E92, i.e. it FORCES the flag to 0 —
the exact value that triggers the self-cleanup. That is why "forcing the
predicate did not stop the cleanup" (its own header admits it): it was forcing
the wrong value.

The third predicate call must ALSO be neutralised, because the same getter on
the same object is read again right after Initialize and a non-zero there takes
the failure branch:

    1.460  14644a227  call qword ptr [rax + 0x88]   ; predicate again
    1.460  14644a230  test al, al
    1.460  14644a232  jne 0x14644a3a1               ; non-zero -> failure branch

So both sites are patched:

  1. `0F B6 D8` (movzx ebx, al) -> `B3 01 90` (mov bl, 1 ; nop)
     Initialize receives "ok" and initialises instead of cleaning up.
  2. `0F 85 69 01 00 00` (jne) -> six NOPs
     the failure branch can never be taken.

HOW THE 1.460 SITES WERE RE-DERIVED (2026-10-22). Both sites moved; the old
addresses land inside unrelated instructions in 1.460. Neither was guessed from
a byte pattern alone:

  * site 1 anchors on `call [rdx+0x88]; movzx ebx, al; movzx edi,[r13+0x180]`
    (`bytepat.py predicate-flag-1`), a single hit in 1.460 .text at
    0x14644A14C, with the patch site six bytes later. The corpus function
    146449f90-14644a44a reads the predicate as `(**(code **)(*plStackX_18 +
    0x88))(plStackX_18)`, stores it, passes it as the 7th argument of
    `FUN_14171c670`, and the very next source line loads `param_1 + 0x180`,
    which is the `movzx edi,[r13+0x180]` the anchor matched.
  * site 2 anchors on `call [rax+0x88]; mov rcx,r13; test al,al; jne`
    (`bytepat.py predicate-flag-2`), unique at 0x14644A227, 11 bytes before the
    patch site — and the jne's rel32 is still `0x169`, exactly as on 1.400, so
    the two endpoints of the jump are the same two instructions.

Direct memory write (no Frida: its Interceptor raced during startup). Run AFTER
the game window exists. In-memory only, private runtime only (no EAC) — see
research/docs/EAC.md for the scoped ban. Restore by restarting the game.

Usage:
  python services/launcher/runtime-tools/patch-predicate-flag.py            # apply
  python services/launcher/runtime-tools/patch-predicate-flag.py --revert   # restore bytes
  python services/launcher/runtime-tools/patch-predicate-flag.py --check    # static, no game
  python services/launcher/runtime-tools/patch-predicate-flag.py --timeout 240
```

## patch-spawn-gate

```text
Force the 4th spawn gate (13->14) — direct memory write, no Frida.

Frida's Interceptor crashed the client during startup races
(c0000005 in frida-agent.dll, WER 2026-09-19 20:20). For a fixed
byte-patch we do not need Frida at all: VirtualProtectEx + WriteProcess
Memory from this stdlib script does it deterministically.

What is patched — the `case 0xd:` arm of the GameConnection state machine
(1.400 FUN_14644xxxx, 1.460 FUN_14644b330, corpus range 14644b330-14644bda4):

    1.460  14644bba0  call 0x141026220       ; singleton manager
    1.460  14644bba4  mov rdx, [rax]
    1.460  14644bba7  mov rcx, rax
    1.460  14644bba9  call qword ptr [rdx+0x30]  ; returns [mgr+8] (NULL: the
                                           ; replica stream never created
                                           ; the local player entity)
    1.460  14644bbad  test rax, rax    <- NOP x9 (test + je)
    1.460  14644bbb6  ... falls through -> FSM transitions 13->14

The getter body stays intact (600+ callers). Run AFTER the game window
exists (the watch flow calls it once the process is mapped).

HOW THE 1.460 SITE WAS RE-DERIVED (2026-10-22). `0x14644A8ED` is inside an
unrelated instruction in 1.460. The anchor is the gate's own shape,
`call [rdx+0x30]; test rax,rax; je <rel32>; lea rdx,[rip+..]`
(`bytepat.py spawn-gate-13-14`): a single hit in 1.460 .text at 0x14644BBA9,
and the patch site is 4 bytes later. The bytes of the patched instruction pair
are unchanged from 1.400 (`48 85 c0 0f 84 b6 00 00 00`). The corpus
confirmation is semantic: FUN_14644b330 switches on `[conn+0x1530]`, its
`case 0xd:` calls the player-spawn getter (0x145A934F0, the third ladder getter),
then the singleton's `[vtable+0x30]`, and only advances the state to 0xe when
that returns non-zero — which is exactly what NOPing the test/je forces.
```

## patch-timeout-watchdog

```text
Stop the client's InGame state watchdog from tearing the world down.

WHY. Once the replay stream ends, the client sits in the `InGame` state and a
per-state watchdog counts intervals in which the message the state expects did
not arrive. Measured live 2026-09-27 with a Frida probe on that function:

    call  state  f18  f1c
     364     14    1    1     <- f18 reached its limit ([descriptor+0x10])
     365     14    1    2
     ...
     373     14    1   10
     374      0    0    0     <- f1c hit 10 -> timeout -> Disconnected

and Game.log reports it as

    [GameConnection] State(InGame) is timeout : frames 10, currentTimeoutIntervalCount 1
    [ERROR] GameConnection: Report Error: Reason: Errors::connection_ingame_timeout
    [ERROR] Game: JavelinGame::OnConnectionFail: Reason: Errors::connection_ingame_timeout

The disconnect is retryable (`shouldRetryConnect=true`), so the client
re-enters the world every time — but it drops out every ~58 s, which makes the
world unplayable.

The reporting site is a single two-byte instruction:

    1.400  146445ef5  xor eax, eax
    1.400  146445ef7  mov qword ptr [rbx + 0x18], rax   ; reset both counters
    1.400  146445efb  mov al, 1                         ; <- return TRUE = timed out
    1.400  146445f0c  32 c0                            ; the other path: f1c++

    1.460  1464471af  xor eax, eax                    (same six-byte run,
    1.460  1464471b1  mov qword ptr [rbx + 0x18], rax   moved +0x11BA)
    1.460  1464471b5  mov al, 1                         ; <- patch here
    1.460  1464471c5  ff c0 / 89 43 1c / 32 c0        ; f1c++ / return false

Patching `mov al, 1` to `mov al, 0` keeps the bookkeeping (the counters still
reset) but never reports a timeout, so the state machine no longer forces a
disconnect. This is the same class of in-memory, private-runtime patch as
`patch-predicate-flag.py`; it is a sandbox affordance, not a protocol fix — the
proper fix is to keep sending the messages the InGame state expects, which is
what `rep.py`'s post-replay heartbeat (`AZOTH_REPLAY_HEARTBEAT`) starts doing
(it already stretched the window from ~44 s to ~58 s).

HOW THE 1.460 SITE WAS RE-DERIVED (2026-10-22). Not from the old address: in
1.460 `0x146445EFB` is the middle of an unrelated `lea`. The anchor is the
counter reset itself, `33 C0 48 89 43 18 B0 01`, which is a single unique match
in the whole 1.460 .text (`bytepat.py watchdog-return`), and the function that
contains it, `FUN_1464470d0`, is the watchdog: it logs
`State(...) is timeout : frames ...` and resets `[tracker+0x18]`/`[+0x1c]`
before returning 1 (corpus `reverse/builds/30fe6461.../corpus`, shard block
1464470d0-1464471de).

Restore by restarting the game. In-memory only, private runtime only (no EAC)
— see research/docs/EAC.md for the scoped ban.

Usage:
  python services/launcher/runtime-tools/patch-timeout-watchdog.py           # apply
  python services/launcher/runtime-tools/patch-timeout-watchdog.py --revert  # restore bytes
  python services/launcher/runtime-tools/patch-timeout-watchdog.py --check   # static, no game
  python services/launcher/runtime-tools/patch-timeout-watchdog.py --timeout 240
```
