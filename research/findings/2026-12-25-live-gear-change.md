---
id: finding-2026-12-25-live-gear-change
date: 2026-12-25
title: A client takes new gear when the lists have a new change number, and empties a slot only for an empty item
status: current
replaced_by:
evidence: [live, inference]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x8, 0xf37, 0xf38]
functions: []
cards: [codec.paperdoll-owner-state, codec.remote-player-paperdoll, codec.container-component-replicated-state, msg.server-equip-item, msg.server-unequip-item]
runs: [run-20261225-change-gear]
source: run-20261225-change-gear
---

## Measured

- **The owner** takes a record 1 with only two fragments, paperdoll (62) and backpack (61), whole, while it plays.
  Weight, load class, gear score and the model follow. No other message is needed.
- **Change number.** The number at the head of each list (`delta`, 6 in the capture) must be a new one. With 6 again
  another player's client kept the old clothes; with 7 it changed them at once.
- **A slot that is not in the list keeps its item.** To empty it the slot must stay in the list with item number 0,
  quantity 0, place -1 and all else zero. This works for the owner and for others.
- 0xf37 comes from the action `Equipar` and 0xf38 from `Desequipar` (slot 0, place -1, quantity 1). This is
  the first live 0xf38. The double click is offered by the menu for both; not tested.

## Inferred

- A change number lower than the last one is ignored like an equal one; not tested.

## For the server

- One change number per inventory, one higher for each accepted change, in all lists of the owner and of others.
- Emptied slots stay in the lists for the rest of the session.
- The owner's lists go out with three state bursts, since they are unreliable.
