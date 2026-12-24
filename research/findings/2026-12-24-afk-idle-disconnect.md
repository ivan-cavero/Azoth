---
id: finding-2026-12-24-afk-idle-disconnect
date: 2026-12-24
title: The 1.460 client ends the world at 1200 s of local idle time through its own AFK timer, not through a server lifetime or a transport failure
status: current
replaced_by:
evidence: [live, decompile, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: [0x1464218d0, 0x14642e590, 0x1410042a0, 0x141043770, 0x141050db0, 0x141037cc0, 0x14486d870, 0x140febf70, 0x141026150, 0x14486ac00, 0x14487d590]
cards: []
runs: [run-20261223-unpatched-soak, run-20261224-chunk-gap-soak, run-20261224-afk-activity]
source:
---

## What ends the 1.460 session (2026-12-24)

Confirmed build: `D:/Games/New World/Bin64/NewWorld.exe`, SHA-256
`30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`. All addresses
below are from this build; none is carried over from 1.400.

**Measured (runs):** an idle, unpatched client leaves the world at 20 min 0.008 s and
20 min 0.069 s after `player spawn succeeds / InGame`, with `ActorContainerDisconnect`
first, then `GameConnectionWrapper::Disconnect` and `Disconnected from REP`, and 1.1 s
later `Update state InGame to new state Disconnected`, `CGame exiting to main menu` and
`[ClientContext] Cleanup()` (`run-20261223-unpatched-soak`,
`run-20261224-chunk-gap-soak`). Changing the message chunk gap from 15.4 ms to 4.5 ms
did not change the 20-minute exit.

**Tested live afterwards:** the same server and an unpatched client that walked for one second
every 5 minutes was still in the world after 25 minutes (`run-20261224-afk-activity`). This
supports the idle timer. It does not show which address chain ran; that part is still read
from the code.

**Read in the code (decompile, 1.460).**

- The 1.460 teardown delegate is `0x1410042a0`, content-equivalent to the 1.400
  `FUN_141004100`. Action code 0 calls `IAuthManager::EndSession`; actions 1 and 2 call
  `CGame::ActorContainerDisconnect` (1.460 `0x1464218d0`, string `0x1484fe5b0`, call
  site `0x1410043d0`), clear `CGame+0x730`, then call `CGame` vtable slot +0x1d8
  (1.460 `0x141037cc0`, logs `CGame exiting to main menu` and calls
  `ClientContext::Cleanup`). In 1.400 this was `FUN_141004100` / `0x14100425F`; in
  1.460 the exit virtual call is at `0x1410043ff`.
- The delegate is queued only from `0x141043770` (CGameRequests slot +0x50, the
  request-disconnect method). It builds the action descriptor `0x149e86360` at
  `0x1410439a5`; its slot 1 is the thunk `0x141050db0` that tail-calls `0x1410042a0`.
  That descriptor has no other data xref. `0x141043770` pushes the action into the queue
  reached through `sub_1407a86d0` (queue at the per-thread object from
  `sub_141404a90()+0x80`), or stores the destination at `CGame+0xd90` when async unload
  is active (`0x141043770` uses `rsi+0xd68`, where `rsi = CGame+0x28`); CGame slot 63
  `0x141039180` later drains that stored destination through the same slot +0x50.
- The **20-minute caller** is the client tick function `0x14486d870` at call site
  `0x14486dc9d` (called from tick wrappers `0x14485e710` and `0x14485f740`). It is
  the AFK/idle tracker adjacent to the `ActionListComponentClientFacet_AFKWarning`
  handler `0x14487d590` (which uses the same UI helper `0x14486ac00` and UI tokens
  `@ui_pending_afk_disconnect` / `@ui_pending_afk_disconnect_description`).
- In `0x14486d870`:
  - `r12/lVar13 = 0x141026150()` returns the base of the 0x398-byte connection/settings
    object constructed by `0x140febf70` (registered by CGame slot 65
    `0x1410370d0`; also refers to `g_connectionStateTimeoutSec`).
  - That constructor stores f32 `1200.0` (`0x44960000`) at `+0x318` at
    `0x140fec275` and f32 `900.0` (`0x44610000`) at `+0x31c` at `0x140fec27f`.
  - `0x14486d870` reads a float `f = (*vtable+0x410)(object)->(*vtable+0x118)()`
    through the object at `(ActionList owner +0x98)` (`0x14486dc2f..0x14486dc47`).
  - If `f > 1200.0` it calls `0x140fc2240` and then calls CGameRequests slot +0x50
    with destination 1: `mov rax,[r15+0x28]; mov edx,1; lea rcx,[r15+0x28]; call
    [rax+0x50]` at `0x14486dc90..0x14486dc9d`, where `r15 = *(g_14a7bb460+0x60)` is
    CGame. That enters `0x141043770`, queues `0x1410042a0`, and ends the session.
  - If `900.0 < f <= 1200.0` it calls `0x14486ac00` with the remaining
    `1200.0 - f` and sets the warned flag; the message handler `0x14487d590` also
    feeds the server's `0x85b ActionListComponentClientFacet_AFKWarning` into that same
    UI helper.
  - The same function has an earlier, separate check using
    `now - *(this+0xAA8)`, globals `0x149f22060/0x149f221c8/0x149f22110`, and counter
    `this+0x1622` (`0x14486d982..0x14486da33`); that is the short ALC response warning
    path, not the 1200 s branch.

**ActorContainerDisconnect callers (1.460, 12) and disconnect-wrapper
`0x14642e590` callers (5).** Only `0x1410042a0` is the queued teardown delegate; the
20-minute lead into it is `0x141043770` from `0x14486d870`. The other direct
`ActorContainerDisconnect` callers are `0x141003ee0` (popup `Popup_OnDisconnection`
action), `0x141004178` (`CancelLoginQueue` action), `0x141005000` (auth EndSession
callback), `0x141019170` (`lc_retryConnect` console handler), `0x14103b340` and
`0x14644dbe0` (`OnConnectionFail` variants), `0x1410042a0` (delegate), `0x14640cb20`
(destructor), `0x1464258f0` (slot-44 tail jump), `0x146430140`
(`CGame::EditorResetGame`), `0x146469210` (async map unload), and `0x14647bfd0`
(delegate-shaped helper without the action code). The `GameConnectionWrapper::Disconnect`
callers are `0x141003ee0`, `0x14640e940` (destructor), `0x1464219d2` (inside
ActorContainerDisconnect), `0x146426f70` (new-connection setup), and `0x14643d830`
(connection state machine). `0x14643d830` contains state timeouts, but the only
20-minute constant/behavior found is the AFK branch above; no other caller carries a
1200 s clock.

**Our side (read in server code, not a cause).** The Rust gateway sends
`expiresIn: 7200` and JWT `exp: now_ms + 7_200_000`, fallback token
`+86_400_000` (`server/crates/everfall-gateway/src/routes/omni.rs`), and credentials
`expiration = now + 55 * 60` (`routes/credentials.rs`). The login ticket has
`IssueTime/GenerateTime` but no lifetime (`routes/queue.rs`). Gateway data files
`data/channel-azoth.json` and `data/worlds.json` have no 1200 s value. In
`server/crates/everfall-wire` and `everfall-world`, the only 1200s are
`DATAGRAM_CEILING = 1200` bytes and `RESEND_CEILING_MS = 1200` ms (300 ms doubling
ceiling), not lifetimes. Decoded wire bodies and state bundles contain no structured
LE/BE u16/u32/u64/f32 1200; the only varint `b0 09` hit is one two-byte coincidence in
the 46,404-byte spawn body. None of our replies supplies the AFK thresholds, which are
defaults in the client's own settings object.

**Guessed, not measured.** The float compared with 1200/900 is the client's local idle
("AFK") clock. Its source is the virtual chain
`ActionList owner +0x98 -> slot +0x410 -> slot +0x118`; the exact field or reset rule
was not named. By the UI tokens, the 0x85b AFK warning handler and the fact that the
server kept streaming while the idle client reached 1200 s, it is almost certainly local
player inactivity (no input/action that resets it), not network silence (a network
timeout would not be 1200 s and would not call RequestDisconnect cleanly). That
walking resets the inactivity clock fits `run-20261224-afk-activity`; the clock itself was not
read in memory. Also
`0x141037260` can copy `+0x318/+0x31c` from another settings object at runtime;
whether that ever changes the live 1200/900 defaults was not checked. The 1.400
gap-20-vs-gap-4 difference is not explained by this 1.460 path.

## Ranked hypotheses

1. **Client-side AFK idle timeout at 1200 s (high confidence, static + timing).**
   Evidence: `0x14486d870` compares an idle float to `1200.0f/900.0f` from
   `0x140febf70` and calls RequestDisconnect(1) (`0x141043770`) -> delegate
   `0x1410042a0` -> `0x1464218d0`; tracebacks/strings match AFK warning UI. Makes no
   contradiction with any 1.460 measurement. What contradicts it: the reset source of the
   float is unproven, the thresholds can be copied by `0x141037260`, and the 1.400
   chunk-gap A/B remains unexplained.
   Cheapest live test (one variable): the same unpatched idle soak, one client, same
   server/gateway, but move/act on the client for ~1 s every 5 minutes (no memory patch,
   no server change), and run 25 minutes. Refuted if the client still logs
   `ActorContainerDisconnect` at 20:00 after `InGame`; confirmed if it stays past 21 min.

2. **A 1200 s lifetime sent by our gateway/world-entry (low; checked and not found).**
   Evidence against: gateway sends 7200 s/55 min/24 h values, no 1200 s in data files,
   registration/world code, or decoded fixtures; the client reads its own `0x140febf70`
   defaults and triggers on a local float. No contradiction from live data. Cheapest test:
   send a server->client `0x85b ActionListComponentClientFacet_AFKWarning` early with a
   long remaining time and bool false (one added message); the handler `0x14487d590` only
   calls the UI helper `0x14486ac00`, so it should not prevent the exit; if it did, the
   local-timer reading would be refuted. (Not tested; handler inspection suggests no
   reset.)

3. **ALC/InGame response watchdog (`0x1464470d0` or the first ALC check in
   `0x14486d870`).** Refuted: those thresholds are seconds/short intervals (2 s / 15 s
   family and 30 s state timeout), the first check uses `this+0xAA8` and
   `0x149f221c8/0x149f22110`, and the same function's AFK branch reaches the exact
   1200 s value; no `State(InGame) is timeout` line appears in the soak logs. Cheapest
   test would be irrelevant; changing the chunk gap already left 20:00.069 unchanged.

4. **REP transport failure or server-initiated disconnect.** Refuted: the Game.log order
   puts `CGame::ActorContainerDisconnect` before `GameConnectionWrapper::Disconnect`
   and `Disconnected from REP`, no `transportError`/`OnConnectionFail`, and the
   server kept emitting through the disconnect second. A client-side clean
   RequestDisconnect matches the log; a server close would not.

5. **Another direct ActorContainerDisconnect caller or wrapper caller.** No other caller
   has a 20-minute deadline; `0x14643d830`'s state timeouts are not 1200 s, the
   OnConnectionFail/popup/console/EndSession/editor/map-unload paths require a different
   event first or have a different log/state signature.

## Not tested

- Which inputs other than walking reset the timer.
- Which field/value resets the `+0x410 -> +0x118` idle float, and whether any server
  message (including `0x15db ActionListComponentClientFacet_DEBUG_SetAfkTimer`, a
  server->client debug message) can reset or raise it.
- Whether `0x141037260` overwrites the 1200/900 defaults live.
- Any 1.400 comparison beyond using its addresses as content-search hints; its
  conditional chunk-gap behavior was not re-analysed.

## Proposed changes (not applied)

- Do not add a 1200 s lifetime to the gateway or world-entry replies; none our side sends
  matches the 20-minute exit.
- No fix is needed for a player who moves. Long unattended tests must move the character at
  least once every 15 minutes, before the warning threshold.
