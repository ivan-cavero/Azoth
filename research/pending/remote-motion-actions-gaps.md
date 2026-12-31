---
id: pending-remote-motion-actions-gaps
title: Show another player's jumps, dodges and the attacks of every weapon
area: replication
priority: next
state: open
blocked_by:
system:
sources: [finding-2026-12-24-slayer-state-chooses-the-motion, finding-2026-12-25-slayer-sequence-id-is-a-table-index, pending-camera-distance, pending-players-see-each-other]
---

Finished when, with two clients side by side and the camera normal, every player's body matches its
local animation and stays on the ground for standing, slow walk, run, strafe, stop, jump, dodge and
attack, with no visible flicker or vertical drift, measured by a recorded run and pictures.

## Reported by the user, 2026-12-24 (live two clients)

- Attacks are not synchronised. The other client keeps the old pose; the server sees an attack as
  movement and emits steps/run.
- Moving slowly: the remote body runs instead of walking.
- Small steps: the remote body plays a run start/stop or hops without the local player really
  moving that way.
- Fast movement around: the remote body is not glued to the ground; it goes up and down, and with
  continued movement can climb upwards.
- Position flickers: the remote body sometimes recalculates/jumps position.
- Dodge/rolls are not reproduced.

## Done, 2026-12-24 (`run-20261224-input-timeline`)

- Attacks, heavy attacks, block, crouch, drawing, inventory, small steps, runs and backing away come
  from the player's own actions. 93 to 99 % of the time others see the owner's sequence.
- The body stays on the ground: height error 0.09 units in 95 % of the steps, was 0.93.
- No more jumps back and forth: place error 0.09 units in 95 % of the steps, was 0.99, at a steady
  delay of about 0.2 s.

## Done, 2026-12-24 (`run-20261224-jump-dodge`)

- Jump and dodge: the backpack was too heavy. Both work now, and the other client shows them.
- The inventory turns the player for others as it does on their own screen.
- A client that draws 5 times per second no longer looks left behind, and a player who falls off
  something comes down.

## Done, 2026-12-25 (`run-20261225-weapon-animations`)

- Every weapon has its own sequences, also a sword or a flail with a shield. `everfall-pak weapon-anims` writes them
  from the game's files and a dump of the live table (`reverse\client-map\read-sequences.ps1`).
- A shot no longer disconnects the player, and a crouch on a slope is no longer taken for lying down.

## Left

- Falls and climbing over things. Both were seen (states 12 and 10), and others see the player stand.
  A jump that lands on something ends too late for others.
- The first weapon's dodge to the right, most of its landings, diagonal dodges, and how fast stamina
  comes back.
- Ranged and magic weapons: others see no aim, shot or reload, and the right button of bow, musket and blunderbuss
  shows a block. Their numbers were measured
  ([run](../runs/run-20261225-weapon-animations.md)); the server needs the loaded shots first
  ([server-side-shots](server-side-shots.md)).
- 2026-12-25 static: the reload and aim actionlists are mapped (reload 1.0 s default, 0.66 s 1H_Ranged;
  aim uses the aim tag), and the shot body is the 192-byte list 2 of 0x635
  ([shot record](../findings/2026-12-25-shot-record-and-ammo.md)). The shot fields are partly named
  ([field meanings](../findings/2026-12-25-shot-field-meanings.md)). Which input bit is reload and whether aim is bit 126 remain unverified.
- **Next**: magic attacks (fire staff, life staff, ice and void gauntlet) end too early for others. The observer is
  back at rest about 0.5 to 0.65 s after the attack starts while the owner still holds the cast (pictures of the
  2026-12-27 weapon parade, seen with a local server build whose weapon code is not in main).
- When the attacks of a flail and a spear start their chain again.
- Slow walk: no key for it was found.
- A run up a high step shows up to 0.45 units too low for under half a second.

## Progress (2026-12-26, static)

