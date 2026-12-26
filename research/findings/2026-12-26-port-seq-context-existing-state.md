---
id: finding-2026-12-26-port-seq-context-existing-state
date: 2026-12-26
title: GameMessagePort initializes seq to -1, Reset sets seq to 1, context is the 0x663 byte +0xa1 (existing server opaque byte 1); next_state_seq 0x80 feeds port+0x78, not the 0x09 seq
status: current
replaced_by:
evidence: [decompile, static-data, live, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x9, 0x8, 0x663]
functions: [0x1464008b0, 0x146464800, 0x146442e00, 0x146447ac0, 0x14643fa70, 0x14644c540, 0x14643ff15, 0x14643ff26, 0x14643ff3e, 0x14643ff43]
cards: [flow.world-entry.rung.level-info, flow.presence]
runs: [run-20261226-live-close-rejoin, run-20261224-menu-reenter-stuck]
source: Zword decompile of stock 30fe6461 on 2026-12-26, local client Game.logs, and read-only review of server state-bundle/ladder code and tests; extends finding-2026-12-26-replication-control-seq-and-context-fields
---

## Question

Can the `seq` and `clientContextInstanceId` values needed by an independent
`ReplicationControl` (wire `0x09`) be obtained from state that already exists, without
inventing values? Check the GameMessagePort constructor/initialization and prior server
tests and measurements, contrasting with the standalone `0x09`. Embedded control in
`0x08` is not re-analysed here; see
[finding-2026-12-26-embedded-control-in-state-bundle-0x08](2026-12-26-embedded-control-in-state-bundle-0x08.md).

No live client, probe, session or code change. Build `30fe6461...` (stock
`NewWorld.exe`); local Game.log files and server source/tests were read only.

## 1. Client port constructor and Reset (measured static; values read from .rdata)

- **Constructor `0x1464008b0`** (the GameMessagePort ctor that registers the 18 message
  types, also named in finding-2026-12-25-writer-bc8-651) writes:
  - `port+0x70 = g_149f40f50` (line 207), `port+0x78 = g_149f40f50` (line 208),
  - `port+0x80 = 0` (line 209, one byte).
  `resolve_data` on `g_149f40f50` = `0x149f40f50` returns bytes
  `ff ff ff ff ff ff ff ff` = **-1** (`0xffffffffffffffff`). So at construction the
  expected reliable seq (+0x70) and last-unreliable high-water (+0x78) are both -1 and
  the context byte (+0x80) is 0.
- **Reset `0x146464800`** (logs `GameMessagePort Reset`, string `0x14808e744`) writes:
  - `port+0x70 = g_149f40f58` and `port+0x78 = g_149f40f58` (decompiled as
    `rcx[0xe] = g_149f40f58; rcx[0xf] = g_149f40f58;` where `rcx` is `uint64_t*`).
  `resolve_data` on `g_149f40f58` = `0x149f40f58` returns `01 00 00 00 00 00 00 00`
  = **1** (`0x0000000000000001`).
  - Reset does **not** write `port+0x80`: no store to that byte occurs in its body.
    It also leaves the cached level_context_key at +0x198 and the LevelInfo struct,
    as recorded in finding-2026-12-25-menu-reenter-dedup-key.
- Reset callers: `0x146442e00` (27-byte tail jump from the 3-slot vtable
  `0x1484fdab0` slot 0; no direct callers, so virtual/indirect) and the `0x663`
  LevelInfoChanged handler `0x146447ac0` at `0x146447c06` (bytes `e8f5cb0100`).
- **LevelInfoChanged handler Reset condition (static):** instructions at
  `0x146447bcf..0x146447c06` call Reset only when all of:
  `body+0xa2 != 0` (`cmp byte [rbx+0A2h],0`), `port+0x892 != 0`
  (`cmp byte [rsi-7F0h],0`), and either `port+0x1a1 != 0` or `port+0x1a2 != 0`
  (`[rsi-7EFh]` / `[rsi-7EEh]`; rsi is port+0x990 in this handler). After Reset it sets
  `port+0x892 = 1` and, if the GameConnection state is 0xe, moves it to
  WaitingForPlayerSpawn. The captured `0x663` has struct `+0xa2 = 1`
  (`+0xa0..+0xa3 = [1,1,1,0]`).
- **Context byte update (`0x146447ac0` after Reset):** it logs
  `LevelInfoChanged m_clientContextInstanceId %d changing to
  levelInfo.m_clientContextInstanceId %d` (`0x148500d70`) comparing `port+0x80`
  (`rcx-0x910`) with `body+0xa1`, and writes `port+0x80 = body+0xa1` in all branches
  where the values differ (pseudo lines 128-184). It returns early before Reset and
  before the context write only when `body+0xa8` equals the cached key at `+0x198`
  (line 38-40; the menu-reentry dedup bug, already recorded).
