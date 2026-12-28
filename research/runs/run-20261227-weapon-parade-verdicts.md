---
id: run-20261227-weapon-parade-verdicts
date: 2026-12-28
title: Independent picture verdicts for the live 15-weapon parade (supersedes all-right table)
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 6e1b81436c7114d1cf1a26506d2313a086ddabb47eaadb65d2c44da62911efe0
folder: .azoth/logs/runs/run-20261227-weapon-parade-verdicts
findings: [finding-2026-12-28-observer-cast-clock-restarted]
---

## Question

Independent judgement of the live 15-weapon parade pictures: does each cell show the body leaving rest in A's view, same kind as B self, weapon in hand and returned to rest; compare sent/seen.

## Setup

Material read from `.azoth/logs/runs/run-20261227-weapon-parade-live/` (original session PNGs and CSVs); no game clients, commits or agents. Crops/strips and metrics saved under judge.

## Result

### Calibration first

I can see and distinguish A (observer crop around B) and B (B self view) in the original PNGs.
In `sheet-fire_staff.png` the fire-staff light1 row is not enough: at A +32 ms B holds the staff upright; at A +281 ms (`1798415804635.png`) B swings the staff down/left with an orange flame; at A +531 ms (`1798415804885.png`) B is back near rest. B self shows the cast gesture late: from B +385/+635 ms (`1798415804739.png` / `1798415804989.png`) the right arm is extended with flame/streak; B is near rest by +1384 ms (`1798415805738.png`). The sheet picked +12/+531/+1261 A frames and +135/+635/+1384 B frames, so it paired A after the action with B still in it. Re-checked from original frames, fire-staff light1 is NOT frozen: A body moves at +281 ms.

### Method

- Read only; no clients, commits or agents. Original frames are the session PNGs named in `session-<s>-frames.csv`; actions/times from `session-<s>-actions.csv`; A/B offsets below are ms from action `start_ms`.
- Tight crops and enlarged strips were written to `.azoth/logs/runs/run-20261227-weapon-parade-live/judge/strips/<weapon>/<action>.png`; each strip has the rest frame beside A (crop around B, following B) and B self, with ms offsets in labels. Rest frames are the late rest state of the same weapon with it drawn (magic: late light1; ranged: reloadR; melee: late draw).
- Body-crop diff check: `judge/diff-fixed.csv` (mean absolute RGB difference in the body crop, fixed screen crop for A and self crop for B; noise is the difference between two rest frames of the same weapon).
- World log: the live-session world.log was overwritten at 01:36 by later probes before this review; no per-session copy exists, so sent/seen below is from the live actions and the PASS worktree action data, not from a retained session log.

### Verdict table

`right` = A body leaves rest, matches the kind of movement B shows, weapon in hand/restored, action returns toward rest in the captured window. `wrong` = movement/kind/timing mismatch. `not visible` = action is a no-op in both views. Return-to-rest not captured before next action is noted in proof when relevant.

| Weapon | draw | light1 | light2 | light3 | chain | heavy | block/aim | shot | reloadR | dodge | sheathe |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| fire_staff | right | wrong | wrong | wrong | wrong | wrong | right | n/a | n/a | right | right |
| life_staff | right | wrong | wrong | wrong | wrong | wrong | right | n/a | n/a | right | right |
| ice_gauntlet | right | wrong | wrong | wrong | wrong | wrong | right | n/a | n/a | right | right |
| void_gauntlet | right | wrong | wrong | wrong | wrong | wrong | right | n/a | n/a | right | right |
| bow | right | right | right | right | right | right | right | right | not visible | right | right |
| blunderbuss | right | right | right | right | right | right | right | right | not visible | right | right |
| musket | right | right | right | right | right | right | right | right | not visible | right | right |
| longsword_shield | right | right | right | right | right | right | right | n/a | n/a | right | right |
| rapier | right | right | right | right | right | right | right | n/a | n/a | right | right |
| flail_shield | right | right | right | right | right | right | right | n/a | n/a | right | right |
| hatchet | right | right | right | right | right | right | right | n/a | n/a | right | right |
| greatsword | right | right | right | right | right | right | right | n/a | n/a | right | right |
| great_axe | right | right | right | right | right | right | right | n/a | n/a | right | right |
| war_hammer | right | right | right | right | right | right | right | n/a | n/a | right | right |
| spear | right | right | right | right | right | right | right | n/a | n/a | right | right |

### Defects ranked by player-visible notice

