---
id: finding-2026-12-26-state-bundle-flags-and-piggyback-stop
date: 2026-12-26
title: 0x08 body bytes +0x31 and +0x08 select a Low..City mode and the unreliable/other dispatch branch; a normal bundle with other records can carry a stop list
status: current
replaced_by:
evidence: [decompile, static-data, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x8]
functions: [0x14175dbe0, 0x14643fa70, 0x146ae8330, 0x146b08e40, 0x14278a4e0, 0x1406c1240, 0x1406d9950, 0x141734880, 0x1417344e0, 0x141718de0, 0x1417b8d60]
cards: [flow.world-entry.rung.spawn, flow.presence]
runs: []
source: Zword static analysis of stock NewWorld.exe 30fe6461 and the sanitized 0x08 fixtures
---

## Question

Continuing [finding-2026-12-26-state-bundle-0x08-serialization-control](2026-12-26-state-bundle-0x08-serialization-control.md):
what do the two unresolved `0x08` body bytes `message+0x31` and `message+0x08`
do, and can an already-normal bundle carrying other records transport a stop list
without depending on an empty payload? Only local stock serialization/dispatch code
and sanitized fixtures were read. No live client, probe, code edit or secret was used.
No field names are invented below; each statement cites the code path or literal
diagnostic string that shows it.

Build: stock `NewWorld.exe` SHA-256
`30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`.

## Where the bytes come from and where they go

Writer `0x146ae8330` and reader `0x146b08e40` (vtable `0x148503e78`, factory
`0x146438330`) confirm the order after `message+0x28` (optional sequence) and
`message+0x30` (context byte):

1. `message+0x31`: raw u8, always `01` in all 78 valid sanitized `0x08` bundles.
2. `message+0x08`: one boolean byte (reader rejects >1), always `01` in all 78.
3. `message+0x09`: control-present boolean (always `01` in all 78), then the
   optional control block (two zeros in all captured bundles).

### `message+0x31`: the mode byte read into state field `0x570`

- Getter `vtable_1480baa00::slot_12` (`0x14278a4e0`) returns `rcx[0x31]`.
  Handler `0x14175dbe0` stores it with the observed instruction at `0x14175dde1`
  (`mov [r13+570h], al`, bytes `41 88 85 70 05 00 00`) into its state object.
- The diagnostic function `0x1417b8d60` reads that state byte
  (`movzx/read [rcx+0x570]`, with the observed build table at `0x141718492` in the
  related object) and prints it in the stats line
  `In/Out kbps: %3.0f %s / %3.0f %s [RC %s] [Mode %s]` (`0x148042d50`):
  - value 0 -> `"Low"` (`0x147fd4d14`), 1 -> `"Med"` (`0x148042d30`),
    2 -> `"High"` (`0x147fd4d20`), 3 -> `"XL"` (`0x148042d34`),
    4 -> `"City"` (`0x148042d38`); `>=5` -> `"NA"` (`0x148042d40`).
  - The table is stored at `rsp-0x388` (Low) through `rsp-0x368` (City) and indexed
    by this state byte; observed value `01` therefore prints `[Mode Med]`.
- It is a raw byte in the wire body, not part of the sequence or context field.
  The meaning of the Low..City mode beyond this diagnostic label is not established
  in the code read; no canonical protocol name was found.

### `message+0x08`: branch selector for the unreliable gate and a quiet/duplicate flag

- **GameMessagePort caller `0x14643fa70`** tests the same message byte
  (`v33[8]`):
  - `message+0x08 == 0`: takes the branch that calls `sub_14644c540(...)`, then
    handler `0x14175dbe0`, then `sub_146457150(rcx)`; it does **not** execute the
    `MayHandleReplicationUnreliable()` check.
  - `message+0x08 != 0`: takes the branch that logs/checks
    `MayHandleReplicationUnreliable()`, compares `message+0x30` against
    `GameMessagePort+0x80` (`m_clientContextInstanceId`) and reads the pointer
    returned by `vtable_147f0f728::slot_15` (`0x1406d9950` -> `message+0x28`,
    the optional sequence) against `m_lastUnreliableReplicationSeq`; only on success
    calls `0x14175dbe0`.
  - Thus **`01` (all captured bundles) is the branch guarded by the unreliable
    replication gate**; `00` is the other dispatch branch. This is a behavior
    description, not an asserted field name.