- **Measured in saved client logs (no live run):** every examined entry logs
  `[GameMessagePort] Reset` before `[GameMessagePort] LevelInfoChanged`, then
  `m_clientContextInstanceId 0 changing to levelInfo.m_clientContextInstanceId 1`, then
  `Calling clientContext->Initialize`: e.g. `.azoth/sessions/b-134427541557568935/Game.log`
  10:23:20.343 / .693; temp-a 11:01:30.120/.419; temp-b 11:02:36.023/.375; and the
  2026-12-24 sessions a-134427543027172705 10:25:43.545/.878 and b-134427544576960989
  10:28:32.562/.860. Older menu-reentry logs (e.g. a-134424496882314242) log Reset again
  on the same process; the re-entry without a changing line is the dedup-key case.

## 2. Context byte: it is already in the server's captured 0x663 card

- The `0x663` handler reads decoded struct `+0xa1` and logs it as
  `levelInfo.m_clientContextInstanceId` (card flow.world-entry.rung.level-info;
  finding-2026-10-25-0x663-levelinfo-layout). The live-owned struct measurement gives
  `+0xa0..+0xa3 = [1,1,1,0]`
  (`research/atlas/client-functions.json` `level_info_struct_live_1460`).
- Wire position: the same four bytes sit at record offset `0x62` = body offset `0x5e`
  (`01 01 01 00`; finding-2026-10-25-0x663-levelinfo-layout lines 42-43, 67-71), inside
  the card's body field `unresolved_group` (body offset `0x58`, size 10, measured
  `65 03 00 00 00 00 01 01 01 00`). Therefore `+0xa1` is `unresolved_group` byte index 7
  = body offset `0x5f` = **0x01** in the captured card.
- The Rust server already decodes and retains this card as
  `FlowWorldEntryRungLevelInfo` (`server/crates/everfall-wire/src/generated/mod.rs:870`;
  its `unresolved_group` is an `Opaque` 10-byte field); `PostV3Ladder`
  (`server/crates/everfall-world/src/ladder.rs:392,452,638`) keeps `level_info` and
  changes only `level_context_key`. So the context value (1) is **already present in
  existing server state** as `level_info.unresolved_group` byte 7; it is not a named
  field in the card and the server does not expose an accessor for it, but the byte is
  carried unchanged by `encode()`. No value needs to be invented for the captured case.

## 3. seq: port+0x70 is a different counter from the server's `next_state_seq`

- `seq` in an independent `0x09` is checked inline at `0x14643ff15..0x14643ff46`
  against `port+0x70` and incremented on acceptance (previous finding). Reset sets
  `port+0x70 = 1`; constructor set it to -1.
- The only other writer of `port+0x70` is `sub_14644c540`, whose only caller is
  `0x14643fa70` at `0x14643fe34`, the `0x08` bundle branch taken when the decoded
  message flag byte `msg+8 == 0` (reliable-exact path). Its other branch (`msg+8 != 0`)
  compares/updates `port+0x78` (last-unreliable high-water), not `port+0x70`.
- **Prior server measurements and code (read-only review):**
  - `server/crates/everfall-wire/src/state_bundle.rs`: a `0x08` body's prologue
    `0x01 + prefix-varint replication_seq + [01 01 01 01 00 00]`; `Bundle` carries
    `replication_seq`; comment line 370 calls it "the replication counter the client's
    unreliable-replication gate reads".
  - `server/crates/everfall-world/src/ladder.rs:112-121`:
    `STATE_STREAM_SEQ_FLOOR = 0x80` and the doc comment says the client's
    unreliable-replication gate accepts a bundle only when its counter is strictly
    greater than `port+0x78`, and the replay pushes that high-water past captured
    counters (1..53). `next_state_seq` starts at 0x80 and is shared by the local-player
    stream (`state_stream_chunks`), inventory changes, and remote record-90 bundles
    (`remote_actor_chunks`, tests `post_registration.rs` assert `replication_seq()` =
    0x80 then 0x81 and that an `0xa8` removal does not consume the counter).
  - `server/crates/everfall-world/src/rep/stream.rs:318-400` sends every state chunk
    through `send_reliable` (Carrier reliable/data-channel flags; `RELIABLE_*` in
    ladder.rs), and the reference capture's bundles carry Carrier flags 0x20
    (`research/atlas/client-functions.json`
    `the_record_flag_byte_selects_the_gate_and_we_send_the_wrong_one_20261018`, a
    2026-10-18 note on an older binary; the 1.460 handler has the same two branches at
    0x14643fe34 and 0x14643fd91). Nonzero record flags take the `port+0x78` branch.
  - Live 1.460 sessions accept these bundles with seq 0x80+ (world renders, movement
    and remote actors work in the 2026-12-26 run), which is only consistent with the
    high-water branch: `port+0x70` is 1 after Reset and could not equal 0x80.
- **Consequence for `0x09`:** the independent `0x09` seq must equal the current
  `port+0x70`, not `next_state_seq`. That value is deterministic from client state
  already implied by the entry: 1 after `Reset` (called before LevelInfoChanged in
  every saved log), then +1 for each accepted `0x09` on that connection. Existing
  server state has no field that already holds this value; it is derivable from the
  existing Reset/LevelInfo lifecycle plus a per-connection count of accepted `0x09`,
  without guessing a magic constant, provided no `0x08` with flag byte `0` is sent in
  between (none is known in current traffic or fixtures). If the flag-byte-0 bundle
  path were used it would consume expected seq numbers through `sub_14644c540`.

