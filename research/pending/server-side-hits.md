---
id: pending-server-side-hits
title: The server decides hits, damage, stagger and abilities that move the attacker
area: combat
priority: normal
state: blocked
blocked_by: pending-zone-test-mob
system: combat
sources: [user request 2026-12-25]
---

The server must work out who is hit and tell everybody, for all of these:

1. **Melee**: the path of the weapon during the active moments of the swing against the bodies near it.
2. **Shots**: the flight of the bullet or arrow and where it lands ([server-side-shots](server-side-shots.md)).
3. **Attacks that move the attacker**, also those that go on only when they hit: the server moves the player, and its
   speed check must allow just that move.
4. **What the other receives**: damage, block, stagger, stun, knock back, and its effects over time.
5. **All see the same**: attacker, target and the others get the hit at the same server time.

Open: others are drawn 90 to 180 ms late, so a player aims at where the target was. Decide how far back the server looks
for a hit, with a limit, and measure it with two clients.

Needs first: health of players in the server, bodies (size and posture), and the moments of each attack from the game's
files. Start with one enemy that stands still and one sword, then player against player.

Automatic aim is another cheat that this does not stop. It needs its own check of how a player aims.
