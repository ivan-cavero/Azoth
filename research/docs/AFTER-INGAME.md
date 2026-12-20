# After InGame: what the client asks for and what keeps it alive

Client build 1.460.6033.6024067 (installed `30fe6461…`, private copy `97f17df3…`).
Evidence: `.azoth/logs/runs/run-20261203-python-ms/` (Python world, `t_ms` timestamps,
`InGame` + 26 `Slice:` lines) and `.azoth/logs/runs/run-20261203-envelope-ahead/` (Rust,
`InGame`, 0 `Slice:`, 4 `State(InGame) is timeout`). Every row says measured or inferred.

## 1. What keeps InGame alive

| Fact | Evidence | Word |
| --- | --- | --- |
| `FUN_1464470d0` is a generic per-state timeout: it counts intervals and frames against the state's configured limit and logs `State(%s) is timeout : frames 10, currentTimeoutIntervalCount %d` | `reverse/builds/30fe6461…/functions/1464470d0-1464471de.c` | measured (decompile) |
| Its one caller `FUN_14643f760` passes, for state `0xe`, a timestamp from the connection object (`[ctx+0x1000]`, vtable `+0xd0`); every other state passes the state-entry time (`ctx+0x1538`) | `…/functions/14643f760-14643fa64.c` | measured (decompile) |
| So in that state the clock is "time since the connection last saw activity", not "time in state" | follows from the two rows above | inferred |
| Python: 0 timeouts in 90 s; it streams replicated state (`0x08`) continuously (466 replayed bundles + a 387-bundle state loop) | python-ms run | measured |
| Rust: a timeout every 30 s; it sends the `0x15d` ping and the `SM_CLOCK_SYNC` keepalive each second and only ONE `0x08` | envelope-ahead run | measured |
| Therefore the ping and the keepalive are not the activity the timer reads; replicated state is the leading candidate | the contrast above | inferred; name vtable `+0xd0` to close it |

The `InGame` timeout is patched to never disconnect (`patch-timeout-watchdog.py`), so this is
not what blocks play today. It is what a real server must satisfy without a patch.

## 2. The world itself

In `run-20261203-python-ms/Game.log:744-769`, all 26 remote-player lines say
`Couldn't get Transform component on the slice!` for `slices/remoteplayer.dynamicslice`.
These warnings show a failed lookup. They establish neither a visible body nor a mapping
from a particular message to a remote actor. The Python run replayed 466 state bundles;
the Rust run above sent only the local player's nine-fragment record.
A world needs the server to own and send the entities around the player, under interest
management. This is the largest piece of work and the core of an authoritative server.

## 3. What the client asks for after InGame (Python run, first 90 s)

Names from `research/derived/wire-type-names.json` (registration hook) unless marked.

| Wire | Name | t after InGame | Python answers with |
| --- | --- | --- | --- |
| `0x1098` | `TimeComponentServerFacet_SyncToClient` | 0.39 s | replay: `0x1096` `SyncTimeChange`, `0x1097` `SyncDayPhase` (deferred, +9.2 s) |
| `0x9d3` | `PlayerSettingsComponentServerFacet_ReceiveSettingsFromClient` | 0.39 s | nothing (client tells the server) |
| `0x9fc` | `ContractsComponentServerFacet_LookupContractsByParticipant` | 0.62 s | `0x8e6` `ContractsComponentClientFacet_OnLookupContractsByParticipant` |
| `0xa95` | `ObjectivesComponentServerFacet_SetObjectiveAutoPinning` | 0.62 s | nothing |
| `0x10b0` | `TraversalComponentServerFacet_SyncIsAutoTraversalEnabled` | 0.93 s | nothing |
| `0x101a` | `SpectatedPlayerComponentServerFacet_SetIsPublic` | 0.93 s | nothing |
| `0x187c` / `0x187f` | `MountComponentServerFacet_OnMountDashToggleChanged` / `…SlowWalkChanged` | 0.93 s | nothing |
| `0x102e` | `SocialComponentServerFacet_RequestStreamerModeDataSync` | 1.41 s | replay |
| `0x102f` | `SocialComponentServerFacet_SendAvailableTitlesToClient` | 1.41 s | replay: `0x1033` `ReceiveAvailableTitles` |
| `0x192c` | `SocialComponentServerFacet_RequestCrossplayPermissionsDataSync` | 1.41 s | replay |
| `0x66b` | `VoiceChatComponentServerFacet_RegisterVoiceChatService` | 1.41 s | replay: `0x1067` `OnVoiceChatServiceRegistered` |
| `0x3e6` | `ActionListComponentServerFacet_SetInputsThrottled` | 1.42 s | nothing |
| `0x635` | `ActionListComponentServerFacet_ReceiveInputFromClient` | 1.42 s | nothing (this is player input) |
| `0xf7f`, `0x446` | client-facet names in the map (`Paperdoll…HandleThrowableWarningExpire`, `Charge…ClientSyncServerState`) | 1.4 s | nothing; names suspect for a client→server message |
| `0x1a59` | `CompanyCompensateMessage` | 1.45 s | nothing |
| `0xad8`, `0xe37`, `0xc14`, `0x34b`, `0x1557` | Twitch / Guilds / MetaAchievement ×2 / Groups requests | 5–25 s | nothing |
| `0x12f6` | `IncapacitatedCharacterComponentServerFacet_TestActivate` | 5.7 s | nothing |
| `0xf82` | `PlayerComponentServerFacet_RequestSetIsLookingThroughLoadout` | 6.4 s | nothing |
| `0x183` | `GlobalStorageComponentServerFacet_SetReplicateStorage` | 11 s | nothing |
| `0x8f9` | `TerritoryDetectorComponentServerFacet_AttemptTerritoryUnlock` | 11 s | nothing |
| `0x5c` | `VitalsComponentServerFacet_RequestSetInvulnerability` | 12.7 s | nothing |
| `0xa39` | `ObjectivesComponentServerFacet_NotifyOpenUiScreen` | 17.5 s | nothing |
| `0x2f` `0x30` `0x1d` `0x23` `0x38` `0x41` `0x61` `0x74` | unnamed, 4-byte (body-less signals) | 0.9–13.7 s | nothing |