## Facts vs inference vs limits

- **Measured static facts:** constructor -1/-1/context 0; Reset 1/1 and no +0x80 write;
  Reset call sites and condition; handler log and context write from `body+0xa1`;
  `g_149f40f50 = -1`, `g_149f40f58 = 1`; 0x09 gate compares `port+0x70` and increments;
  `sub_14644c540` only caller and its port+0x70 check; server `unresolved_group` bytes
  and `next_state_seq`/0x80 comments/tests.
- **Measured logs (local files, no live run):** Reset, LevelInfoChanged, context 0->1
  in the saved Game.log sessions listed above.
- **Inference:** that `port+0x70` is still 1 at the moment an independent 0x09 would be
  sent after LevelInfoChanged (no runtime read of port+0x70); that 0x08 traffic takes
  the high-water branch because its record flags are nonzero (the 1.460 byte[msg+8] =
  Carrier flags mapping was only cross-checked by live bundle acceptance, not re-probed);
  that a fresh 0x09 seq sequence can be counted from Reset (1,2,...).
- **Unknown / blockers (not guessed):** no capture of `0x09` exists; no live probe has
  read `port+0x70` or `port+0x80`; the meaning of the three Reset gate flags
  (`port+0x892`, `port+0x1a1`, `port+0x1a2`) and whether Reset runs on every re-entry
  condition are not closed statically (only observed in logs); whether some other
  1.460 message ever takes the `msg+8 == 0` bundle path is unmeasured; the context byte
  is 1 in the captured/current card and the handler would accept another value, but no
  other value was measured; the embedded `0x08` control layout remains unavailable
  (separate finding). No code was changed and no value is promoted to a named Rust
  field here.

## Reproducible recipe

- `zword resolve_data 0x149f40f50` and `0x149f40f58` (bytes -1 and 1).
- `zword decompile 0x1464008b0` lines 207-209; `zword decompile 0x146464800`
  (`rcx[0xe] = g_149f40f58; rcx[0xf] = g_149f40f58`, no `+0x80` store);
  `zword xrefs 0x1484fdab0` (`0x146442e00` tail jump).
- `zword decompile 0x146447ac0` instructions `0x146447bcf..0x146447c06` (Reset gate,
  call at `0x146447c06`), lines 73-184 (context log/write); `zword callers
  0x146464800`.
- `zword callers 0x14644c540` (only `0x14643fa70` at `0x14643fe34`);
  `zword decompile 0x14643fa70` around `0x14643fe34` and `0x14643ff15` (also in
  finding-2026-12-26-replication-control-seq-and-context-fields).
- Read `research/atlas/ontology/concepts/flow.world-entry.rung.level-info.json` and
  `research/findings/2026-10-25-0x663-levelinfo-layout.md` (flags at body 0x5e,
  `+0xa1` log), `server/crates/everfall-wire/src/generated/mod.rs:870-935`
  (`FlowWorldEntryRungLevelInfo.unresolved_group`),
  `server/crates/everfall-world/src/ladder.rs:112-121,628-662`,
  `server/crates/everfall-world/tests/post_registration.rs` (seq 0x80/0x81).
- `Select-String -Path .azoth/sessions/*/Game.log -Pattern 'GameMessagePort\] (Reset|LevelInfoChanged)'`.

## Server consequence

- **Context for standalone 0x09:** already obtainable from existing state:
  `level_info.unresolved_group[7]` in the decoded `0x663` card (value 0x01 in the
  captured card; the handler reads struct +0xa1, logs it as
  `levelInfo.m_clientContextInstanceId` and copies it to `port+0x80`). It is not a
  named card field or Rust accessor yet; the server must not emit an arbitrary context
  byte. Sending `0x663` (with a key that passes the dedup check) before any 0x09 makes
  the client set this context and run Reset.
- **seq for standalone 0x09:** do **not** copy `next_state_seq` / `Bundle.replication_seq`
  (0x80, 0x81, ...), which is the high-water counter for `port+0x78` used by the
  `0x08` stream. The expected reliable seq at `port+0x70` is 1 after LevelInfoChanged's
  Reset and advances only for accepted exact-path messages: 1 for the first accepted
  0x09, 2 for the next, and so on. The seq field must be present (flag 1 + varint), and
  absent (-1) only matches before Reset (constructor state), so order 0x09 after the
  0x663 rung.
- **Invariant / smallest check:** after every `0x663` Reset, the first 0x09 from the
  server must carry seq=1 and the context byte from 0x663; a second 0x09 must carry 2.
  If an 0x08 with decoded flag byte 0 is ever added, it consumes a number. A live probe
  of `port+0x70`/`port+0x80` after 0x663 (or a captured official 0x09) is still needed
  before trusting the derived seq; until then `0x09` encoding remains blocked by the
  unnamed field contract and no code should send it.