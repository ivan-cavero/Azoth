---
id: finding-2026-12-26-ability-and-mastery-message-layouts
date: 2026-12-26
title: Ability and mastery respec messages have exact static bodies; respec response packs a bool and a table index
status: current
replaced_by:
evidence: [decompile, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0xb29, 0x8d3, 0x458, 0xa8d, 0x47e, 0xba, 0xb2a, 0xcb4]
functions: [0x14259f170, 0x14259f180, 0x1465a8bb0, 0x1465a9810, 0x1465b56a0, 0x1465b5a70, 0x1465b5630, 0x146911e30, 0x14656cce0, 0x14656cd40, 0x14656cbd0, 0x146856f70, 0x1430c9f70, 0x1430c9fb0, 0x146596b00, 0x146910fb0, 0x146563690, 0x146563810, 0x146563500]
cards: []
runs: []
source: static analysis 2026-12-26 of stock build 30fe6461, Zword decompilation and message object vtables
---

## Measured

Build `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`. All
messages start with the shared 16-byte head (`local_facet_id` u64 BE then
`local_actor_id_word0` u64 BE), already named by `finding-2026-11-01-shared-u64-head-recovered`.
Body sizes below include that head.

| Wire | Message | Body after head | Total | Writer / reader | Apply | Evidence |
| --- | --- | --- | ---: | --- | --- | --- |
| `0xb29` | `AbilityComponentServerFacet_RequestApplyAbilityPoints` | none | 16 | `0x14259f170` / `0x14259f180` | not decoded | static, prior finding |
| `0x8d3` | `AbilityComponentServerFacet_RequestRefundSpentPoints` | none | 16 | `0x14259f170` / `0x14259f180` | not decoded | static, this finding's vtable dump |
| `0x458` | `ProgressionPointComponentServerFacet_RequestAssignPoolPoints` | three u32 BE (wire order `+0x28`, `+0x24`, `+0x20`; one value bounded `<= 0x1000`) | 28 | `0x143ccbb30` / `0x143ccbb60` | not decoded | static, prior finding |
| `0xa8d` | `AbilityComponentServerFacet_RequestChangeMappedAbility` | u16 BE, u32 BE, u32 BE | 26 | `0x1465a8bb0` / `0x1465a9810` | not decoded | static, prior finding confirmed |
| `0x47e` | `AbilityComponentServerFacet_RequestChangeSelectedTable` | u16 BE table index | 18 | `0x1430c9f70` / `0x1430c9fb0` | `0x146596b00` -> `0x146910fb0` | decompile, this finding |
| `0xba` | `AbilityComponentServerFacet_RequestMasteryTreeRespec` | u16 BE, bool byte | 19 | `0x1465b56a0` / `0x1465b5a70` | `0x1465b5630` -> `0x146911e30` | decompile, this finding |
| `0xb2a` | `AbilityComponentClientFacet_MasteryTreeRespecResponse` | bool byte, u32 BE | 21 | `0x14656cce0` / `0x14656cd40` | `0x14656cbd0` -> `0x146856f70` | decompile, this finding |
| `0xcb4` | `CooldownTimersComponentClientFacet_ClientSyncServerState` | complex state body, delegated to `sub_14666e380` / `sub_1466a1380` | >21 | `0x146563690` / `0x146563810` | `0x146563500` | decompile, layout not decoded |

### `0x47e` selected table

Reader reads one u16 BE into component field `+0x10` (`0x1430c9fb0`); writer writes the
same u16 (`0x1430c9f70`). Apply `0x146596b00` calls `0x146910fb0`, which is the same
selected-table setter used by the respec path: it validates the index against the client
ability-table list (`table count = (array_end - array_start) >> 2`), writes the index to
`component+0x698` and the table id to `+0x684`, and logs
`"RequestChangeSelectedTable: Selected table index (%d) out of range (%d)."` otherwise.

### `0xba` and `0xb2a` mastery tree respec