Python answers 6 of 38 request types, all by replaying a captured response. A real server
answers each one from its own state; most are the client reporting a setting or a UI event
and need no reply beyond acceptance.

## 4. Order of work for a real server

1. **Transport that cannot lose a message** — done 2026-12-03 (`ba5b20d1` ACK window,
   `271dc77e` monotonic clock, `91871f1e` resends). Every reliable record stays in flight
   until an `SM_CT_ACKS` names its envelope and is resent with the same reliable sequence in
   a NEW envelope (300 ms doubling to 1.2 s). Measured live (`run-20261203-reliable/`): the
   client still reaches `InGame`, ACKs settle records (2 resends in the session, at most 2 in
   flight).
2. **Time**: the server owns world time; answer `0x1098` with `0x1096`/`0x1097` authored from
   the simulation clock (their cards exist in `everfall-wire`).
3. **InGame liveness**: name vtable `+0xd0` and send what it counts, from the simulation.
4. **The local player's state stream** (`0x08`), authored every tick from `everfall-sim`.
5. **Entities around the player** under interest management: the world.
6. **The request table above**, one meaning card per row.

## Connection vtable +0xd0 — partial, 2026-12-03

Measured (static, `FUN_14644b330`, the state machine that also calls `FUN_14643f760`): the
object at `GameConnection+0x1000` is one interface used in two places. In state 10 the
machine waits on its slot `+0xa8` (a bool: it advances to state 11 only when it returns
true) and then hands the object to `FUN_145a91700(this+0x130, obj, this+0x1008)`. In
state 14 (`InGame`) its slot `+0xd0` supplies the timestamp that `FUN_1464470d0` ages.

Not measured: which concrete class sits at `+0x1000`. The client has no vftable RTTI
(`/GR-`), so the class and slot `+0xd0` can only be named from the constructor that stores
the object, or live with a probe on the slot. Inferred, not proven: it is the replication
side of the connection, so replicated state refreshes it. Next: find the writer of
`GameConnection+0x1000` (a probe on the slot is the cheaper route, and needs a live session).

## Measured live, 2026-12-03: the client does not ask for time while it is loading

Two sessions against `everfall-netd` with the server answering time from its own clock
(`38e10005`), `.azoth/logs/runs/run-20261203-time/` (68 s) and `run-20261203-time-night/` (75 s):

| Fact | Evidence | Word |
| --- | --- | --- |
| The client reaches `InGame` and `player spawn succeeds` in both runs | `Game.log`, netd: `registration answered`, `ladder sent` 331 / 183 | measured |
| **Zero `0x1098` arrive** in either run, so the server never learns the facet and never replies; `time answered` never appears | netd log, no `time answered`/`time reply` line, and no typed `0x1098` marker in any payload | measured |
| The client DOES keep sending its input stream (`0x635`, channel 0, 239 and 1115 B records) | netd log, 196 / 88 sized-239 records | measured |
| Against Python the same build sends `0x1098` **4 s after `InGame`** | `run-20261203-python-raw/python-stream.jsonl`, first `0x1098` at `06:36:14Z`, `InGame` `06:36:14.330` | measured |
| The difference is NOT the state machine: both are `InGame`. Python also has 0 `Slice:` lines until 5 s later, yet it gets the request | both `Game.log`s | measured |
| The `InGame` timeout still fires every 30 s with the time code present but unanswered | `run-20261203-time-night` | measured |

**Consequence for the order of work.** The plan put "author the time" before "the local player's
`0x08` stream". That order cannot be validated live: the client never asks for time until the
world streams, and it never streams against this server. So the `0x08` stream is the
precondition for the time check, not the other way round. The time code stays in and is proven
by its tests; the live proof waits for step 4.

**What is still unproven about time itself.** The reply's clock axis. `everfall_sim::WorldClock`
reports `origin + elapsed` with the captured origin, and `with_origin` exists for a caller that
knows the axis, but the axis is still `layout-only` in the atlas. Nothing about the client's
behaviour when `time_of_day` moves has been observed, because no reply has ever been accepted
live.
