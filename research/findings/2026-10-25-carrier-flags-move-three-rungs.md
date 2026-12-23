---
id: finding-2026-10-25-carrier-flags-move-three-rungs
date: 2026-10-25
title: Carrier flags move the last three rungs; the rung-15 transport claim was corrected
status: corrected
replaced_by:
evidence: [decompile, capture, live, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x3, 0x79, 0x663]
functions: [0x1407cd050, 0x1407cd1e0, 0x14167cc70, 0x141680460, 0x141680f70, 0x14173edd0, 0x1417abe30, 0x146447ac0, 0x146455ec0, 0x1464768a0]
cards: []
runs: [session-20261018T1135Z-minimal-position-bundle-negative]
source: research/atlas/meanings.md:398-484
---

### The last three rungs are Carrier state, not messages

This is the single most important correction in this inventory, and it was in the
client's own log the whole time. The 1.460 official session's `Game.log` shows:

```
08:27:55.006  GameConnectionWrapper: start actor game connection
08:27:55.006  Update state WaitingForREPConnection to new state WaitingForActorGameConnection
08:27:55.105  GameConnectionWrapper: actor game connection succeeds
08:27:55.105  Update state WaitingForActorGameConnection to new state WaitingForSpawnPoint
08:27:55.209  [GameMessagePort] LevelInfoChanged
08:27:55.381  GameConnectionWrapper: spawn point found
08:27:55.381  Update state WaitingForSpawnPoint to new state WaitingForPlayerSpawn
```

So the transition out of state 15 is the **actor game connection succeeding**, and
the transition out of 16 is the **spawn point flag**. Three tiny leaf functions
read those Carrier flags, and their addresses on 1.460 are verified:

| Carrier flag | Address on 1.460 | Body |
| --- | --- | --- |
| `[carrier+0xA0] == 2` | `0x145A934A0` | `cmp dword [rcx+0xA0],2 ; sete al ; ret` |
| `[carrier+0xBC8]` | `0x145A916F0` | `movzx eax, byte [rcx+0xBC8] ; ret` |
| `[carrier+0x252]` | `0x145A934F0` | `movzx eax, byte [rcx+0x252] ; ret` |

None of the three has a `.pdata` entry (no stack, no frame), which is normal for a
leaf and is why walking the function table cannot find them.

**What this means for the rung that was blocked.** _(Superseded 2026-11-05: the
paragraph below is falsified by measurement — see `odd/tasks/carrier-inbound.md`
L34/L36/L7. Rung 15 IS moved by the `0x65c` self-ident handler, which writes
`[carrier+0xA0]=2`; the client does not parse that record against the Rust server
because the post-registration ladder never reaches its stream parser.)_
Rung 15 is *not* a message. It
is not `ClientAddEntryMsg` (`0xa4`), and it is not the 21-byte body the lab carries.
A private server moves the client out of 15 by completing the Carrier actor game
connection, which is a transport job. `PlayerManagerSelfIdentificationMsg` still
exists and its handler still spawns the player, so it belongs to the rung-17 path,
not to rung 15. The `0xa4` actor-id message is what tells the client WHICH actor it
is, which is a precondition for that spawn, not the transition itself.

**`0xa4` is byte-order-confirmed against a second record (2026-11-09).** The card
used to carry its one field as `opaque(actor_id)`, which the codegen gate refuses,
so `everfall-wire` had no `0xa4` codec at all. The field is a plain 16-byte GUID and
the vocabulary has `guid16`, so the card now emits `MsgClientAddEntry`. What earned
that promotion is a cross-check rather than a re-read of the same bytes: the id
`1a 95 4a bc 4b 31 85 bf be 37 c3 d8 59 26 18 e0` read big-endian is
`0x1a954abc4b3185bf`, and the client's own `0x1098` `SyncToClient` carries exactly
that value as its second head u64 `local_actor_id_word0` (`bf85314bbc4a951a` read
little-endian) - two different records, two different directions, one identity. The
test `client_add_entry_names_the_same_actor_the_time_sync_does` asserts both
spellings, so the byte order cannot silently flip.

Three rungs stalled the ladder, each for a different reason, and the reason
matters more than the status:

- **15** — **corrected 2026-11-05: NOT a transport question.** It is moved by the `0x65c` handler (see L36/L7). The rung is left when the Carrier
  actor game connection reaches state 2 (`[carrier+0xA0] == 2`, getter at
  `0x145A934A0`), not when a message arrives. `ClientAddEntryMsg` carries the
  player's 16-byte actor id and arrives immediately before level info, but it is a
  precondition for the spawn rather than the transition.
