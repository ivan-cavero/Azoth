# How Everfall records what it knows

Status: accepted (ADR 0011). The pending items were collected on 2026-12-22, and their
`sources` give the line numbers of that day. `meanings.md` became the findings; each one
says in `source` which lines it came from, and keeps their text word for word.

The goal is that any question about the game ("what is `0xf7f`?", "did we test
that?", "how much is left?") has one place to look, for people and for agents.

## The six records

| Record | Answers | Home | Format |
| --- | --- | --- | --- |
| Card | What is this thing, as we know it today? | `research/atlas/ontology/concepts/<uid>.json` | JSON, `schema.json` |
| Finding | What did we discover, when, and how? | `research/findings/<date>-<slug>.md` | front matter + text |
| Run | What did we try, and what happened? | `research/runs/<folder>.md` | front matter + text |
| System | What must the game do, and where are we? | `research/progress/systems/<id>.json` | JSON |
| Pending | What is left to do or to answer? | `research/pending/<slug>.md` | front matter + text |
| Function | What is this address in the client? | `research/functions/` | see "Functions" |

They link in one direction: system -> card -> finding -> run -> photo. A pending
item points at the system it unblocks. Reverse links are computed, never typed.

A card is edited in place because it is the present. A finding is history: its
text stays, and only its status, its links and a `## Correction` section change.

## Finding

```yaml
id: finding-2026-11-09-cull-limit-pct
date: 2026-11-09            # when it was found
title: One sentence that states the fact
status: current             # current | corrected | superseded
replaced_by:                # finding id, required when superseded
evidence: [decompile, capture]  # decompile | capture | live | ab | static-data | inference
builds: [<full SHA-256>]    # every client it was read from; empty when not known
wires: [0xf7f]
functions: [0x142746100]
cards: [msg.player-cull-limit-pct-change-request]
runs: []
source: where it was written before the migration
```

- `current`: nothing contradicts it.
- `corrected`: the conclusion holds, a detail was wrong. `## Correction` says which.
- `superseded`: do not use it. `replaced_by` names the finding to read instead.

One finding, one discovery. A failed hypothesis is a finding too.

## Run

The file name is the name of the local folder, so each leads to the other.

```yaml
id: run-20261219-f3d-authority
date: 2026-12-19
title: The question the run asked
result: confirmed           # confirmed | refuted | inconclusive | failed
build: <SHA-256 of the installed client>
client: private-patched     # stock | private-patched
server: <SHA-256 of the server binary>   # empty when nobody wrote it down
folder: .azoth/logs/runs/run-20261219-f3d-authority
findings: []
```

Required sections: `## Question`, `## Setup`, `## Result`, `## Not tested`. An
optional `## Photos` lists `- file.jpg: caption`.

`failed` means the run could not answer (crash, bad setup). `refuted` means it
answered, and the answer was no. Logs and photos stay in `folder`: this
repository is public and must not carry game assets.

## Pending

```yaml
id: pending-movement-violation-reset
title: What has to be done or answered
area: movement
priority: normal            # next | normal | later
state: open                 # open | blocked | done | dropped
blocked_by:                 # required when blocked
system: movement            # optional, a system id
sources: [STATUS.md:39]     # every place it came from
```

`next` means the current goal needs it. `tools/blood.ps1 records pending` prints
the list, most urgent first. Search `research/pending/` before adding an item, and add a
source to an existing one instead of repeating it.

The text says why it matters and how we will know it is finished. `done` needs a
`## Closed` section with the evidence; `dropped` needs one with the reason.

## System and progress

A system is a part of the game (movement, combat, housing). It lists
capabilities: things the game does that can be checked one by one. Each has two
independent states, because we can understand something without serving it, and
serve something by replay without understanding it.

| Knowledge | Means | Needs |
| --- | --- | --- |
| `none` | We know the game does it, not how | nothing |
| `identified` | We can name the messages, functions or tables involved | evidence |
| `decoded` | We can read the data: layout and field types | evidence |
| `understood` | We can say what each part means and predicted a live result | evidence with a run |

| Server | Means | Needs |
| --- | --- | --- |
| `none` | The Rust server does not do it | nothing |
| `partial` | It does some of it, or replays captured bytes | evidence |
| `implemented` | It does it, with tests | evidence with a `server/` path |
| `verified` | A real client confirmed it | `server/` path and a run |

`lab: true` marks something only the Python programs do. It is shown apart and
never counts as the server.

Evidence is `card:<uid>`, `finding:<id>`, `run:<id>` or a repository path.
A new capability is a draft until a person checks it and sets `reviewed: true`.
Agents never set it. The report counts the checked ones apart, so a draft never
passes for a fact.

### The dictionary grows

Nobody knows the full list yet. Any agent that finds something new adds it, without
asking, in the same change as the finding:

1. Look for it first: search the systems, the cards and the findings.
2. A new thing the game does is a capability in the system it belongs to. When no
   system fits, create one: a file in `research/progress/systems/` with one
   sentence of `why`.
3. When a capability turns out to be several things, split it. When two are the
   same, join them and keep all the evidence.
4. Put each client component in `research/progress/components.json`: a system,
   `engine` or `test`. If its name does not tell, leave it out. It stays in the
   gaps list instead of hiding behind a guess.
5. Run `check`, then `record <today>`.

`tools/blood.ps1 records gaps` lists what still needs a place: components
of the client without a system, systems without a component, cards that no
capability cites, and capabilities nobody has checked. The components come from
the names inside the client, so this list does not depend on our memory.

### Percentages

`tools/blood.ps1 records report` computes them. Nobody types one.

- Every capability counts the same. No weights: a weight is an opinion that would
  move the number without anything having been learned.
- Every state is shown, with its count. There are no partial points.
- "Understood" = capabilities at `understood` / all capabilities.
- "Served" = capabilities at `verified` / all capabilities.
- Adding capabilities lowers the percentage. That is a better map, not a
  setback, so the report always prints the total beside it.
- The percentage only covers what the systems list. Until every system exists it
  is not a percentage of the game, and the report says so.

`tools/blood.ps1 records record <date>` saves the totals of the day in
`research/progress/history.jsonl`, one line per day with a change. It keeps the
number of capabilities too, so a chart can tell progress from a longer list. The
history starts on 2026-12-23: earlier states were never written down, and only
the dates of findings, runs and cards can be drawn before that day.

## Functions

The third measure: how much of the client has a name. It needs no opinion about
what the game "should" do, because the total comes from the binary itself.
`research/functions/inventory.json` holds the measured total for each build.

- The full list (address, size, hash, callers) is derived data. It is generated
  per build and stays local, like the rest of `reverse/builds/`.
- What we learn is tracked, one record per known function: address, build, name,
  what it does, state and evidence. The states are `unknown`, `named` (we know
  what it is) and `understood` (we know what it does and how it is used).
- An address only means something with its build. When the client updates, a
  function is matched by its content, and one that cannot be matched goes back to
  `unknown` for the new build instead of keeping a wrong name.
- The total includes third-party libraries (engine, SDKs, runtime). They are
  tagged as `library` and reported apart, so they do not hide the game's share.

## Finding what is already known

Search before you investigate or write anything:

```powershell
tools\blood.ps1 records search 0xf37              # a wire id
tools\blood.ps1 records search 0x1426d64f0        # an address; FUN_1426d64f0 is the same
tools\blood.ps1 records search equip item         # every word must appear
tools\blood.ps1 records search --all movement     # without cutting long lists
```

It prints the cards, findings, runs, systems, pending items, client functions, names
and documents (also the closed logs in `docs/archive/logs/`), each with its state and file. `(related)` marks what is linked to a
direct match. An address also finds a function whose recorded range contains it.
Read the state first: a corrected or superseded finding says what replaced it.

## Rules

- A fact lives in one record. The others link to it.
- Evidence or it is a guess, and a guess says so.
- Never delete a finding because it was wrong. Correct or supersede it.
- `tools/blood.ps1 records check` must pass before the work is called done.
- Before deleting code, its measurements and reasons go into a record (ADR 0012).
