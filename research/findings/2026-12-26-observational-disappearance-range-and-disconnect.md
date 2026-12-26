---
id: finding-2026-12-26-observational-disappearance-range-and-disconnect
date: 2026-12-26
title: Local live observations show a stale remote player after both range exit and managed disconnect, with no observed client disappearance in sanitized captures
status: current
replaced_by:
evidence: [live, capture, static-data, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0xa4, 0xa8]
functions: []
cards: [flow.presence]
runs: [run-20261226-live-range-exit, run-20261226-live-close-rejoin, run-20261224-a-rejoin-crash]
source: local run records and logs, plus sanitized replay and redacted client logs
---

## Question

What observational evidence exists in local records and already-sanitized captures for a
remote player disappearing when it leaves the 50-unit area or disconnects, what messages
and order accompany it, and can NPCs and players be separated?

No live client, probe, code change or raw capture was used. Only committed run/finding
records, local server logs for those runs, the redacted replay, wire fixtures and
`Game.log.redacted` files were read. Run/finding links for `0xa8` meaning and handler
are elsewhere; this finding does not redo that static work.

## Live observations: range exit and disconnect both leave a stale body

### Range exit with both sessions alive (new local run, refuted)

Source: [run-20261226-live-range-exit](../runs/run-20261226-live-range-exit.md),
`.azoth/logs/runs/run-20261226-live-range-exit/range.log`, `last-visible.log`, and
`world.log` lines 42334-42339. Both private clients remained in world; no disconnect
occurred.

Observed order (UTC, build `30fe6461...`, server `9e4966eb...`):

1. `11:02:51.390`: both observers got `remote-actor enter`.
2. Last accepted remote step to observer A (peer 27000): `11:03:33.1950186`
   `remote-actor move actor=0a1b... x=9331.677 y=2811.097 z=82.336` (last entry in
   `last-visible.log`).
3. `11:03:33.2109864` and `11:03:33.2110072`: both observers get
   `remote-actor leave` (A's actor to B, B's actor to A), 15.97 ms after the last move.
4. `11:03:33.2126021` and `11:03:33.2126775`: both peers get `ladder sent: 33 bytes`
   (the leave record; message identity is in the linked findings, not re-decoded here).
   Both observers' next `SM_CT_ACKS` include the leave envelope:
   peer 27000 ACK at `11:03:33.2442786` covers envelopes 4575..=4579 (leave 4579);
   peer 27001 ACK at `11:03:33.2446162` covers 2597..=2607 (leave 2607).
5. From `11:03:40.030` on, both `aoi: radius=50` lines report
   `nearby_actors=0 ready_actors=0 ... left=1` (peer 27001 `moved=104`, peer 27000
   `moved=154`), and no further `remote-actor move` for the absent actor reaches that
   observer until re-entry.
6. At `11:06:14.464` (+161.25 s after the leaves) A's screenshot still shows B's body
   and name at the old spot while B is elsewhere by a stone wall (manager XY estimates
   A (9333.35, 2805.52), B (9270.18, 2812.58), about 64 units apart).
7. `11:06:28.450053/.450100`: both observers get `remote-actor rejoin`, then
   `remote-actor enter`. `11:06:28.451692/.451763`: both get `ladder sent: 33 bytes`
   (the re-add record); `11:06:28.456184/.456229`: both get a 681/680-byte record-90
   bundle. The old body and name were gone from the old spot by `11:06:29.559`
   (+1.109 s after rejoin). The run states it cannot distinguish relocation of the
   existing body from destruction and re-creation.

So leaving the radius produced the same server leave sequence as a disconnect and still
left a drawn stale body while both sessions stayed connected.

### Managed disconnect and silence timeout

- [run-20261226-live-close-rejoin](../runs/run-20261226-live-close-rejoin.md): after
  clean `efm close` of A, the leave was logged and sent (see
  [leave-delivered-acked-not-removed](2026-12-26-leave-delivered-acked-not-removed.md)),
  yet B still drew A at `10:24:53.229`; after clean close of B, A still drew B at
  `10:27:35.666` (+38.75 s after close). The old body was only replaced/seen moving after
  the player re-entered.
- [run-20261224-a-rejoin-crash](../runs/run-20261224-a-rejoin-crash.md): after A's fatal
  error, B kept drawing A's body until the server's `remote-actor leave` at
  `09:57:55.882` (74.6 s later). The record does not state whether B's drawing changed
  immediately after that leave.

No local record contains an observation of a remote player's body disappearing at the
moment of range exit or disconnect without a later re-entry.

## Sanitized captures checked: no remote removal message or visual disappearance

- `research/fixtures/replay/messages-redacted.txt` (redacted official replay): 177 message
  blocks. Types found: `0x3, 0x8, 0x13, 0xa4, 0x14f, 0x15d, 0x1be, 0x40a, 0x5b2, 0x635,
  0x651, 0x65c, 0x663, 0x66b, 0x8e6, 0x9d3, 0x9fc, 0xa95, 0xca4, 0xf7f, 0x101a, 0x101d,
  0x102e, 0x102f, 0x1033, 0x1067, 0x1096, 0x1097, 0x1098, 0x10b0, 0x12f6, 0x136a, 0x143d,
  0x16a0, 0x187c, 0x187f, 0x18a6, 0x192c, 0x1a59, 0x1b88`. There are **2** `0xa4`
  blocks (seq 0x08 and 0x0f, both 20 bytes, local player identity) and **79** `0x8` state
  bundles, but **0** blocks of wire type `0xa8`, `0x79` (AddActorMessage), `0x1c1`
  (ActorStatusNotificationMessage) or `0x397` (DeleteActorMessage). Pitfall:
  `0xa8_T0x8_R.bin` is sequence 0xa8 with **type 0x8**, not wire 0xa8. No removal message
  or removal ordering exists in this sanitized replay.
