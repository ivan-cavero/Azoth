---
id: pending-server-side-abilities
title: The server decides every ability, its cooldown and its cost
area: combat
priority: normal
state: open
blocked_by:
system: abilities-attributes
sources: [user request 2026-12-25]
---

The owner wants cooldowns, loaded shots, reloads and abilities all kept by the server. They are one problem: an action
that may start only if its conditions hold, and that then uses something up. Study it once and use it for all.

First study, before any code (the original, then ours):

1. How the client learns of a cooldown: which fragment or message carries it, in which clock, and what the client does
   when the server says no. The loaded shots already have such a way back (`LoadedAmmoData rolledback`).
2. Where the rules are in the game's files: cooldown, mana, stamina, conditions, and the moments of an action (when it
   hits, moves, can be left).
3. What the keys (0x635) tell of an ability, and whether `QueueAction` (0xafe) goes out for one.

Then one piece in the server for all timed actions: start, moments, end, cooldown and cost, by the server's tick. The
first users are the dodge with its stamina, which exists, and the reload ([server-side-shots](server-side-shots.md)).

Done when an ability asked for too early, without mana or with another weapon does nothing for anybody, with a test
for each, and the owner's screen shows the right cooldown.