1. **Magic cast animation is cut short on the observer (wrong, all four cast weapons).** A shows the cast swing/arm at ~+281–320 ms and returns to rest by ~+531–650 ms, while B self still holds the cast pose at paired +635–900 ms; e.g. fire A `1798415804635.png` (+281) vs B `1798415804989.png` (+635), A `1798415804885.png` (+531) already rest. This was visible as "A standing while B casts" in the sheet. Affects fire/life/ice/void light1/light2/light3/chain/heavy.
2. **Ranged observer body cell (right, but visually loud):** bow/musket/blunderbuss AttackPressed sends layer0 state9 attack lunge plus layer1 shot. It is coherent with B self (e.g. musket A `1798415413982.png` +323 and B `1798415414085.png` +426 both lunge/crouch while firing), but the lunge is large and persists through the body cell; keep as a picture-check item for ranged light/heavy/shot.
3. **Sheet sampling defect (method):** the original sheets kept only 3 pairs per row; transient casts at +281–320 ms were often omitted and the A/B pair offsets reached 140 ms, producing false "standing" appearances. New strips include all action frames.
4. **reloadR is a no-op after auto-reload:** both A and B stay at rest in reloadR rows (musket `a-.../179841541...` etc.; bow/musket/blunder). `right` in the old table was unproven rather than wrong; it does not show reload animation.

### Proof frames (A max-change frame / B nearest frame used for the call)

- fire_staff draw: right — A A1798415802738(+317ms) / B B1798415802843(+422ms)
- fire_staff light1: wrong — A A1798415804635(+281ms) / B B1798415805238(+884ms)
- fire_staff light2: wrong — A A1798415806636(+299ms) / B B1798415807238(+901ms)
- fire_staff light3: wrong — A A1798415808635(+294ms) / B B1798415809343(+1002ms)
- fire_staff chain: wrong — A A1798415811836(+1713ms) / B B1798415811940(+1817ms)
- fire_staff heavy: wrong — A A1798415814336(+532ms) / B B1798415815189(+1385ms)
- fire_staff block/aim: right — A A1798415818884(+1622ms) / B B1798415818238(+976ms)
- fire_staff dodge: right — A A1798415819635(+302ms) / B B1798415819988(+655ms)
- fire_staff sheathe: right — A A1798415824434(+533ms) / B B1798415824543(+642ms)

- life_staff draw: right — A A1798415826787(+528ms) / B B1798415826641(+382ms)
- life_staff light1: wrong — A A1798415828537(+295ms) / B B1798415828641(+399ms)
- life_staff light2: wrong — A A1798415830537(+301ms) / B B1798415830641(+405ms)
- life_staff light3: wrong — A A1798415832384(+319ms) / B B1798415832488(+423ms)
- life_staff chain: wrong — A A1798415834135(+380ms) / B B1798415834238(+483ms)
- life_staff heavy: wrong — A A1798415837836(+571ms) / B B1798415838189(+924ms)
- life_staff block/aim: right — A A1798415841086(+574ms) / B B1798415842238(+1726ms)
- life_staff dodge: right — A A1798415842885(+292ms) / B B1798415843238(+645ms)
- life_staff sheathe: right — A A1798415847787(+542ms) / B B1798415847391(+146ms)

- ice_gauntlet draw: right — A A1798415982138(+52ms) / B B1798415982513(+427ms)
- ice_gauntlet light1: wrong — A A1798415984583(+278ms) / B B1798415985061(+756ms)
- ice_gauntlet light2: wrong — A A1798415986784(+392ms) / B B1798415986965(+573ms)
- ice_gauntlet light3: wrong — A A1798415988735(+411ms) / B B1798415988909(+585ms)
- ice_gauntlet chain: wrong — A A1798415992138(+1898ms) / B B1798415991763(+1523ms)
- ice_gauntlet heavy: wrong — A A1798415994583(+620ms) / B B1798415994360(+397ms)
- ice_gauntlet block/aim: right — A A1798415998533(+1105ms) / B B1798415998013(+585ms)
- ice_gauntlet dodge: right — A A1798416000187(+450ms) / B B1798416000311(+574ms)
- ice_gauntlet sheathe: right — A A1798416004784(+57ms) / B B1798416005659(+932ms)