- Done (static, [finding](../findings/2026-12-26-ranged-aim-shoot-reload-static.md)): the client
  animates ranged aim/shoot/reload on three layers: layer 0 full body (bow idle_bow 4008 ->
  idle_bow_aim 4007; musket idle 604 -> 4028; blunderbuss 2349 -> 4026), layer 1 weapon action
  (state 32 shoot: bow 4719, musket 73, blunderbuss 96, fire staff 131/3949/3575; state 35 aim
  ready/aim/lower: bow 2224/3301/2957, musket 3543/4248/3526, blunderbuss 4224/4247/4240; state 38
  firearm reload: musket 887/1715, blunderbuss 95) and layer 2 AimPose state 45 (bow 421 idle /
  4169 hipaim, musket 405/415, blunderbuss 407/415). The server replicates only two layers
  (`full_body`, `upper_body`) and sets only ALC layers 0/1. Named aim/shoot/reload fragment ids for
  bow, musket, blunderbuss and fire staff are in the finding. Right mouse is both block and aim:
  measured bit 126 is shared and the server currently sends Guard for it; mouse1 gives attack bits
  168/191; the R reload bit is unmeasured and not in `InputAction`. The fire staff right button
  logged state 36 block, not aim; aim applies to bow/musket/blunderbuss.
- Next live measurement list (same round as server-side-shots Round 5):
  1. One input-timeline capture per weapon of hold RMB, one shot, empty/second shot, R reload and
     auto reload; record raw action bits + owner layers 0..3 (state, sequence, start time) and the
     unnamed sequence ids 4719/73/887/1715/96/95/131/3949/3575; then a two-client picture in both
     directions after the server starts sending layer 2 and the ranged states.
  2. Measure the R bit and confirm the aim bit on bow/musket/blunderbuss (candidate 126 only).
- Concrete next step after that live round: server side, add ranged states/cells for the three
  layers (aim hold on bit 126 only for bow/musket/blunderbuss, shoot state 32, aim substate 35,
  reload substate 38, AimPose layer 2 state 45) and stop treating bit 126 as Guard for ranged
  weapons; then compare two live clients at full-size pictures.

- 2026-12-26 pictures ([run](../runs/run-20261226-musket-pictures.md)): both clients facing each other ~4 m with musket equipped.
  Idle and aim visible both ways; A's shot shows as a white smoke cloud that hides remote A and covers reload;
  B's shot/reload shows a matching bend in both views without visible smoke; reload rows not judged. Inconclusive,
  not called a match from the ids; still open.
- 2026-12-26 live ([run](../runs/run-20261226-ranged-live.md)): musket aim, aimed shot and reload are now
  sent on three layers and the other client plays the owner's sequences (30:4028, 35:4248, 45:405,
  35:1534, 38:887/1715). The server animates from keys only; shot claim list 2, ammo/ray and the R
  reload bit are still pending, and bow/blunderbuss are not measured live.
- 2026-12-27 (action path + musket brought from e0d8c631; no live run): `animation/action.rs` is
  one input-bit path with per-weapon `ActionData` rows. Only proven rows are filled: sword+shield
  (Block/Light/Heavy via existing motion/arms) and musket (aim 35:4248 / 30:4028 / 45:405, aimed shot
  35:1534 300 ms, hip 32:73 1100 ms, auto reload 38:887/1715 600+900 ms). Bow/blunderbuss/fire staff wait for
  measured rows; no guessed ids. R reload bit,
  list 2 shot/ammo and relay decision still open. Guard: invalid action falls back neutral and counts
  (`Actions::invalid_count`, `RepSession::invalid_action_poses`, worldd invalid-action line). Simulator
  `--actions` performs light/heavy/block/aim/shoot/reload with measured bits (reload waits auto). See
  `finding-2026-12-27-weapon-action-path`.
- 2026-12-28 (code and tests, **not seen live**): the observer's clip never got past 0.14 s because the server began it
  again each step, and the recovered source had no magic rows. Fixed, with the owner's durations for the four magic
  weapons, musket, blunderbuss and bow ([finding](../findings/2026-12-28-observer-cast-clock-restarted.md)). The code comes from a
  git index of 2026-12-27 15:01; the source of the parade's build (`6e1b8143`) is lost.
  Next, live with two real clients: probe **both** at once while B casts light, three in a chain, and heavy with each magic
  weapon, then shoots and reloads. In between, a click just after the draw in both slots. Done when A's layer 1 has B's sequences, its clock runs to the end within one
  sample, and pictures of both at the same moment agree. In the same run measure what the finding lists as not measured.
