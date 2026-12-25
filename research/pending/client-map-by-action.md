---
id: pending-client-map-by-action
title: Find what functions are for by seeing which ones run during one action
area: client-map
priority: normal
state: open
blocked_by:
system: admin
sources: [user request 2026-12-25]
---

367,208 confirmed functions have no clue of what they are for, and 284,605 confirmed functions have no direct caller
(`functions.jsonl`, 2026-12-25). Reading them one by one is a waste. The owner agreed to look at what runs instead; the
number of map agents stays as it is until this is tried.

1. A probe in `everfall-probe` that marks each function of one area, notes the first time it runs and removes the mark.
   Private client only, with Easy Anti-Cheat confirmed off.
2. First try one small area, and measure the frame rate and whether the client stays up. Not tested yet.
3. Record what runs with the player standing still, and take it away from every later list.
4. One list per action: open the bag, change weapon, shoot, dodge, quest panel, login, create and delete a character,
   prologue, starting zone.
5. Put the action in the map as the reason of the area, and let the map agents read those lists first.

Done when one action gives a short list, a second recording gives nearly the same one, and the map shows it.
Order between lists: see [client-map](client-map.md).