- void_gauntlet draw: right — A A1798416007389(+57ms) / B B1798416007513(+181ms)
- void_gauntlet light1: wrong — A A1798416009985(+554ms) / B B1798416010360(+929ms)
- void_gauntlet light2: wrong — A A1798416011839(+536ms) / B B1798416012214(+911ms)
- void_gauntlet light3: wrong — A A1798416013936(+533ms) / B B1798416014062(+659ms)
- void_gauntlet chain: wrong — A A1798416017235(+1815ms) / B B1798416016860(+1440ms)
- void_gauntlet heavy: wrong — A A1798416019784(+539ms) / B B1798416020659(+1414ms)
- void_gauntlet block/aim: right — A A1798416024339(+1564ms) / B B1798416023964(+1189ms)
- void_gauntlet dodge: right — A A1798416025436(+279ms) / B B1798416025562(+405ms)
- void_gauntlet sheathe: right — A A1798416031388(+1535ms) / B B1798416031513(+1660ms)

- bow draw: right — A A1798415701232(+305ms) / B B1798415701101(+174ms)
- bow light1: right — A A1798415703531(+551ms) / B B1798415704149(+1169ms)
- bow light2: right — A A1798415705781(+1036ms) / B B1798415705899(+1154ms)
- bow light3: right — A A1798415707782(+1056ms) / B B1798415707899(+1173ms)
- bow chain: right — A A1798415709685(+1297ms) / B B1798415710045(+1657ms)
- bow heavy: right — A A1798415713886(+1806ms) / B B1798415712747(+667ms)
- bow block/aim: right — A A1798415715782(+288ms) / B B1798415715899(+405ms)
- bow shot: right — A A1798415716637(+1143ms) / B B1798415716746(+1252ms)
- bow reloadR: not visible — A A1798415720136(+850ms) / B B1798415719747(+461ms)
- bow dodge: right — A A1798415721886(+314ms) / B B1798415721997(+425ms)
- bow sheathe: right — A A1798415726386(+279ms) / B B1798415726997(+890ms)

- blunderbuss draw: right — A A1798415728483(+63ms) / B B1798415728899(+479ms)
- blunderbuss light1: right — A A1798415731135(+796ms) / B B1798415730996(+657ms)
- blunderbuss light2: right — A A1798415732886(+531ms) / B B1798415733246(+891ms)
- blunderbuss light3: right — A A1798415734934(+583ms) / B B1798415734545(+194ms)
- blunderbuss chain: right — A A1798415736983(+923ms) / B B1798415736844(+784ms)
- blunderbuss heavy: right — A A1798415741087(+1316ms) / B B1798415740948(+1177ms)
- blunderbuss block/aim: right — A A1798415743281(+303ms) / B B1798415743400(+422ms)
- blunderbuss shot: right — A A1798415743782(+804ms) / B B1798415743899(+921ms)
- blunderbuss reloadR: not visible — A A1798415746887(+71ms) / B B1798415746996(+180ms)
- blunderbuss dodge: right — A A1798415749434(+282ms) / B B1798415749796(+644ms)
- blunderbuss sheathe: right — A A1798415754337(+526ms) / B B1798415754447(+636ms)

- musket draw: right — A A1798415411981(+81ms) / B B1798415412140(+240ms)
- musket light1: right — A A1798415414232(+573ms) / B B1798415414585(+926ms)
- musket light2: right — A A1798415415932(+617ms) / B B1798415415786(+471ms)
- musket light3: right — A A1798415417634(+551ms) / B B1798415417737(+654ms)
- musket chain: right — A A1798415420232(+1336ms) / B B1798415421085(+2189ms)
- musket heavy: right — A A1798415424334(+1796ms) / B B1798415422688(+150ms)
- musket block/aim: right — A A1798415425981(+272ms) / B B1798415426085(+376ms)
- musket shot: right — A A1798415426780(+1071ms) / B B1798415426889(+1180ms)
- musket reloadR: not visible — A A1798415429634(+52ms) / B B1798415429737(+155ms)
- musket dodge: right — A A1798415431883(+308ms) / B B1798415432236(+661ms)
- musket sheathe: right — A A1798415436584(+807ms) / B B1798415436438(+661ms)