- Melee: the owner begins state 9 again for the swing after a windup, the server does not. No visible effect is known.
- 2026-12-28 (code and tests, **not seen live**): draws and sheathes take the owner's time for each weapon
  ([finding](../findings/2026-12-28-draw-and-sheathe-times.md)); a click after a short draw was lost before. Left: fire staff standing,
  a click during the draw, when the weapon reaches the hands, and the draws with a shield (3081 and 3098, the table has 3217 and 2084).
- 2026-12-28 (code and tests, **not seen live**): the faults of [the live run](../runs/run-20261228-weapon-observer-live.md) are fixed
  ([rules](../findings/2026-12-28-owner-action-rules.md)): put-aways, aimed shots and nocking, presses in a reload, clicks in a draw, dodge or
  change of weapon in a cast or shot, magazine, void chain, and the place after a dodge back. Replayed recordings differ in 140 of 6,615 sequences,
  were 4,625. **Next, live, 12 minutes of scenes:** the kit in `.azoth/logs/runs/run-20261228-weapon-observer-live2/` (README there).
  It also measures what nobody has: a dodge in an aimed shot, reload, nocking, raising and lowering, and how far melee attacks go forward.
- Left for the magic weapons: a cast with the right button already down, and a tap of it. The owner keeps the guard or the channel for a minimum
  time and the server does not.
- 2026-12-28 (code and tests, **not seen live**): the faults of [the second live run](../runs/run-20261228-weapon-observer-live2.md) are fixed in replay:
  place and height ([path](../findings/2026-12-28-owner-path-in-moves.md)), dodges during a swing, an aimed shot or a reload, and put-away and weapon keys in
  a swing. **Next, live:** the same kit and scenes, then `replay2` for the numbers. Look first at the blunderbuss dodge, the great axe
  after its last swing and the spear dodge to the left.
- Left in replay: musket dodges 23 of 144 sequences, fire casts 9 of 44, bow play 7 of 47, void casts 4 of 44, great axe 3 of 30.
- 2026-12-28 (code and tests, **not seen live**): moves are timed by the client's own steps, so jitter no longer changes where they end
  ([finding](../findings/2026-12-28-moves-last-client-steps.md)). **Next, live, 8.8 minutes of scenes:** the kit in
  `.azoth/logs/runs/run-20261228-movement-live/` (README there). It replaces the repeat of the older kit.
- 2026-12-31 live ([movement-live](../runs/run-20261231-movement-live.md)): the owner-path fixes of 2026-12-28 seen with the
  movement kit. Runs, aims and great axe/greatsword lunges follow within 0.5 m at rest (great axe
  was 3.70 m, now 0.21 m worst 0.34; bow aim 0.69 m to 0.02 m; greatsword 0.38 m to 0.01 m),
  all scenes pass the animation sequence check except bow-rolls/bow-armed (one phantom/nevershown
  pair, no arm action). Left live: \`spear-lunge\` still ends 1.07 m apart (worst 1.08, put-away
  drifts 0.61 m; old 2.79 m roll-in-swing jump gone), one NEVERSHOWN 26:3246; one layer sequence
  nevershown in blunderbuss 45:406 and greataxe swing 9:2991; fire-wall still met no wall.
  Pictures not judged full size.
- 2026-12-31 fixes live ([fix](../runs/run-20261231-movement-fix.md), [fix2](../runs/run-20261231-movement-fix2.md),
  [fix3](../runs/run-20261231-movement-fix3.md), [rules](../findings/2026-12-31-movement-kit-live-rules.md)):
  walking leaves a spear swing before the chain (spear-lunge 1.07 -> 0.01 final, 0.40 worst, no
  NEVERSHOWN); heavy_1 is the C2 clip (great axe 2991, greataxe-lunge clean 0.18/0.25); 300 ms
  dodge recovery skips run_start (bow-armed 0.45 clean, bow-rolls animations clean, place worst
  0.77 from a test-spot obstacle); blunderbuss aim walk pose 406 on RunStart (aim clean, place
  0.60/0.70 known dodge-out-of-aim edge).
