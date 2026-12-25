---
id: pending-client-map
title: Map every entry of the client and keep an agent explaining them
area: tooling
priority: next
state: open
blocked_by:
system:
sources: [research/pending/client-map.md]
---

Finished when the intranet has a map with every entry of the client, each entry says what we know and do
not know, and an agent keeps filling it in without being asked.

## What the owner asked for (2026-12-24)

- An agent on `opendesign/deepseek-v4.1-flash-eco-1214`, always in the background, decompiling,
  understanding, checking and giving shape to the client.
- In the intranet, everything the client has, shown as a map of panels like a comic. Each point is an entry.
- For each entry: what we know, what we do not know, whether we know exactly what it is, and whether its
  whole branch is understood.

## Rules

- A tool writes the files, never the agent. It rejects a quote that is not in the decompiled text.
- One pass gives `read`. A second pass that does not see the first gives `checked`. Only a finding, a card
  or a run gives `proven`: the background agent cannot.
- A branch is complete when the entry and everything it depends on is understood. This is computed.

## Notes

- 2026-12-24: the eco model read six wire entries. Every quote was in the decompiled text, and the three notes read
  in full kept known and unknown apart and gave no field a meaning by its name. Two agents took 16 minutes for three
  entries each. It reads pictures too, once the provider
  settings allow it: on one comparison sheet all 8 postures were right, but in 2 of 8 cells it took the weapon on the
  back for the one in the hand. So it may sort pictures, not judge them alone.

- 2026-12-24: every function of the installed client (`30fe6461`) is being decompiled with Zword into
  `.azoth/zword-store`. It found 612,083 candidates. A candidate is a possible function start, not a
  confirmed function. To continue it: `pwsh -File .azoth/logs/client-map/sweep.ps1`.

- 2026-12-24: `map functions build` indexed all 612,083 sweep candidates of build
  `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033` (sweep
  `c6ceda9730e36df858e0731ec29e7e0a443220d950b6ff8b63e2f9f1cb925b47`) into
  `.azoth/client-map/functions.jsonl` (local, git-ignored). 423,609 are `.pdata`-confirmed
  function starts (1 `.pdata` start had no matching sweep candidate and was skipped); the
  rest are mid-function candidates, thunks or duplicates and always rank priority 5. Fetch via
  6 parallel `zword sweep-page` workers took ~32 minutes end to end (including a transient
  store-contention spike). `map functions stats` wrote `research/atlas/map/functions.json`:
  by priority, candidates = {1: 10507, 2: 1850, 3: 3847, 4: 367208, 5: 228671}; of 612,083 total,
  34,468 fall in a named system area (the rest are `engine` (38,652), `library`, `shared-helper`
  or `unsorted`). Classification is structural (BFS over direct calls from the 4,392 entity-map
  anchors, plus string/path rules for `library`), not semantic — treat an area as `candidate`
  confidence, not `verified`. Manual check of 20 random P1-area functions plus 10 `library` and
  10 `unsorted` functions (decompiled with `zword decompile`) agreed with the assigned area in
  39/40 cases; the one miss was a generic container-deallocation routine pulled into
  `inventory-equipment` by one BFS hop from an anchor despite being generic enough to be reused
  elsewhere. `map functions next`/`show` reuse the existing claims mechanism with ids
  `function:0x<va>`; `map put` accepts that id shape once the va is in the local index.
- 2026-12-24: OpenCode's automations stop with "different parent, agent, model or project", as a prompt and as
  code. A background script now runs `map-reader` and `map-checker` in turn every 20 minutes; its log is
  `.azoth/logs/client-map-loop.log`. It ends when OpenCode does and must then be started again.

## Which functions first (proposal, 2026-12-25)

Counted in `functions.jsonl`, confirmed functions only: 16,204 have priority 1 to 3 (10,507 + 1,850 + 3,847), 40,197 are
engine or library (5) and 367,208 have no clue at all (4). 284,605 have no direct caller, so the call graph alone cannot
place them: they are called through tables.

1. **What the server needs**: the functions that read or write a message, and what they call. That is priority 1 to 3.
2. **What runs when the owner plays**: mark the functions that run for the first time during one action (open the bag,
   create a character, shoot, open the quest panel) and take away those that also run when nothing happens. Each action
   gives a short list with a name, also for functions reached through tables. To build: a probe that marks each function
   once and then leaves it alone, on the private client only. Not tested: whether the client bears so many marks; start
   with one area.
3. **Order inside a list**: the current step of STATUS.md first, then functions with a message, then the most called.
4. **Never one by one**: engine and library. Name them in groups by the library they come from.
