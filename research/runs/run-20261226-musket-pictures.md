---
id: run-20261226-musket-pictures
date: 2026-12-26
title: Musket idle, aim, shot and reload compared in simultaneous pictures of both clients
result: inconclusive
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 9c0699b19858df50c6d2bef0136e6e923eec7fe675a15b1d33095ce1c466f4a8
folder: .azoth/logs/runs/run-20261226-musket-pictures
findings: []
---

## Question

Do two players in the world show the same musket idle, aim held, shot and reload in
simultaneous pictures (both directions), not just the same sequence ids?

## Setup

- Same worldd (SHA-256 9c0699..., a local build with uncommitted changes not in
  origin/main), private-patched client 97f17df3..., EAC absent,
  EFM_AGENT=live-tarka. All times UTC. Pictures in .azoth/logs/runs/run-20261226-musket-pictures.

## Result

Both fresh clients stayed in the world and alive through the whole picture session (21:28:52Z to
21:44:39Z and after), no crash and no probe. A PID 17620 (Azoth_Dev, light, actor 0a1b...),
B PID 4060 (Azoth_Dev_2, heavy, actor 0011...). They faced each other about 4 m apart in the
open near spawn: A moved forward 6.6 m with key W 1200 and turned back with look 1050 + 2550
(yaw 0.4544), then walked 500 ms closer; B stayed at spawn facing A (yaw -2.6885). Position
sheet `pos-sheet3.png`. Musket was equipped with key 2 (80 ms) on both; key 2 changed the HUD
from sword to musket; positions and names stayed right. Every compare-now sheet in both
directions had capture skew 12-47 ms (no warning colour). Sheets and individual captures are
in `.azoth/logs/runs/run-20261226-musket-pictures/`.

### A acting, B watching (left = A owner, right = B view)

- **Idle with musket** (`musket-1-idle-A.png`, individual `musket-1-idle-A-own.png`,
  `musket-1-idle-B-view.png`, zoom `zoom-idle.png`, `zoom-idle-aim.png`): A's own screen
  shows the back of the light character, green round shield on the back, antler head, and
  only a thin musket barrel over the shoulder; the musket in the hands is mostly behind the
  shield. B sees the remote A from the front, standing at rest with the long musket across
  the body; B's own sun-hilt greatsword overlaps A's left edge slightly. Idle is visible, but
  A's own musket is mostly hidden from its own back view.
- **Aim held** (`musket-2-aim-A.png`, `musket-2-aim-A-own.png`,
  `musket-2-aim-B-view.png`, `zoom-aim.png`; right mouse held 2600 ms, captured at +0.9 s):
  A's own camera jumps to the close over-the-shoulder aim view, own head/shoulder fill the
  lower left and are soft; B sees remote A shift from rest to the raised aim stance, musket
  levelled forward. The pose change is visible in B's picture; A's own musket is still hard
  to see separately from the close own body.
- **The shot** (`shot-burst-00.png` to `shot-burst-11.png`, right held 5000 ms, left
  clicked at +0.80 s): burst 00 (+0.2 s) still shows the aim stance; burst 01 (+0.7 s) shows a
  large white smoke cloud on B's screen that hides most of remote A, and a smaller puff on
  A's own screen; the cloud stays over remote A in bursts 02-04 and thins by burst 08. The
  shot is visible as the smoke cloud; A's own body pose during the flash cannot be compared
  because B's remote A is inside the smoke.
- **Reload**: reload follows the shot while the smoke still covers remote A (bursts 01-04)
  and by the time the smoke clears (burst 08) A is back in the held aim stance. A's own
  screen remains the close blurred over-shoulder view throughout. No clean reload pose of A
  is visible in either screen; **reload row cannot be judged** from these pictures.

### B acting, A watching (swap; B has a musket)

- **Idle with musket** (`musket-1-idle-B.png`, `musket-1-idle-B-A-view.png`,
  `musket-1-idle-B-own.png`, zoom `zoom-B-idle-Aview.png`, `zoom-B-idle-own.png`): A sees
  remote B standing facing A with arms down; B's own back view shows the heavy armour, the
  greatsword still on the back and the musket in the hands (its stock/butt visible by the
  right hand). Idle visible.
- **Aim held** (`musket-2-aim-B.png`, `musket-2-aim-B-A-view.png`,
  `musket-2-aim-B-own.png`, zoom `zoom-B-aim-Aview.png`, `zoom-B-aim-own.png`): A sees B
  raise both arms and shoulder the musket toward A; B's own view changes from upright to a
  leaning stance with right arm up on the musket. Aim change is visible in both views.
- **The shot / reload** (`B-shot-burst-00.png` to `B-shot-burst-11.png`, right held
  5000 ms, left clicked at +0.80 s): burst 00 (+0.2 s) still aim; burst 01 (+0.7 s) A sees
  remote B bend sharply forward at the waist and B's own view shows the same bend; burst 02
  starts to straighten and burst 03 is upright. **No white smoke cloud is visible** in A's
  view or B's own view (unlike A's shot), so from stills alone it is not certain B fired
  rather than played recoil; no separate reload moment is distinguishable. B's bend agrees
  in both screens, but the shot/reload rows for B are partially judged only.

### Summary

Idle and aim are visible in both directions and look like the same action in the other
client's view. A's shot is visible as smoke, not as a comparable body pose; A's reload is
covered by the smoke and is not judged. B's shot/reload shows a matching bend without visible
smoke and reload is not separated. Therefore the pictures do not yet confirm all four rows;
result inconclusive, not a match.

## Not tested

- Bow, blunderbuss, fire staff, moving while aiming, hipfire, manual R reload.
- Exact frame ids or probe timelines; no probe was used in this run (the rebuilt probe failed
  to build on frida-sys/llvm-mingw and the old binary lacked actor-slots; input-timeline was
  not started).
- Stock client.
