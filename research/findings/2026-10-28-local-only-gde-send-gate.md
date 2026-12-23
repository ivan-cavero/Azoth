---
id: finding-2026-10-28-local-only-gde-send-gate
date: 2026-10-28
title: Every client→server send is gated on 'local only GDE', but clearing the flag is not sufficient
status: corrected
replaced_by:
evidence: [decompile, live]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: [0x1427484d0, 0x142760cf0, 0x1427789a0]
cards: []
runs: []
source: research/atlas/meanings.md:2352-2363
---

### The gate under the whole interaction contract: "local only GDE"

The reason the `+` never sent anything is not `0x5de`-specific. The client refuses to send a wire type when the sending entity is a **local only** Game Data Entity, and that same guard sits in front of every client->server message. Measured on build `30fe6461...`:

- The refusal string `"Can't send messages with a local only GDE"` (`0x148049360`) is referenced by **664 distinct `.pdata` functions**, so it is the shared send guard, not a per-message check.
- The predicate is `func_0x000141721010` = `movzx eax, byte [entity+0x159]; ret`. A non-zero byte means local-only: the message is refused and only the log line is written.
- In the `0x5de` builder `FUN_142760cf0` the guard is at `0x142760d29`; its else branch logs that string and returns without composing the message.

So the blocker under `INTERACTION-DECOMP-PLAN.md` is one precondition, not 564 separate message contracts: **the local player's entity must be a server-backed GDE, not a local-only one, before any typed request can leave the client.** The atlas already names the state that establishes it: the record id **1** state bundle logs `Received new local player metadata, updating m_localPlayersServerGDERef` and writes `state+0x850/+0x870/+0x880` (see the local-player metadata entry in `client-functions.json`), and the recorded lever is the state stream restricted to that record (`AZOTH_REPLAY_STATE_STREAM=1`, `_SEQ=1`, `_MIN_SEQ=0x94`, `_ONLY_RECORD=1`, `_PERIOD_S=0.25`, on top of `AZOTH_REPLAY_LOCAL_PLAYER_UUID=character`). **Not yet measured:** whether delivering that record clears the `entity+0x159` byte. That is the next live check, and it is what would turn this negative into a positive.

**Live check, 2026-10-27 (second session) — PARTIAL: the flag is clear, yet `+` still composes nothing.** One measured session on the same build `30fe6461...` changed exactly one variable vs the negative above: the state stream was restricted to the local-player record (`AZOTH_REPLAY_STATE_STREAM=1`, `_SEQ=1`, `_MIN_SEQ=0x94`, `_ONLY_RECORD=1`, `_PERIOD_S=0.25`, on top of `AZOTH_REPLAY_LOCAL_PLAYER_UUID=character`). The world confirmed the lever at arm time (`state-stream-armed: only_record 1, seqs 0x98/0x9a/0x9c/0x9e, period_s 0.25`) and sent the 7,168-byte record-1 bundles 2,490 times. A read-only Frida hook on the gate predicate `FUN_0x141721010` recorded `[entity+0x159]` on **every** call (~22/s, matching the `0x635` input-stream send rate, so the dominant `0x20369836830` pointer is the local player's send entity): **the byte was `0` for every observation** (distinct values `{0}`); the client also kept emitting typed client->server messages (`0x635` stream, `0xe37 GuildsComponentServerFacet_RequestGetGuilds`), so the guard was not refusing this session. **But the attribute `+` still produced no `0x5de`.** The FUERZA `+` was clicked dead-centre (client-local `(531, 231)`, geometry re-derived after the `ef.py shot` PNG was found to include a 38 px titlebar; click delivery proved with a control tab-switch that changed the panel), and the builder `FUN_142760cf0`, writer `FUN_1427484d0` and panel path `FUN_1427789a0` all recorded **0 hits**; `re segment-types` over the click windows found only `0x635` and `0x15d`, and `re field-differential --type 0x5de` found **0 bodies**. So clearing the local-only flag is **not sufficient**: the spend path is still never entered even with `entity+0x159 == 0`. The causation of the clear is also not isolated (the hook attached after spawn, so no non-zero->zero transition was captured; the flag is merely observed `0` in a session that delivered record 1). Evidence word stays **partial**. Failed hypothesis: clearing `entity+0x159` via the record-1 metadata bundle lets the `+` compose `0x5de`. Evidence: `.azoth/logs/run-20261027-attr-spend-5de-metadata/`.

## Correction

The expectation that clearing `entity+0x159` (the local-only flag) would let the `+` compose `0x5de` is disproved: a session that delivered the record-1 metadata bundle observed `[entity+0x159] == 0` on every call and still recorded 0 hits on the builder, writer and panel path and 0 `0x5de` bodies.
