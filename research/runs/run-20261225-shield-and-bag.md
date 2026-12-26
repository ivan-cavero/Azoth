---
id: run-20261225-shield-and-bag
date: 2026-12-25
title: The shield in the hand, items dragged, a full bag, the armour panel and shooting without ammunition
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: fc07dae9a0a64e8a35d4f8fd408da6e1a393ea74c664613f1b130d5915bec0df
folder: .azoth/logs/runs/run-20261225-shield-and-bag
findings: [finding-2026-12-25-live-gear-change]
---

## Question

Does the other player see the shield where it is? What happens with a dragged item, a full bag, a weapon changed
while one is drawn, and a bow or a musket without ammunition? Why does the panel of B show 0 armour?

## Setup

- Two private clients on one PC, 1280x720, all Low. Easy Anti-Cheat not running.
- The menu, drag and armour tests ran on server `c36ed5f0`; the shield and full bag tests on `fc07dae9`.

## Result

- **Shield**: with sword and shield drawn, the other player sees the shield in the hand; with the musket drawn, on
  the back (`sh3.png`, `sh4.png`). Bit 27 goes with the bit of the weapon in the attachment and active maps, and is
  cleared in the sheathe map. The item table says which weapons take it: of the player's, sword and flail.
- **Drag**: a ring dragged to its slot sends the same 0xf37 (slot 7) as the menu. A piece dragged to a slot of
  another kind sends nothing: the client says it does not go there.
- **Weapon changed with the bow drawn**: sword into slot 25, accepted, the bow stays in the hand.
- **Full bag**: with 502 stacks the client never enters. With 500 it does, `Desequipar` is off and says
  `Inventario lleno`, and nothing is sent.
- **Armour of B** (five plate pieces): 396.3 / 377.4 at the start, 0 / 0 with the helmet or the boots off,
  297.3 / 283.1 with the helmet back: one piece and not the sum. Different gear scores and perks did not help (347.4,
  the legs alone). With ids that differ in every part, server `4fbb1ce1`: 1981.6 / 1887.2, the sum of the five, and
  1684.3 / 1604.1 without the helmet, 283.1 less.
- **Bow**: aims and shoots with no arrows worn or carried, and the screen has no ammunition counter or slot.
- **Musket**: smoke, recoil and reload with no cartridges worn or carried (`a-musket-no-ammo-*.png`).
  loading for both until they were restarted.

## Not tested

- The blunderbuss, moving a stack inside the bag, dropping an item.
- 501 stacks. The shield with the flail. The other direction, B with a shield seen by A.
- The sword attack is still drawn with the pose of the greatsword (`sh5.png`).