- longsword_shield draw: right — A A1798415438085(+57ms) / B B1798415438188(+160ms)
- longsword_shield light1: right — A A1798415440383(+534ms) / B B1798415440987(+1138ms)
- longsword_shield light2: right — A A1798415444682(+280ms) / B B1798415445535(+1133ms)
- longsword_shield light3: right — A A1798415449383(+353ms) / B B1798415450236(+1206ms)
- longsword_shield chain: right — A A1798415452982(+149ms) / B B1798415455090(+2257ms)
- longsword_shield heavy: right — A A1798415460383(+1337ms) / B B1798415462035(+2989ms)
- longsword_shield block/aim: right — A A1798415466584(+1566ms) / B B1798415465438(+420ms)
- longsword_shield dodge: right — A A1798415469834(+294ms) / B B1798415470188(+648ms)
- longsword_shield sheathe: right — A A1798415474285(+536ms) / B B1798415474140(+391ms)

- rapier draw: right — A A1798416078387(+60ms) / B B1798416078755(+428ms)
- rapier light1: right — A A1798416081039(+575ms) / B B1798416081407(+943ms)
- rapier light2: right — A A1798416084290(+569ms) / B B1798416084658(+937ms)
- rapier light3: right — A A1798416087839(+535ms) / B B1798416088206(+902ms)
- rapier chain: right — A A1798416092388(+127ms) / B B1798416094706(+2445ms)
- rapier heavy: right — A A1798416101935(+2522ms) / B B1798416101060(+1647ms)
- rapier block/aim: right — A A1798416106838(+546ms) / B B1798416107206(+914ms)
- rapier dodge: right — A A1798416109089(+30ms) / B B1798416109706(+647ms)
- rapier sheathe: right — A A1798416114484(+533ms) / B B1798416114859(+908ms)

- flail_shield draw: right — A A1798416116436(+48ms) / B B1798416116810(+422ms)
- flail_shield light1: right — A A1798416119042(+559ms) / B B1798416119407(+924ms)
- flail_shield light2: right — A A1798416121290(+549ms) / B B1798416121658(+917ms)
- flail_shield light3: right — A A1798416124935(+557ms) / B B1798416125310(+932ms)
- flail_shield chain: right — A A1798416127936(+1325ms) / B B1798416128310(+1699ms)
- flail_shield heavy: right — A A1798416132838(+1068ms) / B B1798416132713(+943ms)
- flail_shield block/aim: right — A A1798416136040(+64ms) / B B1798416136658(+682ms)
- flail_shield dodge: right — A A1798416138685(+295ms) / B B1798416139060(+670ms)
- flail_shield sheathe: right — A A1798416143935(+536ms) / B B1798416143810(+411ms)

- hatchet draw: right — A A1798416227539(+62ms) / B B1798416227643(+166ms)
- hatchet light1: right — A A1798416230288(+568ms) / B B1798416230892(+1172ms)
- hatchet light2: right — A A1798416234990(+29ms) / B B1798416236142(+1181ms)
- hatchet light3: right — A A1798416240240(+38ms) / B B1798416241343(+1141ms)
- hatchet chain: right — A A1798416245839(+141ms) / B B1798416247295(+1597ms)
- hatchet heavy: right — A A1798416253740(+529ms) / B B1798416255344(+2133ms)
- hatchet block/aim: right — A A1798416261839(+1319ms) / B B1798416262191(+1671ms)
- hatchet dodge: right — A A1798416264340(+54ms) / B B1798416264941(+655ms)
- hatchet sheathe: right — A A1798416270039(+545ms) / B B1798416269893(+399ms)

- greatsword draw: right — A A1798416271692(+72ms) / B B1798416272046(+426ms)
- greatsword light1: right — A A1798416274393(+825ms) / B B1798416274997(+1429ms)
- greatsword light2: right — A A1798416278644(+60ms) / B B1798416279996(+1412ms)
- greatsword light3: right — A A1798416285088(+816ms) / B B1798416285692(+1420ms)
- greatsword chain: right — A A1798416289692(+121ms) / B B1798416292143(+2572ms)
- greatsword heavy: right — A A1798416298240(+1307ms) / B B1798416298094(+1161ms)
- greatsword block/aim: right — A A1798416304191(+285ms) / B B1798416305796(+1890ms)
- greatsword dodge: right — A A1798416309857(+42ms) / B B1798416310497(+682ms)
- greatsword sheathe: right — A A1798416316344(+1305ms) / B B1798416315691(+652ms)

