# Client map

One entry for every named or numbered thing the client's own files already
let us list, with what is known and not known about it. A background AI
agent fills in notes all day, a few at a time; this tool owns the files, and
the agent never edits them by hand.

## Files

| File | Holds |
| --- | --- |
| `entries.jsonl` | The inventory: one generated row per thing, sorted by id |
| `notes.jsonl` | What is known about one entry, one row per id, sorted by id |
| `coverage.json` | Totals by kind, area and state |

Both JSONL files are one compact JSON object per line, ASCII only, written
through a temp file and renamed, under a lock file at
`.azoth/state/client-map.lock` (git-ignored, like the rest of `.azoth/`).
`map build` is the only command that writes `entries.jsonl`; only `map put`
writes `notes.jsonl`.

## Ids and kinds

An id is `kind:key`: `wire:3183`, `type:<guid>`, `facet:<name>`,
`trait:<Namespace::Trait>`, `trait-message:<name>`, `route:<path>`,
`operation:<name>`, `model:<name>`, `enum:<name>`, `field-table:<va>`,
`function:<name>`, `data-table:<path>`. The key is whatever the source file
already uses to name the thing, so an id never needs a second lookup table.

## Merging

A wire index is the strongest identity (it is unique and every one of the
7,052 slots is already named-or-not by `wire-type-names.json`); a GUID is
second; a bare name is used to merge only when nothing else does, and only
when it belongs to exactly one existing entry. Specifically:

- `wire-type-names.json` and `message-names.json` both key by wire index and
  seed the `wire:*` entries; `message-names.json`'s own trail (record_fn,
  lambda, thunk, type_descriptor, guid_string addresses) becomes refs.
- `az-type-registry.json` rows merge onto the `wire:*` entry their own
  `wire_type` names; a row with no `wire_type` becomes a `type:<guid>` entry.
- `client-facet-factories.json` facets merge onto the `wire`/`type` entry
  whose name matches exactly, when that name belongs to exactly one entry;
  otherwise they become a standalone `facet:<name>` entry.
- `aoi-trait-registry.json`'s trait → message lists become a `trait:*`
  entry's `children`. A message name that matches exactly one existing entry
  becomes a reference to it; one that matches none, or more than one,
  becomes (or reuses) a `trait-message:<name>` entry, since these messages
  have no GUID and are not Javelin wire types.
- `routes.json`'s `routes` and `operations` arrays become `route:*` and
  `operation:*` entries each (`path_table` is a proximity string dump, not a
  structured table, and is not read).
- `models.json` and `enums.json` are each an object keyed by name; every key
  becomes a `model:*`/`enum:*` entry, with a `va` ref when the source has one.
- `field-tables.json`'s candidate tables become `field-table:<va>` entries.
  The identifier count is recorded as a ref; the identifiers themselves are
  raw material, not an answer (see that file's own `$comment`), so they are
  not copied in.
- `client-functions.json`'s confirmed functions become `function:*` entries
  (the `_comment` key is not a function and is skipped).
- `gamedata_listing.txt`'s lines become `data-table:*` entries, one per path.

`children` is only ever set by this trait → message relation: no other
source states a dependency, so no other entry gets one.

## Area

`area` is an id from `research/progress/systems/`, or `unsorted`, guessed
by the first matching rule in `map::area::RULES` (a plain substring of the
entry's name, checked case-insensitively; most specific rules are listed
first). It is a heuristic, not a fact: extend the table when a whole
category keeps landing in `unsorted`.

## Concept-card seeding

A `wire:*` entry whose matching concept card (by `wire.id`, an exact
`0x...` hex wire number) already exists gets a starting note instead of
staying unseen, the first time `map build` runs after the entry appears.
The card's own `confidence` (research/AGENTS.md: bytes → layout → semantics
→ authoritative) becomes the note's state:

| Card confidence | Note state |
| --- | --- |
| `bytes`, `layout` | `read` |
| `semantics` | `checked` |
| `authoritative` | `proven` |

The card's `purpose` (or `summary`, truncated to 600 characters) becomes
`what`; the card's own evidence already proves the state, so the seed's
`known` names the card and its `evidence` stays empty — `map put`'s evidence
checks apply only to what an agent submits, not to this one deterministic,
auditable seeding step. A card whose `wire.id` is not a hex wire number (for
example `carrier-cmd-1`, a transport command, not a wire type) seeds nothing.
`map build` never overwrites a note that already exists, seeded or not.

## States

Stored, in `notes.jsonl`: `read` (one pass explained it), `checked` (a
second, independent pass agreed), `proven` (a finding, card or run proves
it — only `map build`'s own card seeding ever writes this; an agent's
submission claiming it is refused). An id with no row is `unseen`, computed,
never stored.

Computed, never stored: `understood` = `checked` or `proven`, with
`unknown` empty. `branch complete` = `understood`, and, recursively, every
child is too; a cycle of mutually understood entries settles as complete
together instead of looping.

## Claiming (`map next`)

`map next --count N --agent NAME [--check] [--area A] [--kind K]` claims the
ids it prints for 45 minutes in `.azoth/state/client-map-claims.json`
(git-ignored), so two agents never take the same one. Without `--check` it
offers `unseen` entries; with `--check`, entries in `read`, printing only
`id`, `kind`, `name`, `wire`, `guid` and `refs` — never `area`, `children`
or the earlier note, so the second pass stays blind. Order: the areas
`movement`, `remote-players`, `inventory-equipment`, `combat`,
`own-player-state`, `status-effects`, `npc-ai`, `loot`, `world-entry` first,
in that order, then every other named area alphabetically, then `unsorted`
last; inside an area, named entries before unnamed; then entries that are a
child of an already-read entry; then id. `map release --agent NAME` drops
every claim that agent holds.

