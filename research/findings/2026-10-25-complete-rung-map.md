---
id: finding-2026-10-25-complete-rung-map
date: 2026-10-25
title: The complete map summarizes every rung, wire type, and proof status
status: current
replaced_by:
evidence: [capture, live, decompile, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033, 8654f01d324636d9f74f1c793b0cc4a417c3c5fa9847d9913c358ca29e0fdc8e]
wires: []
functions: [0x1407c8d90, 0x1408787b0]
cards: []
runs: []
source: research/atlas/meanings.md:245-293
---

### The complete map

Every rung, its transport, its wire type and how far it is proven. "Verified"
means the wire form was read from a capture and a second signal agrees; "named"
means the client's own string names the step but no body was read; "candidate"
means the evidence points at it without closing it.

| State | Name | Transport | What moves the client | Wire | Message | Bytes | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 4 | `Disconnected` | — | — | — | — | — | named |
| 5 | `QueryGameUpdateCheck` | HTTP | client asks | — | — | — | named |
| 6 | `WaitingForGameUpdateCheck` | HTTP | response | — | — | — | named |
| 7 | `QueueGameLogin` | HTTP | client asks | — | — | — | named |
| 8 | `WaitingForQueuedLogin` | HTTP | response | — | — | — | named |
| 9 | `QueryForRemoteConfigClass` | HTTP | client asks | — | — | — | named |
| 10 | `WaitingForRemoteConfigClass` | HTTP | response | — | — | — | named |
| 11 | `ObtainREPRequirements` | HTTP | client asks | — | — | — | named |
| 12 | `WaitingForREPRequirements` | HTTP | response | — | — | — | named |
| 13 | `StartREPConnection` | DTLS | client opens the socket | — | — | — | named |
| 14 | `WaitingForREPConnection` | REP | **client sends first** | `0x13` | `RegistrationRequestV3Msg` | 2,750 | verified |
| 14→15 | | REP | server answers | `0x3` | `RegistrationResponseMsg` | 88 | verified |
| 15 | `WaitingForActorGameConnection` | Carrier | **the actor game connection reaches state 2** | — | — | — | verified, and measured live on 1.460 |
| 16 | `WaitingForSpawnPoint` | Carrier | `[carrier+0xBC8]` becomes set | `0x663` | `LevelInfoChangedMsg` | 110 | handler and body verified; measured live on 1.460 |
| 17 | `WaitingForPlayerSpawn` | Carrier | `[carrier+0x252]` becomes set | `0x8` | `ReplicatedStateBundle` | 46,407 | **the wall on 1.460**: the bundle arrives and the client still times out |
| 18 | `InGame` | REP | the 1 Hz state stream | `0x8` ongoing | `ReplicatedStateBundle` | 7,167 | measured effect on 1.400; NOT reached on 1.460 |
| after | presence | REP | server registers an actor with the client | `0xa4` | `ClientAddEntryMsg` | 16 | measured twice for the local actor before level info; remote enter emits it before record 90 and reconnect re-registers; body `actor_id` guid16 |
| after | presence | REP | server adds actors | `0x79` | `AddActorMessage` | - | head 16 B verified |
| after | presence | REP | server removes a disconnected actor | `0xa8` | `ClientRemoveEntryMsg` | 16 | named; unmarshal `0x1407c8d90` reads 16 raw bytes (`FUN_1408787b0(...,0x10)`) on the same `ClientActorRoutingAuthorizationTrait` as `ClientAddEntryMsg`; body is `actor_id` guid16 (measured statically; live OpenSSL peer received the 16-byte body on close) |

**`0x8` is `ReplicatedStateBundle`, not `ReceiveStateBundle`.** Corrected 2026-10-26
by the registration hook: GUID for `typeIndex[8]` resolves to
`ReplicatedStateBundle` on trait `Amazon::Hub`, and `ReceiveStateBundle` appears
nowhere in the 1.460 trait registry (`aoi-trait-registry.json`). The old name is
still in older prose, in `client-functions.json` and in the lab's own log strings;
those are not evidence and should not be treated as a competing claim. The
authoritative name is this row. Reproduce with `python ef.py re message-names 0x8`.

**Measured on 1.460, 2026-10-26** (`builds.json`, session
`.azoth/logs/runs/run-20261026-1460-ladder`): rungs 14, 15, 16 and 17 are all
reached by the client itself, with no forced gate. Rung 15 closed the way the
row says it should, `WaitingForREPConnection` -> `WaitingForActorGameConnection`
followed by `actor game connection succeeds`. Rung 17 is where it stops: the
world sent the 46,407-byte bundle six times (seq 86, 89, 90, 91, 102, 108) and
the client never logged `player spawn succeeds`; at 10:02:13 it gave up on its
own schedule, `State(WaitingForPlayerSpawn) is timeout : frames 10,
currentTimeoutIntervalCount 2`. So the captured spawn that satisfied 1.400 does
not satisfy 1.460, and the open question is the interior of the bundle, not the
transport.
