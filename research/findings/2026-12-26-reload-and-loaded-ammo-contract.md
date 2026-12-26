---
id: finding-2026-12-26-reload-and-loaded-ammo-contract
date: 2026-12-26
title: Reload is a client actionlist state rule with no C2S message; the server must own loaded ammo and reload time
status: current
replaced_by:
evidence: [static-data, decompile, live, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033, 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x635, 0x8, 0x12cd, 0x12ce]
functions: [0x14670e8e0, 0x1468394a0, 0x14693dd20, 0x1468ad710, 0x142bef860, 0x142ba7530]
cards: [codec.paperdoll-private-group, msg.action-list-receive-input-from-client]
runs: [run-20261225-shield-and-bag, run-20261224-input-timeline]
source: static actionlist and datasheet analysis 2026-12-26, cross-checked with existing live findings
---

## Measured

Build `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033` (static
actionlists/datasheets) and private `97f17df3...` live observations already recorded in
`2026-12-25-loaded-ammo-fields` / `2026-12-25-shot-record-and-ammo`.

### No reload C2S message

- The message registry has no `Reload`/`ReloadWeapon`/`StartReload` C2S message. The only
  reload-named wire types are debug/other: `0x12cd`/`0x12ce` are
  `PaperdollComponentServerFacet_DebugSetLoadedAmmo` / `DebugConsumeLoadedAmmo`, and
  `0x653`, `0x12f8`, `0xf63`, `0x1b2e` are unrelated debug/data reloads.
- Normal shot transport is `0x635` input frames (`AttackPressed=168`, `AttackHeld=191`,
  list 2 shot body). `0x63d` FireProjectile has no builder in this client; the client
  builders for `0xafe` `QueueAction` and `0xa9f` `RequestSpreadshot` exist but no live
  evidence shows either going out for a reload or a normal shot.

### Input bindings and actionlist reload rules

- `defaultprofile.xml` / `research/derived/input-contract.json`:
  `ability1` = q, `ability2` = r, `ability3` = f, `rune_ability` = g, `reload` = r
  (press only; xbox `xi_shoulderl`); `attack_primary` = mouse1; `aim_draw` = mouse2. The
  same r key is bound to both `ability2` and `reload`; actionlist context decides which
  state consumes it.
- `playeractions_firearms.actionlist`:
  - `Firearm_Reload_SubState` (line 1423) is enabled by `IfInput InputName="reload"` with
    `Not AttackAction` and aim-state checks; its `<Reload>` activity is
    `ReloadTime="1.0"` default and `ReloadTime="0.66"` under condition `1H_Ranged`.
    Deactivation has `ReloadFinished`; the Blunderbuss `WeaponReloaded` marker inside the
    action runs `<SetLoadedAmmo Default FullReload="true" OnEnter="Set"/>`; the Rifle
    marker clears the `ReloadRequired` tag.
  - `Firearm_Reload_FullBody` (line 2251) requires ranged tags and `Prone` plus reload/aim
    markers; its `<Reload>` is `1.90` default and `1.50` for `1H_Ranged`; deactivates on
    `ReloadFinished`.
- `playeractions_ability_musket.actionlist`: `Musket_ShootersStance_Reload_SubState`
  (line 2302) has `<Reload><Default ReloadTime="1.0"/></Reload>`, checks
  `ReloadFinished` / `WeaponReloaded`, and carries the same status effects.
- `playeractions_archery.actionlist`: `Bow_Reload` (line 1511) and `Bow_Reload_Charged`
  (line 1574) have activation `Not(True)` commented `"Only triggered through
  TransitionInstant"` and **no `<Reload>` activity**; they are transition-driven. The
  `Reload_Bow` condition (line 2018) requires `IfInput InputName="aim_draw_active_virtual"`
  plus bow/rifle/blunderbuss tag and either
  `javelin.enable-ammoless-weapons` or `IfAmmoTypeInSlot` with arrow/cartridge ammo. Its
  deactivation includes `IfFragmentDone`, prone, sheathe and teleport.
