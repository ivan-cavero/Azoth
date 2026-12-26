---
id: finding-2026-12-25-loaded-ammo-fields
date: 2026-12-25
title: The loaded-ammo members have a u8 count and a u64 field, applied per hand slot with rollback
status: current
replaced_by:
evidence: [decompile, capture, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x8]
functions: [0x146952800, 0x146856300, 0x146772d80, 0x1468394a0, 0x14165aec0, 0x14693dd20, 0x14693dd63, 0x1468ad710, 0x142bef860, 0x142beabb0, 0x142be7a50, 0x1468edfc0, 0x1468bf990, 0x1468c02a0, 0x14428e4d0]
cards: [codec.paperdoll-private-group]
runs: []
source: zword decompile of stock client 30fe6461 and the captured spawn wire 8 key 62, 2026-12-25
---

## Answer (measured live 2026-12-25, run-20261225-shield-and-bag)

Bow and musket shoot and reload with no ammunition worn or carried, and the client shows no counter and no slot for it.
So this build plays as if `javelin.enable-ammoless-weapons` were on; its value was not read. The blunderbuss was not
tested.

## Question

What are the byte and u64 of `mainHandOption1LoadedAmmoData` / `mainHandOption2LoadedAmmoData` (private group 1 members 8 and 9), and who consumes them after apply 0x146772d80?

## Measured (code and capture)

### Wire codec

- Reader 0x146952800: one raw byte (via 0x14087a330, 0 or 1 presence) then u64 big-endian (via 0x14087af30, 8 bytes + 64-bit byte swap). The byte and the u64 are stored in the decoded member record with the u64 at member+0x28 and presence at member+0x58; the state apply reads the member payload at member+0x10 (byte at payload+0x08, u64 at payload+0x18).
- Writer 0x146856300: writes the same byte via 0x140876e10 and the same u64 via 0x140877280.
- Capture (wire 8 key 62 private group 1, payload [1659,1668) and [1668,1677)): member 8 = `00` + u64BE `18abda37cae0540c`; member 9 = `00` + u64BE `18abda37cae057f4`.

### Apply path

0x146772d80 calls `sub_1468394a0(component, 0x18, state+0x1848)` for member 8 and `sub_1468394a0(component, 0x19, state+0x18b0)` for member 9 (member object bases +0x1838 / +0x18a0).

`sub_1468394a0(rcx=component, rdx=slotAlias, r8=memberPayload)`:
- Looks rdx up in the 3-entry table `g_1485175a8` read from .rdata: `{0x18, 0x19, 0x1a}` = paperdoll slot ids 24, 25, 26 (main-hand option 1, main-hand option 2, and a third option not carried by the two state members). Out-of-table returns the zero object at `g_148517500`.
- `v1 = *(component+8)` (the character/player object); `v3 = *(v1+0x2668)`; if non-null and virtual `+0x58` returns v5, `v4 = (uint16)vfunc_8(v5)` (a 16-bit value from the current weapon/ammo interface).
- Per-slot record on the component: `base = v1 + slot_index*0x60`; fields: `base+0x2860` byte, `base+0x2870` u64 (via `sub_14165aec0(dst, src)` which copies only `src[1]` into `dst+8`), `base+0x2890` byte, `base+0x28a0` u64, `base+0x28a8` u16 and `base+0x28aa` byte.
- Branch: if `v4 < *(uint16*)(base+0x28a8)` it writes the member byte to `base+0x2890` and the member u64 to `base+0x28a0`; otherwise it writes the byte to `base+0x2860`, the u64 to `base+0x2870` and sets `base+0x28aa = 1`. The active/pending reading of the two copies is inferred from the next functions.

### Consume path