## Submitting (`map put`)

`map put <file.json>` reads one note object or a JSON array of them and
writes nothing unless every one of them passes every check — including the
quote check below — so a batch is atomic.

A plain submission (no `agrees` field) sets `state` to `read`; claiming
`checked` or `proven` directly is refused; `checked` is only ever produced
by an agreeing check pass. A check-pass submission adds `agrees: true|false`
and a non-empty `reason`, naming the same id's existing note, which must be
in `read`. On `agrees: true`, `known`, `unknown`, `children`, `functions`,
`evidence` and `passes` are merged onto the existing note without
duplicates, and the state becomes `checked`. On `agrees: false`, the same
arrays are still merged in (a disagreeing pass still looked), but two lines
are appended to `unknown`: `disagreement: first-pass what: ...` and
`disagreement: check-pass reason: ...`, and the state goes back to `read`.
`Note::disagreements` counts these in pairs; `map disputes` lists every id
with two or more.

Every submission needs: an id that exists; to be the id's current claim
holder; a non-empty `what` of at most 600 characters; at least one
`evidence` item; every `evidence` quote at most 160 characters; every
`evidence`/`functions` `va` a `0x...` address inside the executable's
`.text`, `.rdata` or `.data`; every `children` id to exist; and the
executable to be exactly build `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`
(`D:\Games\New World\Bin64\NewWorld.exe` by default, or `--exe`).

### Quote check

The one defence against a cheap model inventing evidence: every
`evidence` quote must really be there. A `.text` address is decompiled with
zword (`decompile <exe> <va> --text --budget-ms 600000 --store <store>`) and
the quote must appear in the pseudocode, both sides compared with all
whitespace stripped. A `.rdata`/`.data` address is read directly and the
quote must equal the NUL-terminated string stored there, trimmed. The shared
sweep store `.azoth/zword-store` runs a background sweep at low priority
during this project's sessions; `map put` always decompiles into its own
store, `.azoth/zword-map`, so a quote check never waits on, or disturbs,
that sweep.

## Other commands

- `map build [--out PATH] [--check]`: regenerates `entries.jsonl` (see
  Merging above); reports, but never deletes, a note whose entry vanished.
  A `function:*` entry that `research/atlas/client-functions.json` already
  explains gets a `read` seed note too (its `what`, truncated, and
  `found_by` as `known`), the same way a concept card seeds a `wire:*`
  entry; see `map::sources::functions::seed`.
- `map coverage [--functions-total N --functions-decompiled N]`: writes
  `coverage.json`: entry counts by kind/area/state, `understood` and
  `branch_complete` totals, and the function totals when both are given.
- `map check`: both files are sorted by id, every `children` id (in either
  file) exists, and no id repeats.
- `map show <id>`: the entry, its note (or `(unseen: no note yet)`), and
  each child's state.
- `map disputes`: every id with two or more recorded disagreements.

## Functions: a map over every zword sweep candidate

`research/atlas/map/entries.jsonl` holds named, confirmed things; it was
never meant to hold the 612k function-start candidates zword's whole-image
sweep of the installed client finds (`.azoth/zword-store`, binary
`30fe6461...`, sweep `c6ceda97...`). `map functions` is a second, parallel
index over that sweep, deterministic and git-ignored, with its own small
tracked summary:

| File | Holds |
| --- | --- |
| `.azoth/client-map/functions.jsonl` | Every sweep candidate, classified (git-ignored) |
| `research/atlas/map/functions.json` | The tracked summary: totals by area and priority, top anchors |

- `map functions build [--workers N]`: fetches every candidate's address,
  extent and decompilation status from the shared sweep (`zword sweep-page`,
  paged and run with `N` concurrent workers, 6 by default — the one call
  that takes real wall time, around three seconds per 128-candidate page
  regardless of offset); checks each candidate's start against `.pdata`
  (`Pe::functions`, already exact); scans `.text` itself for direct calls
  (`E8` near-call) and rip-relative string references (`lea reg,
  [rip+disp32]` into a string table built once from `.rdata`/`.data`),
  since zword has no bulk call-edge export; builds anchors from
  `entries.jsonl`'s own refs (a wire or trait's `record_fn`/`lambda`/
  `thunk`, a facet's `facet-factory`, a named `function:*` entry's own
  `va`) and spreads each anchor's area over the call graph a few hops in
  both directions, stopping at a function with too many callers (a
  `shared-helper`); falls back to a `library`/`engine` string match, then
  `unsorted`, for whatever the spread never reaches. See
  `map::functions::{anchor,classify,library,scan,strings_table,fetch}` for
  the rules themselves; they are the actual answer, this file only locates them.
- `map functions next --count N --agent NAME [--area A]`: the `N` most
  useful functions, by `map::priority` (also what `map next` uses for
  entries) and the same claims file, with id `function:0x<va>`.
- `map functions show <0x...>`: one function's row and its note, if any.
- `map functions stats`: recomputes `functions.json` from the local index.

A function's note goes through the ordinary `map put` with id
`function:0x<va>`: `put` accepts it once that address is in the local
index, without ever adding the 612k rows to `entries.jsonl`.

## Priority

`map::priority` is the one table that orders both entries and functions:
tier 1 is the owner's first goal (login through the first zone) plus the
systems already in progress; tier 2 builds on it; tier 3 is every other
system, alphabetically; tier 4 is `unsorted`, an honest "do not know yet";
tier 5 is `engine`, `library` and `shared-helper` — not gameplay, and, for
a function, any candidate `.pdata` does not confirm as a real start (a
thunk or a duplicate body), regardless of its area. Edit the tier lists in
`reverse/everfall-re/src/map/priority.rs`, not the code that reads them.