- great_axe draw: right — A A1798416710102(+86ms) / B B1798416710463(+447ms)
- great_axe light1: right — A A1798416712949(+552ms) / B B1798416713567(+1170ms)
- great_axe light2: right — A A1798416715901(+33ms) / B B1798416717011(+1143ms)
- great_axe light3: right — A A1798416720901(+63ms) / B B1798416722011(+1173ms)
- great_axe chain: right — A A1798416725304(+153ms) / B B1798416728261(+3110ms)
- great_axe heavy: right — A A1798416733151(+58ms) / B B1798416734268(+1175ms)
- great_axe block/aim: right — A A1798416740948(+294ms) / B B1798416741818(+1164ms)
- great_axe dodge: right — A A1798416743756(+35ms) / B B1798416744366(+645ms)
- great_axe sheathe: right — A A1798416750603(+1074ms) / B B1798416750213(+684ms)

- war_hammer draw: right — A A1798416752353(+38ms) / B B1798416752964(+649ms)
- war_hammer light1: right — A A1798416755102(+535ms) / B B1798416755713(+1146ms)
- war_hammer light2: right — A A1798416758852(+535ms) / B B1798416759463(+1146ms)
- war_hammer light3: right — A A1798416763699(+288ms) / B B1798416764567(+1156ms)
- war_hammer chain: right — A A1798416768103(+123ms) / B B1798416769616(+1636ms)
- war_hammer heavy: right — A A1798416776303(+531ms) / B B1798416777414(+1642ms)
- war_hammer block/aim: right — A A1798416783504(+1563ms) / B B1798416782616(+675ms)
- war_hammer dodge: right — A A1798416784755(+322ms) / B B1798416785115(+682ms)
- war_hammer sheathe: right — A A1798416791602(+1550ms) / B B1798416790464(+412ms)

- spear draw: right — A A1798416839852(+38ms) / B B1798416840401(+587ms)
- spear light1: right — A A1798416842401(+489ms) / B B1798416843004(+1092ms)
- spear light2: right — A A1798416846206(+38ms) / B B1798416847053(+885ms)
- spear light3: right — A A1798416852151(+34ms) / B B1798416853004(+887ms)
- spear chain: right — A A1798416856401(+114ms) / B B1798416858602(+2315ms)
- spear heavy: right — A A1798416864054(+27ms) / B B1798416865852(+1825ms)
- spear block/aim: right — A A1798416871506(+56ms) / B B1798416872553(+1103ms)
- spear dodge: right — A A1798416875255(+297ms) / B B1798416875554(+596ms)
- spear sheathe: right — A A1798416881804(+919ms) / B B1798416881651(+766ms)

### Sent / seen / not seen (from action data; no session world log retained)

- Magic light1/2/3: server sends light cast state32 phases 131→3949 (fire), 933→139 (life), 3623→103 (ice), 115→118→119 (void), 100 ms each; light2/light3 are not distinct server rows. A sees the cast; B self fires the same kind of cast gesture. Fire light3 client own id 131→3575 differs from server 3949 but looks the same kind in these frames.
- Musket/blunderbuss light3: server sends body light1 cell (9:468 musket, 9:3166 blunderbuss) and shot upper; contract light3 9:488 is omitted. A body still moves; B self shows the shot lunge; visually right, exact omitted clip unproven.
- Melee and draw/dodge/sheathe: server sequence table loaded 1345 rows on the live worldd; A sees the corresponding motion and weapon hand state; no frozen cell found.
- R reload: server automatic reload happens during aim; R after loaded is no-op; both views rest in reloadR.

### Cells needing new pictures

- After/or at higher capture rate: all magic light1/light2/light3/chain/heavy (need simultaneous frames to measure observer duration; fire light3 and void light3 also to check omitted clip ids).
- Bow/musket/blunderbuss light1/light2/light3/chain/heavy/shot: confirm whether the full-body lunge cell is accepted as the intended ranged body clip.
- reloadR rows with a true reload (press R while empty, or capture auto-reload during shot row) if reloadR is meant to show reload rather than no-op.
- Draw/sheathe/block return frames after the 1800 ms window where the last captured frame is still lowering.

## Not tested

- No new live capture or simultaneous A/B frames; exact A/B timing was only estimated from the alternating captures.
- No retained session world.log; sent-state comparison uses worktree action data, not a session log.

## Correction 2026-12-28 (raw probes read again)

- "Fire light3 client own id 131 -> 3575" is wrong: that was the heavy cast. The owner's third light cast is 3949.
- 9:488 for musket and blunderbuss light3 is not an omission. It is the bare-handed punch, and the owner's body keeps
  its idle in every shot probed. The lunge in the pictures is not in the owner's layer 0.
- Cause and measured durations of the `wrong` cells: [finding](../findings/2026-12-28-observer-cast-clock-restarted.md).