0x14693dd20 (split function; tail 0x14693dd63 decompiled) walks the same three 0x60-stride records at `rbx+0x2860`, `+0x28c0`, `+0x2920`:
- Per slot, `v3` is a u8 from a virtual call; condition `*(u64*)(slot+0x2878) != rsi || *(u8*)(slot+0x2860) <= v3`: the update block runs only when the stored u64 at slot+0x18 matches rsi and the stored count is greater than v3 (a decrement/consume).
- On that branch it reads `v6` = u16 at `+0xa` of the object returned by virtual `+0x70` on `*(rbx+0x2668)`, and if flag `slot+0x28aa` is set, copies pending byte `slot+0x2890` to `slot+0x2860` and the pending u64 to the active u64 (`sub_14165aec0(slot+0x2898, slot+0x2868)`), then stores `v6` at `+0x28a8`, clears `+0x28aa`, and stores `v3` at `+0x2860`.
- The u64 compared at `+0x2878` is distinct from the wire u64 at `+0x2870`; it is not written by 0x1468394a0.

### Rollback path

`sub_1468ad710(rcx, rdx=u16)` compares its u16 argument with per-slot u16 fields at `0x26f8`, `0x2758`, `0x27b8`; when `rdx > stored` and the flag (`0x26fa`/`0x275a`/`0x27ba`) is 0, it logs `"PaperdollComponent" / "LoadedAmmoData rolledback"` (strings 0x14853aef0 / 0x148553a70), copies the pending pair (byte and u64 at `+0x30`/`+0x40` of each slot: e.g. `0x26e0`/`0x26e8+8` to `0x26b0`/`0x26b8+8`) and sets the flag. The three blocks at 0x26b0/0x2710/0x2770 have the same 0x60 stride as the component record (active +0x00/+0x10, pending +0x30/+0x40, version +0x48, flag +0x4a).

### Names present in the client

- Reflection type names: `LoadedAmmoData` (string 0x148539bf8, accessor 0x1468bf990) and `ReplicatedLoadedAmmoData` (0x148539b80, accessor 0x1468c02a0). Their field tables were not decoded.
- UI bus bindings registered by 0x1468edfc0: `GetAmmoCount` (0x148554a20) and `GetMaxAmmo` (0x148554a30), both tail thunks to virtual slots +0x60/+0x68 (0x1405715f4 / 0x1405715fc).
- Action condition `ActionConditionIfAmmoLoaded` (0x1481214d0, factory 0x142beabb0, evaluate 0x142bef860) reads `ComparisonAmmoCount` and `CompareToFullClip` (strings 0x148121518 / 0x148121530) plus `ComparisonType`. It compares an ammo count against a configured count or the full clip; the count source is read through 0x142a4cc70/0x142a4d030 and is not decoded.
- Reticle strings: `Hud.LocalPlayer.ReticleAmmo.LoadedAmmo` (0x148324f50), `.Arrows`, `.Bullets`, `.SiegeAmmo`; 0x14428e4d0 references `AmmoOverLoad`, `NoAmmo`, `AmmoUsed` (0x148325008/18/20) as data keys. `NoAmmo` here is a data key, not proof of the "no ammunition" text.
- Also present as strings only: `MaxLoadedAmmo`, `AutoReloadAmmoSeconds`, `CurAmmo`, `AmmoCount`, `m_usesAmmo`, `m_maxAmmo`, `m_curAmmo`, `Ammo Count to Consume`, `AmmoCountToConsume`.
- Client registry: only two loaded-ammo messages, both PaperdollComponentServerFacet debug requests: `0x12cd PaperdollComponentServerFacet_DebugSetLoadedAmmo` and `0x12ce PaperdollComponentServerFacet_DebugConsumeLoadedAmmo`. Their handlers and layouts were not decoded here.

## Inferred (candidates, not proven)

- The u8 is the loaded shot count: it is compared and decremented in 0x14693dd63 and compared against a clip/count in the action condition; the capture value 0 is consistent with no loaded shot.
- The u64 is an ammo identifier (candidate item/definition id or ammo source instance); it is 8 bytes and is always copied with the count. The captured pair `0x18abda37cae0540c` / `...57f4` decodes as 1777754411089548300 / ...549300 = 2026-05-02T20:40:11.0895483Z / .0895493Z (1000 ns apart), which also fits a nanosecond timestamp; neither a clock nor an id is proven.
- The two per-slot copies (0x2860/0x2870 vs 0x2890/0x28a0) are active and pending; the 0x28aa flag marks a pending copy moved back on completion, and the u16 version triggers rollback of stale updates.

## Open questions