- **State copy:** handler `0x14175dbe0` stores `message+0x08 == 0` into state byte
  `0x55a` with the observed instruction at `0x14175ddd2`
  (`mov [r13+55Ah], al`, bytes `41 88 85 5a 05 00 00`).
- **Diagnostic use:** `0x1417b8d60` prints `[RC ...]` from state byte `0x559`
  (control-present, `B` when set, `S` when clear) and prints `UDP`/`RUDP` from
  state byte `0x55a` (incoming/outgoing strings at `0x148042d44`/`0x148042d48`).
  With captured `message+0x08 = 01`, state byte `0x55a = 0`, selecting `UDP` for
  that direction. This is only what the diagnostic labels; it does not define a
  protocol field name.
- **Stop/pause handlers `0x141734880` / `0x1417344e0`:** handler `0x14175dbe0`
  passes `message+0x08` as the third argument. In both functions that argument is
  consulted **only when the target interestId slot is missing**:
  - stop: `else if (r8 == 0)` logs
    `Received stop replication for unknown actor. Possibly already handled interestId.`;
    with `r8 != 0` it is silent;
  - pause: `if (r8 != 0) return;` before logging
    `Received pause replication for unknown interestId`; with `r8 != 0` it is silent.
  When the slot exists, removal/pause proceeds regardless of this byte.
- **GDE apply `0x141718de0`:** the same `message+0x08` is its `stack_28` argument.
  When an existing slot is present, `stack_28 == 0` logs
  `Received repeated metadata oldActorId ... newActorId ...`; when it is `1` the
  log is skipped. Its branch `if (stack_28 == 0 || old_slot == 0)` runs the
  `StartPortrayingGDE {seq= actorId=` block; with an existing slot and
  `stack_28 != 0` that block is skipped. For a first-time slot (`old_slot == 0`)
  the block runs regardless of the byte. The semantic name of this flag was not
  established beyond these observed branches.

## Can a normal bundle with other records carry the stop?

**Yes, by the stock reader/writer and handler order; an empty payload is not
required.** Evidence:

1. Reader `0x146b08e40` reads the header, then (when `+0x09 != 0`) the embedded
   control block `sub_146a6f060`, and then **always** reads the VLQ32 payload length
   and payload bytes. The control block is not a payload-emptiness condition.
2. Writer `0x146ae8330` writes header + optional control + payload length + payload;
   control entries and records are independent.
3. Handler `0x14175dbe0` applies the control list (`0x141734880` stop /
   `0x1417344e0` pause) **before** initializing the payload record reader and calling
   `0x141718de0` per record.
4. Every one of the 78 valid captured bundles already has `+0x09 = 01` with empty
   control and carries records (e.g. record 1, 48 or 9 fragments; remote record 90).
   Adding one stop only replaces the two VLQ32 zero counts with `01 01` and appends
   the u16 entry `00 5a`; the payload length and payload records are unchanged.
5. A normal observer bundle carrying only record 1 (local player) has no record 90;
   the stop applies before record 1, so record 1 cannot undo it. The only special
   condition is **do not put record 90 in the same bundle after the stop** (the
   handler applies control first, then records, so a subsequent record 90 would run
   `0x141718de0` again and re-create/re-apply the portrayal).

Therefore the server can carry the stop on the observer's next normal state bundle
(e.g. its record-1 bundle) without changing `+0x31`, `+0x30`, `+0x08` or
`+0x09`: all remain the captured values (`01`), the sequence advances normally, and
the only wire change is the control block's stopCount/totalCount and entry. The
previously unobserved empty-payload case is unnecessary and remains untested.

## Fixture/check summary

- `messages-redacted.txt`: 79 `0x08` blocks, 78 valid; all have sequence present
  (values 1..53 one byte), `message+0x30 = 01`, `message+0x31 = 01`,
  `message+0x08 = 01`, `message+0x09 = 01`, stopCount=0, totalCount=0, exact
  payload length. `0x25_T0x8_R.bin` excluded (16-byte preamble/broken marker).