- `0xba` writer (`0x1465b56a0`) writes the object's u16 field `+0x22` with
  `0x140876e40`, then a one-byte bool from `+0x20` via the stream's byte writer. Reader
  (`0x1465b5a70`) reads a u16 and then a strict 0/1 byte (rejects values >1). Apply
  (`0x1465b5630` -> `0x146911e30`) checks the u16 index against the ability table array;
  if the index is valid it runs the respec flow (`0x1428ca050` / `0x14665b2a0` /
  `0x14665f290`) and on success calls `0x146910fb0(component, index)` to select the
  table. The function also contains `"This function cannot be called outside of a server
  build"` in its flow.
- `0xb2a` writer writes a one-byte bool from object `+0x24`, then a u32 BE from `+0x20`.
  Reader reads the bool then the u32. Apply (`0x14656cbd0` -> `0x146856f70`) stores the
  u32 into `component+0x100` (the pending selected table index). When it is >= 0 and the
  bool is non-zero, it validates the index against the table list, sets `component+0x698`
  to the index and `+0x684` to the table id, calls `0x1469172a0(component, 0)`, then
  resets `+0x100` to `0xffffffff`. The bool and u32 therefore look like a "commit/apply
  selected table" flag and the chosen table index; the exact semantic names are not
  proven.

### Other messages

- `0xb29` RequestApplyAbilityPoints and `0x8d3` RequestRefundSpentPoints are head-only
  16-byte requests, both using the same writer/reader pair `0x14259f170/0x14259f180` as
  the other head-only requests (`0x1676`, `0x969`, `0xc30`). Their apply handlers were not
  traced.
- `0xa8d` RequestChangeMappedAbility wire order is u16 BE, then two u32 BE; reader
  `0x1465a9810` reads the u16 into `+0x28`, reads/validates the first u32 via
  `0x142de8260` (invalid -> error code 4), then stores the second u32 at `+0x20`.
  It matches the earlier static finding `finding-2026-10-29-ability-progression-entry-layouts`.
- `0xcb4` ClientSyncServerState is server->client; its body is the head plus the
  CooldownTimers component state copied with generic serialization helpers
  (`0x14666e380` writer, `0x1466a1380` reader, `0x1466f5290` copy). It is not a flat small
  struct and its field meanings remain unknown.

### Names that are not ability messages

From `research/derived/message-names.json`: wire `0x9d2` named `CooldownSeconds` is
`BotTaskRadCapOnHitch` (trait `Javelin`), `0x183a` named `cooldown` is `InitMsg`
(`WorldEventCoordinator`), and `0x18ae` named `AbilityId` is `BotConditionalIfComparison`
(`Javelin`). They are bot/world types, not ability cooldown protocol.

## Inferred

- The Ability/ProgressionPoint request family is fire-and-forget except for the mastery
  respec response `0xb2a`; the server changes replicated state after `0x47e`, `0xba`,
  `0xa8d`, `0xb29`, `0x8d3`, and `0x458`. There is no `RequestChangeMappedAbility` reply.
- `0xb2a` is the respec/selection response: it names a table index and a bool that says
  whether to switch to it; both fields are validated against the local ability-table
  array.

## Not tested / unknown

- No live records exist for `0xb29`, `0x8d3`, `0x458`, `0xa8d`, `0x47e`, `0xba`, or
  `0xb2a`; field names for `0xba`/`0xb2a` remain layout-only candidates.
- `0xcb4` body layout and the clock/fields of CooldownTimers sync are not decoded.
- Meaning of the bool in `0xba`/`0xb2a` and of the three u32 in `0x458` still requires
  live capture or handler tracing.

## Server consequence

- Rust decoders can be written for `0x47e` (18 B), `0xba` (19 B), `0xb2a` (21 B), and
  `0xa8d` (26 B) from the static layouts; do not emit `0xb2a` until its bool/index
  semantics are confirmed live.
- Validate every index against the server's own ability-table list and refuse out-of-range
  values; never echo a client-chosen table id.
- Put `0xcb4` in the pending list for layout work rather than parsing it opportunistically.