- Name the u8 and u64 with code proof: callers of 0x14693dd20, the u64 at slot+0x18 (+0x2878), 0x146c09290 and 0x14616d7b0 (both read these fields), the 0x12cd/0x12ce writer/reader and handlers; find the "no ammunition" path and the reload action.
- Decode the field tables of LoadedAmmoData/ReplicatedLoadedAmmoData; name where GetAmmoCount reads the count.
- Server consequence: currently the server replays the captured 9 bytes for both main-hand options (byte 0 + captured u64). A correct server must know whether the byte is the client-authoritative loaded count and whether the u64 is a definition/item id; until named, keep replaying the captured bytes. Smallest test: set byte nonzero and u64 to a known ammo item in a live client and read the reticle/condition result (pending until live allowed). Pending item linked: pending-loaded-ammo-fields.

## Step 2: shooting and reloading (2026-12-25)

### Is there a client->server message for a shot or a reload?

Measured, from message-names.json and the message object vtables (writer +0x60 / reader +0x68, name accessor +0x08):

| wire | name | message vtable | compose path in the client |
| --- | --- | --- | --- |
| 0x635 | ActionListComponentServerFacet_ReceiveInputFromClient | (already decoded, finding-2026-12-24-input-frames-carry-the-actions) | measured live: carries the attack press/held bits 168/191 and draw/sheathe 428 |
| 0x63d | ActionListComponentServerFacet_FireProjectile | 0x14838f250 (writer 0x14487dc90, reader 0x14487de10) | **no builder**: the only reference to the vtable in .text is the unmarshal ctor 0x14487e740 (search-const single hit); client does not compose 0x63d in this build |
| 0xa9f | ActionListComponentServerFacet_RequestSpreadshot | 0x148386cf8 (writer 0x14481d590, reader 0x14481d7c0) | builder 0x1448260f0, only caller 0x144848bd0 = vtable_148387b70 slot_259 (ActionList component method); body is a 0x480-byte nested structure (writer helper 0x14481ead0, reader helpers 0x144827e20/0x14482e440), not decoded field by field |
| 0xafe | ActionListComponentServerFacet_QueueAction | 0x1483864f8 (writer 0x1426d64f0, reader 0x142a57a30) | builder 0x144825f00, only caller 0x144845300 = vtable_148387b70 slot_70; body = shared 16-byte head + u32BE (action id candidate, unnamed) = 20 bytes |
| 0x12cd / 0x12ce | PaperdollComponentServerFacet_DebugSetLoadedAmmo / DebugConsumeLoadedAmmo | debug requests | not decoded; debug only |

- No client->server message named Reload, ReloadWeapon, StartReload or similar exists in the registry (only DEBUG_ReloadMannequin 0x653, DebugReloadBuffItems 0x12f8, ReloadDataTables 0xf63, DebugReloadProceduralDatasheets 0x1b2e). The UI strings ReticleReloadStart/ReticleReloadEnd, ReloadTime, FullReload, AutoReloadAmmoSeconds and Hud.LocalPlayer.ReticleAmmo.* are client HUD/weapon-stat strings, not message names.
- Therefore the observed normal attack path is the 0x635 input frames (attack press/held bits already measured) with the server running the action script; 0x63d is not composed. 0xa9f RequestSpreadshot and 0xafe QueueAction do have client builders and are C2S candidates for ability/spread actions; whether a normal bow/musket shot or reload sends them is **not proven**. A live capture of one musket/bow shot must show whether any wire other than 0x635 leaves the client.

### The loaded-ammo fields (more code proof)

- Class identified: vtable 0x14853a220, name accessor 0x146825ac0 returns **"PaperdollComponent"** (string 0x14853aef0). The 0x60-stride loaded-ammo records at +0x2860/+0x28c0/+0x2920 live in PaperdollComponent; apply 0x146772d80 passes member 8 to slot alias 0x18 and member 9 to 0x19.
- Full handler 0x14693dd20 = PaperdollComponent vtable 0x14853a220 +0x188 (slot 49): takes (component rcx, item id rdx). It resolves the item with 0x145ce4300(rdx) into v3, reads a u8 value v6 through virtual slot +0x60 on the object at component+0x98 with the same id, and:
  - if the cached item pointer at component+0x2878 differs from v3 OR stored byte component+0x2860 <= v6: it does nothing;
  - otherwise (same item and stored byte > v6) it reads u16 at v7+0xa from the current weapon object (component+0x2668 virtual +0x70), moves pending byte/u64 into active when flag +0x28aa is set, stores that u16 at +0x28a8 (max ammo candidate), clears +0x28aa and writes the new u8 v6 to +0x2860.