- Blunderbuss ability actionlists use `SetLoadedAmmo` and `AddLoadedAmmo`:
  - `Ability_Blunderbuss_ClawShot` `AddLoadedAmmo` default 0, conditional
    `ClawShot_Overload_Enabled` -> 1;
  - mortar fire `SetLoadedAmmo AmmoCount=3` (or 4 under `MobileOverload`);
  - `SetLoadedAmmo AmmoCount=0 OnEnter NoEffect OnExit Set` on exit;
  - overload/perk paths `AddLoadedAmmo AmmoCount=1` and `SetLoadedAmmo AmmoCount=2`;
  - gates `IfAmmoLoaded ComparisonAmmoCount="0"/"3"/"2"` with comparison types.

### Loaded ammo wire and state

`PaperdollComponentReplicatedState` private group 1 members 8 and 9 are
`mainHandOption1LoadedAmmoData` / `mainHandOption2LoadedAmmoData` (card
`codec.paperdoll-private-group`): 9 bytes each = raw byte + u64 BE (a byte count
candidate and an unknown u64). Apply `0x1468394a0` writes them to per-hand-slot records;
`0x14693dd20` consumes/decrements the byte when the ammo stack decreases; `0x1468ad710`
logs `"LoadedAmmoData rolledback"` and restores pending/active pairs. The action condition
`ActionConditionIfAmmoLoaded` (`0x142bef860`) checks `ComparisonAmmoCount` /
`CompareToFullClip`; reticle data keys `NoAmmo`/`AmmoUsed`/`AmmoOverLoad` exist. The
`javelin.enable-ammoless-weapons` config bypasses the `IfAmmoTypeInSlot` gates; live
bow/musket shot without carried ammunition (`run-20261225-shield-and-bag`), blunderbuss
not tested live.

### Weapon values (datasheet)

Bow: `MaxLoadedAmmo` 0, `AutoReloadAmmoSeconds` 0, `AmmoType` Arrow.
Musket: `MaxLoadedAmmo` 1, auto reload 0, `AmmoType` Shot.
Blunderbuss: `MaxLoadedAmmo` 2, `AutoReloadAmmoSeconds` 1.46, `AmmoType` Shot.
Staves/gauntlets: no loaded ammo; magic spends mana (mana cost table).

## Inferred

- Reload is predicted client-side by actionlists; the client has no reload message to the
  server. The server sees only the reload input bit (not yet measured; candidate slot
  button `402`/`115`/`139` from `AbilityInputMapping` is unproven) and must run its own
  reload timer by the server tick:
  - standing / ADS firearm sub-state duration 1.0 s (0.66 s for 1H_Ranged);
  - prone full-body path 1.90 s (1.50 s for 1H_Ranged);
  - Musket ShootersStance reload 1.0 s;
  - Bow has transition-driven reload actions without a `<Reload>` timer, so its timing
    must come from the action fragment (`Bow_Reload` duration) rather than a ReloadTime
    attribute.
- Bow and Musket do not set loaded ammo explicitly in the reload action; their loaded
  count comes from the weapon's max/loaded-ammo rule and paperdoll state, while
  Blunderbuss uses `FullReload=true` on `WeaponReloaded`. The server must own the loaded
  count per main-hand option and send updated `mainHandOption*LoadedAmmoData` (currently
  only byte+u64 layout is carded; the byte is candidate count, the u64 is unnamed, so
  encoding the split count is blocked until the card is hardened).
- `AutoReloadAmmoSeconds` 1.46 on Blunderbuss is likely the automatic reload interval,
  but no live timing measured it; do not treat it as proven.

## Not tested / unknown

- The actual 0x635 bit for `reload` (R) and for `ability1/2/3` is not measured.
- Live duration of each reload path (`1.0`, `0.66`, `1.90`, `1.50`, bow fragment),
  whether `AutoReloadAmmoSeconds` 1.46 triggers automatically, and whether the server sees
  any `0xafe`/`0xa9f` on reload or ability use are unmeasured.
- The u64 half of `LoadedAmmoData` and whether client can overwrite the count locally
  before the server rollback are still unknown; no ammunition stack was worn in the
  existing no-ammo live test.

## Server consequence

- Do not wait for a reload message; drive reload from server state and validate the
  client's later shot claim (list 2 / AttackPressed) only if the weapon is loaded, not
  reloading, and the shot interval allows it.
- Minimal implementable piece now: a server timed-action/reload state machine with the
  measured actionlist durations and datasheet `MaxLoadedAmmo` (1/2/0), plus tests for
  shot-while-reloading, empty, too fast and wrong weapon. Wire output of loaded ammo stays
  blocked on naming the byte/u64 and the cooldown/state card.