- **17** — the record and its payload layout are verified, including the actor id
  at 29,731 and the position at 38,332/38,336. The 48 fragment boundaries are now
  measured live and all 48 fragments are named; see the spawn row.
- **presence** — `AddActorMessage` is wire `0x79`, not decimal `449`, and its head is a
  proven 16-byte fixed read that is *not* proven to be an actor id.

The one rung with no wire type at all is greetings, because it is a Carrier
command rather than a message. That is the complete map: 15 states, four rungs
with verified wire forms, one rung answered by a Carrier flag, and two open with a
named reason each.

| Rung | Client state it moves | What it is | Evidence |
| --- | --- | --- | --- |
| Registration response | `WaitingForREPConnection` (14) → `WaitingForActorGameConnection` (15) | Wire type `0x3`, 88 bytes, **decoded on `30fe6461…` and matched to the 1.365 replay** (`0x1_T0x3_R.bin`): header `00 01 03`, then f1 `u32` BE `0` at `0x03`; f2 `u64` BE `0x0B888D68706C415B` at `0x07..0x0e`; f3 a prefix-varint-length (`0x20` = 32) opaque block at `0x0f/0x10`; f4 a prefix-varint-length (`0x23` = 35) string `[RETAIL].Javelin.1.365.6031.6006993` at `0x30/0x31`; f5 four bool bytes `01 00 00 01` at `0x54` (4+8+1+32+1+35+4 = 85 body + 3 header = 88). The MARSHAL is `0x1407cd050` and the UNMARSHAL `0x1407cd1e0` (facet vtable `0x147f47950`); they agree field for field. **Corrections:** the old read treated `0x0b` and the following 8 bytes as separate fields - they are one `u64` BE; and the leading `#` of the version string is its length byte `0x23`, not content. The handler `FUN_1464768a0` on `30fe6461…` (vtable slot `0x148503e28`) logs `received registration response from REP`, passes the message to the virtual setter at **`+0x2d0`** with the label **`Server version`** (`.rdata` `0x1484ffe38`), then reads the client's own version through slot **`+0x50`** of the client object and writes it through slot **`+0x110`**. It does not compare the two; whether anything behind those slots does is unmeasured. **Measured live 2026-10-26:** the lab still declares `[RETAIL].Javelin.1.400.6031.6004151` (`v3.py:23`) to a 1.460 client and the client logs exactly that, so the recommendation below is not yet in the code. Two independent signals therefore agree: the handler names the field, and the captured body contains it. The server reports its own build, and in that capture server and client agreed at 1.365, so a 1.460 client should be sent `server_version` = `[RETAIL].Javelin.1.460.6033.6024067` (35 bytes, length byte `0x23`), with f5 `00 00 00 00` (the 1.365 capture carried `01 00 00 01`, which a 1.400+ client reads as AC-required - candidate). This rung is a version handshake, not a gameplay body. | version string verified |
| Greetings | GridMate peer handshake | A **Carrier command**, not an application message: `Cmd_Greetings` = command byte 1 inside a Carrier record. It has no type-table slot, the 1.460 image contains no `Greeting` string at all, and the 1.365 replay has no record for it among its 177. The ladder's first typed exchange is the client's `RegistrationRequestV3Msg`, not a greeting. | transport-level, no typed record |
| Self identification | `WaitingForREPConnection`/`WaitingForActorGameConnection` (15) -> `WaitingForSpawnPoint` (16) | `PlayerManagerSelfIdentificationMsg`. The client handler is `FUN_146455ec0` on SHA-256 `30fe6461...`: it logs `PlayerManagerSelfIdentification`, returns early when the game or client-SDK pointer is null, copies the message into the player-manager component, sets an identified flag at component `-0x7f0`, and either spawns from the debug cvars or delegates to `FUN_14167cc70`. Its decoded struct is `0x38` bytes: `0x00` u32, `0x08` `std::vector<u32>` (24 bytes), `0x28` u8, `0x2c` u64, `0x34` u32. Only `0x28` is named: non-zero switches placement to the debug cvars and skips the real spawn. **The body is now measured** (2026-10-26): a 135-byte prefix, a **56 x 56 grid of big-endian `u32`** (12,544 bytes) whose cells are an 8-value enum with `0xFFFFFFFF` = empty, and a 27-byte tail; `struct+0x00` is 56, the grid side, and the vector holds 3,136 elements. Two 16-byte GUIDs are redacted (prefix `0x05`, tail `0x3192`) and only the prefix one has a lever. The grid's meaning is **now known (2026-10-29)**: it is a **consumed spawn-distribution layout** - the handler delegates into `FUN_14167cc70` -> `FUN_1417abe30` -> `FUN_141680460` -> `FUN_14173edd0` (side = round(sqrt(count)) = 56) and `FUN_141680f70` `CalculateEvenDistributionPosition`, which reads the vector and each cell as a spawn-group key and maps a cell index to world by `14336.0/56 = 256` units. **Direction corrected: `0x65c` is server -> client** (replay `R`), so the server encodes it. Only the per-value meaning of the `0`..`6` ids is unnamed. The message is registered in `Javelin::ClientMessagesTrait`, the same trait as `LevelInfoChangedMsg`. (Superseded text removed 2026-10-26: this paragraph used to say `0x65c` was `LastSpawnedBotCharacterId`, and later that the wire order was open by one byte -- the first was the adjacency defect corrected in `b7d106e`, the second was a wrong model now replaced by measurement.) | handler, struct and body measured; grid semantics unnamed |
| Level info | `WaitingForSpawnPoint` (16) → `WaitingForPlayerSpawn` (17) | `LevelInfoChangedMsg`, wire type `0x663`. The handler is `FUN_146447ac0` on `30fe6461…`, the next virtual slot in the same vtable as the self-identification handler, and it reads only three struct offsets: `+0xa1`, which it logs as `levelInfo.m_clientContextInstanceId`, `+0xa2`, and `+0xa8`, which it compares against the slot it cached last time and **returns early when they match**. The body is parsed end to end on the 1.365 replay record `0x10_T0x663_R.bin`, 110 bytes: `00 01 a3 19`, `14`+`NewWorld_VitaeEterna`, `1e`+`coatlicue/NewWorld_VitaeEterna`, four big-endian floats `2048.0 / 16.0 / 12272.0 / 10250.0` at `0x38`, `u64` zero at `0x48`, `01 01 00 00` at `0x50`, an 8-byte per-record nonce at `0x54`, `65 03 00 00 00 00 01 01 01 00` at `0x5c`, and the 8-byte `level_context_key` `00 00 00 c1 7f 9b e4 8f` at `0x66`. The key is named: it is the dedup key, proven by the early return above and independently by the lab's own capture note that a repeated `0x663` with the same key is ignored. | partial, measured |
| Spawn | `WaitingForPlayerSpawn` (17) → `InGame` (18) | Record type `0x8`, record id 1, 48 fragments, 46,393 payload bytes. **Measured on the 1.365 replay** (`0x6c_T0x8_R.bin`, 46,407 bytes total): `00 01 08` then a run of `01`/`00` flags to `0x0b`, then the varint `d9 a9 05` = 46,393, and exactly that many bytes follow. The payload is `[record_id = 1][fragment_count = 0x30 = 48][48 fragments]`, where a fragment is `[varint key][varint type_index][payload]` with **no length field**. Verified offsets inside the payload: `actor_id` 16 bytes at 29,731 (preceded at 29,727 by `00 00 00 02`), `position_x` BE f32 at 38,332 = 9343.6416, `position_y` BE f32 at 38,336 = 2786.7327. The actor id bytes match the constant the deleted crate pinned, byte for byte, and the 1,802 redacted bytes match its declared redaction count. The capture carries this same record **24 times** and all 24 payloads are byte-identical, so it is fully static. The 48 fragment boundaries are **not** derivable from the bytes -- a byte walk on the small variant (record id 1, 9 fragments, 7,152 bytes) is exhaustive and admits only a degenerate path, so the constraints are insufficient, not merely expensive. They were **measured live** instead (2026-10-18, 25 identical copies), and every fragment is now named by its type index; see "The 48 spawn fragments, named". The position sits in fragment 36, `ALCReplicatedState`. | layout verified, all 48 fragments named; payloads are baseline/delta, not fixed layout |
| State stream | keeps the connection indicator quiet | The **ongoing** variant: record id 1 at 7,167 bytes with a fragment count byte of 9, carried at seq 0x73, 0x98, 0x9a, 0x9c and 0x9e. Its head is `00 01 08 01 <seq> 01 01 01 01 00 00 <len varint> 01 09`. It carries no position at all, which is why the spawn record is the server's only lever on where a player starts. The spawn itself is re-sent 24 times byte-identically, so the stream is a verbatim repeat rather than an update. | measured effect, unknown body |

Chunking is a transport fact, not a game fact. A record bigger than about 256
bytes was acknowledged and never delivered when sent as one datagram
(measured 2026-09-24). The working cut is 1100 byte chunks, one chunk per
50 Hz tick. The datagram ceiling is 1200 bytes. Above the path MTU a lost
fragment loses the whole datagram.

## Correction

Rung 15 is not moved by a transport job; the `0x65c` self-ident handler writes `[carrier+0xA0]=2` and moves it.