- That proves the u8 (+0x2860 active / +0x2890 pending) tracks a **count that decreases when the ammo stack decreases** and is refreshed from an inventory/ammo item quantity: **loaded shot count** (candidate name; proven behaviour is a decreasing u8 tied to the ammo item, exact label not yet cross-checked against the HUD/live).
- The wire u64 (+0x2870 active / +0x28a0 pending, member+0x28) is copied by sub_1468394a0 / sub_14165aec0 and rolled back, but no code found yet compares or decodes it; the cached item pointer compared in 0x14693dd20 is at +0x2878 (separate field, not the wire u64). Its meaning (ammo item instance/id vs nanosecond timestamp: captured 0x18abda37cae0540c / ...57f4 = 2026-05-02T20:40:11.0895483Z / .0895493Z, 1000 ns apart) stays **unknown/candidate**.
- Candidate consumers of the pending copy: script/UI getters 0x147df9b00 (reads component+0x2890 via sub_14029cc30) and 0x147df8010 (reads component+0x2898 via sub_1419491b0); no caller found (vtable/table dispatch), meaning unproven.

### What makes the client refuse to shoot

- **Candidate, not proven by code**: ActionConditionIfAmmoLoaded (factory 0x142beabb0, evaluate 0x142bef860) reads ComparisonAmmoCount and CompareToFullClip plus ComparisonType; the reticle binding 0x14428e4d0 maps the data keys AmmoOverLoad, NoAmmo, AmmoUsed; the HUD reticle strings are Hud.LocalPlayer.ReticleAmmo.LoadedAmmo/Arrows/Bullets/SiegeAmmo. The game-mode flag DisableAmmoConsumption exists (string 0x1481b8a38, function 0x1432d1d20).
- Not yet found: the exact call that suppresses an attack when the loaded count is 0 (the condition's count source and the action/ability binding to ActionConditionIfAmmoLoaded were not traced). Until traced, the server should not reject a shot on its own; it must run the action script on 0x635 and keep the loaded ammo state consistent (byte = shots loaded, u64 replayed as captured).
- Server effect of the loaded-ammo members: owner-only private group 1 carries 1 byte + u64 for main-hand options 1 and 2; a remote player does not receive them. The client rolls back and decrements its local copy; a server that wants a visible reload/counter must send the member with a newer u16 state version and the right count; until the u64 is named, replay the captured u64 and byte 0.

## Config var javelin.enable-ammoless-weapons (2026-12-25)

- The name is listed in research/derived/config.json line 4342 (group javelin) and is a string in the exe at 0x1480793e0; declared/registered by 0x1400b4cf0 (and a duplicate init function 0x1401f2940) with the StackConfig name and default slot structure (no literal default value in those functions).
- It switches the ammo gate: function 0x14181b4f0 (vtable_148052e68 slot_1) calls (*(*r8+0x1498))(r8, "javelin.enable-ammoless-weapons"); when the bool is true it returns bypass and skips the ammo-slot checks. It appears in the archery/firearms actionlists as the bypass for the IfAmmoTypeInSlot / IfAmmoLoaded gates (finding-2026-12-25-weapon-mannequin-fragments-and-tags).
- Default value: not yet found in a cfg/pak entry (pak index has no stackconfig cfg; the declaration does not encode it). Candidate: enabled in this client because the live client shows no ammunition slots in the panel, no cartridge stack in the bag (our server sends ShotT5 x200), and the bow aims/shoots with no counter; verify by setting the var in cfg and comparing. Server consequence: if the client default is on, ammo UI and ammo gating are disabled client-side; the server should still store/send ammo stacks and loaded-ammo counts normally, and must not require an ammo message from the client (none exists).