- `wire-fixtures.json`: all 53 state bundles match the same fields; `0x8a`
  (remote record 90) is `00 01 08 01 17 01 01 01 01 00 00 99 0a 5a 10 ...`.
- No sanitized fixture has a nonzero control entry, so the concrete stop bytes are
  read from writer/reader, not observed in a capture.

## Reproducible recipe

Stock binary `D:\Games\New World\Bin64\NewWorld.exe`, build `30fe6461...`,
Zword (no live target):

```text
zword decompile 0x14175dbe0    # stores [state+55a] and [state+570]; control before payload
zword decompile 0x14643fa70    # GameMessagePort branch on message+0x08, context/sequence gate
zword decompile 0x146ae8330    # writer: +0x31, +0x08, control, then payload
zword decompile 0x146b08e40    # reader: same order, payload always follows control
zword decompile 0x14278a4e0    # getter returning message+0x31
zword decompile 0x141734880, 0x1417344e0   # stop/pause third argument use only when slot absent
zword decompile 0x141718de0    # stack_28 = message+0x08 conditions and logs
zword decompile 0x1417b8d60    # [RC], [Mode Low/Med/High/XL/City/NA], UDP/RUDP diagnostics
```

Observed instruction bytes (from Zword search on the same build):
`0x14175dde1` `41 88 85 70 05 00 00` (`mov [r13+570h],al`);
`0x14175ddd2` `41 88 85 5a 05 00 00` (`mov [r13+55Ah],al`);
`0x140756787` `80 b9 5a 05 00 00 00` (`cmp byte [rcx+55Ah],0`);
`0x141718492` `80 bb 70 05 00 00 00` (`cmp byte [rbx+570h],0`).
String table addresses: Low `0x147fd4d14`, Med `0x148042d30`, High `0x147fd4d20`,
XL `0x148042d34`, City `0x148042d38`, NA `0x148042d40`, UDP `0x148042d44`,
RUDP `0x148042d48`, `[RC ...]` tokens `B` at `0x147f20728`, `S` at `0x147fe47cc`.

## Limits / what remains unknown

- No runtime verification: the `message+0x08 == 0` branch, the `stack_28 == 0`
  repeated-metadata branches, and the embedded stop were not executed by a live client
  or probe. The diagnostic `[Mode Med]` for captured value 1 is read from code, not
  from a runtime log.
- The canonical names/meanings of `message+0x31` (Low..City mode) and
  `message+0x08` are not established; only their wire byte, state destination, and
  branch effects above are. In particular, "UDP"/"RUDP"/"B"/"S" are literal diagnostic
  labels, not adopted field names.
- Other same-offset accesses in the binary (e.g. `0x141718370` on a different object
  type) were not attributed to this state object.
- No sanitized capture has a nonzero stop/pause entry; empty-payload control is not
  tested, and no official server behavior for piggybacked stops is captured.
- Standalone `0x09` was intentionally not re-analysed.

## Server consequence

- **Client expectation:** a normal `0x08` bundle already carries `+0x09 = 1`;
  the control block is read and applied before the payload records. A stop entry can
  therefore travel in the same normal bundle as other records (choose a bundle with
  no record for the stopped interestId, e.g. record 1) without an empty payload and
  without changing the captured `+0x31/+0x30/+0x08/+0x09` bytes.
- **Ownership/invariants:** keep `+0x08 = 01` so the bundle takes the
  `MayHandleReplicationUnreliable` context/sequence path used by every captured
  bundle; keep `+0x31 = 01` (observed `Mode Med`) and `+0x30 = 01` (context);
  advance the sequence; use `stopCount <= totalCount <= 100`; write entries as
  htons u16; never include record 90 in the same bundle after the stop; keep the
  payload length and records unchanged.
- **What remains before code:** server `Bundle` still has no control fields (no code
  was changed here); a future codec change must preserve normal bundles' captured
  header bytes, and a test must cover a record-1 bundle with one stop entry plus
  later live hook/visual verification. Blocking unknowns: runtime effect of the
  piggybacked stop, canonical semantics of the `+0x08`/`+0x31` flags, and whether
  any official server actually sends embedded stops. Related open item:
  [pending-peer-close-ghost](../pending/peer-close-ghost.md).