- `research/fixtures/wire/wire-bodies.json` (49 records) and `wire-fixtures.json`: the
  recorded wire ids are `0x3, 0x8, 0xa4, 0x14f, 0x15d, 0x183, 0x1be, 0x40a, 0x5b2, 0x65c,
  0x663, 0x8e6, 0x8f9, 0x9d3, 0x9fc, 0xa39, 0xa95, 0xca4, 0xf37, 0x1096, 0x1097, 0x1098,
  0x18a6`; no `0xa8`, `0x79`, `0x1c1` or `0x397` fixture exists. The string
  `AddActorMessage` appears only in metadata, not in a captured body.
- Sanitized client logs (only `.azoth/capture-port/**/Game.log.redacted`):
  - `ingest-gate6`: contains the 26 `slices/remoteplayer.dynamicslice` warnings at
    `20:44:48.530` (remote entity creation) and no leave/remove/despawn/disappear line.
  - `ingest-world230955` / `report-pcap`: no remote-player slice line; only the local
    client's own `CGame::ActorContainerDisconnect` at `23:03:36.379`.
  - No sanitized `Game.log.redacted` records a remote player disappearing.
- `research/fixtures/live_20260906_160330/` contains only world-entry state machine /
  endpoints / timeline data, with no remote-player or removal event. Raw captures, raw
  Game.logs, pcaps and live endpoint/token files were not opened.
- Archived record only: `docs/archive/logs/status.md` line 49 summarizes an OpenSSL
  probe trial where, after one clean close, the remaining probe counted zero actors
  (pre-REP-registration, no New World client and no screenshot). It is actor-count
  evidence, not visual disappearance.

## NPCs versus players

- All local live observations above involve the two configured **player** actors of
  `everfall-worldd`. The Rust server does not replicate NPCs
  (`research/pending/npc-movement.md`, `research/progress/systems/npc-ai.json`).
- The old Python lab duplicated captured character record 29 as a synthetic "NPC"
  (`docs/archive/replay-world/MEASURED.md` around `AZOTH_NPC_DUPLICATE`;
  `docs/archive/logs/roadmap.md` 481-491) and repeated its record; no observed
  spawn-to-despawn or disappearance result was recorded, and it was a replayed record,
  not an official remote actor.
- The sanitized official replay has no captured AddActor/DeleteActor/ActorStatus/0xa8
  message, so it cannot separate an NPC leave path from a player leave path. **No
  observational evidence was found for NPC disappearance on range exit or disconnect;
  the player and NPC removal paths cannot be compared from these captures.**

## Limits / not tested

- No live client was launched and no probe was attached. The screenshots and timings are
  taken from the referenced run records/folders; this finding did not re-analyze pixels or
  entity identity.
- The only observed clearing of a stale body followed a re-entry, which could relocate or
  recreate the existing entity; no observation distinguishes those.
- Sanitized captures are old/entry-phase and contain no remote player leaving; this is
  absence of evidence in the files checked, not proof that the official server never
  sends another removal message.
- Reverse visual direction at the stale spot, damage/eligibility, stock client and
  `AddActor`/`DeleteActor` handlers remain untested.

## Reproducible recipe

PowerShell from the repository root:

```powershell
# local live order and ACKs for the range-exit and close runs
Select-String -Path .azoth\logs\world.log -Pattern "remote-actor (leave|rejoin|enter)|ladder sent: 33 bytes"
Select-String -Path .azoth\logs\runs\run-20261226-live-range-exit\range.log, .azoth\logs\runs\run-20261226-live-range-exit\last-visible.log -Pattern "."
# sanitized replay types (and confirm the 0xa8 filename pitfall)
Select-String -Path research\fixtures\replay\messages-redacted.txt -Pattern "^file:|^seq:|^type:" | Select-Object -First 12
Select-String -Path research\fixtures\replay\messages-redacted.txt -Pattern "^type: 0xa8|^type: 0x79|^type: 0x1c1|^type: 0x397"
# sanitized client logs
Get-ChildItem .azoth\capture-port -Recurse -Filter Game.log.redacted |
  Select-String -Pattern "remoteplayer|ActorContainerDisconnect|despawn|disappear|remove"
```

## Server consequence

- Observationally the same leave path is emitted for **AOI range exit** and **managed
  disconnect**; in both live cases the server logged/sent the leave and the client
  eventually ACKed it, yet the observer still drew the actor until re-entry. The server
  must therefore track per-observer presence and emit the leave for both causes, and must
  not treat the leave send or Carrier ACK as proof of visual removal.
- Invariant for both causes: one leave per observer when an actor leaves the observer's
  view, before any later re-entry presence; send no record-90 states for the absent actor
  until re-entry. Do not shorten or special-case the timeout to hide this symptom.
- NPC/player contract is not established by local observations; until the client teardown
  message/condition is proven, the server should not claim that one leave message removes
  either kind of actor on the client.
- Smallest next test (needs a live observer later): repeat range-exit and managed-close
  with the same observer probe or an entity-count check, recording both the wire leave
  and whether the rendered entity/nameplate disappears without re-entry. This is the
  discriminator left open by [finding-2026-12-26-client-actor-removal](2026-12-26-client-actor-removal.md)
  and [finding-2026-12-26-leave-delivered-acked-not-removed](2026-12-26-leave-delivered-acked-not-removed.md).
- Unknown blocking a perfect server: which client message or AOI/state condition removes
  the remote portrayal, whether it differs for range exit, disconnect, entity destruction
  or NPC despawn, and whether re-entry relocates or recreates the body. Related open item:
  [pending-peer-close-ghost](../pending/peer-close-ghost.md).
