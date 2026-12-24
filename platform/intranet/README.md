# Everfall Intranet

A website for this computer that shows what the project knows, how far it is and how stable it
has been. It reads the repository on every load and never writes. Internal tool.

```text
cd platform\intranet
cargo run --release               # http://127.0.0.1:8095/ until Ctrl+C
cargo run --release -- --port N   # when 8095 is taken
```

## The pages

| Page | What it answers |
| --- | --- |
| Progress (`/`) | What is the next step, how much do we understand and serve, and how did that change over time? |
| Stability (`/stability`) | How often did a run answer its question, which runs did not confirm, what crashed, and what is blocked now? |
| Activity (`/activity`) | What did a real client confirm, and what happened each day? |
| Dictionary (`/dictionary`) | What is this message, field, wire id, address, component or type, and what has no name yet? |
| Records (`/records`) | What did we find, try, decide and leave for later? |

The search box reads all of it: `0x8a`, `FUN_146e65660`, a name, or words. `/` jumps to it.

Everything has an address that can be shared, such as `/findings/2026-12-24-rejoin-crash`,
`/wires/0x8a`, `/functions/FUN_146e65660`, `/activity/2026-10` or `/runs?state=failed`. An edited
file shows on the next load, and so does a new one.

## For AI and scripts

Do not scrape the HTML; read the JSON. Every endpoint is read-only and computed from the same
archive as the pages.

| Endpoint | Returns |
| --- | --- |
| `/api/progress.json` | Current totals and measures with counts and percentages, `goal_now` and `next_step` from `STATUS.md`, saved history snapshots, every system and capability, dated findings/runs by month, and the client function inventory. |
| `/api/stability.json` | Run error rate over time: summary, the last 10-run window, cumulative points, raw counts by month, runs that did not confirm, crash findings, open blockers, closed pending items, recent decisions, and the counting method. |
| `/api/search.json?q=...` | The same search as `/search`. Add `&kind=cards` (or `fields`, `findings`, `runs`, `pending`, `decisions`, `wires`, `components`, `functions`, `types`, `documents`, `commits`, `systems`) to show every answer of that kind. Each answer has `kind`, `key`, `title`, `url`, `state`, `note`, `fit` (`exact`, `direct`, `related`, `mention`) and `snippet` when there is one. |
| `/llms.txt` | Plain-text index of the pages, endpoints, URL shapes and search syntax. |

`GET` and `HEAD` only. A missing `q` on search returns `400` with a JSON `error` and an example.
JSON responses carry `Content-Type: application/json; charset=utf-8` and `Cache-Control: no-cache`.

## How numbers are counted

### Stability (`/stability`, `/api/stability.json`)

- One unit is one readable run in `research/runs/*.md`, placed on its `date` with its `result`:
  `confirmed`, `refuted` (answered no), `inconclusive` (did not answer) or `failed` (could not
  answer: crash, bad setup).
- **Not confirmed** = refuted + inconclusive + failed. The cumulative rate is that count over all
  runs on or before each date. A second dashed line is **failed only**. Days without runs keep
  the previous value, not zero; the x axis has a point on every date with at least one run.
- **Recent window** is the last 10 runs in date order (file name as tie-breaker).
- **Raw counts by month** keep every calendar month from the first run to the last, including a
  month with no runs (shown at zero with no rate). Fewer than 10 runs at a point or in a month is
  marked `small_sample`. All rates come from the runs on record so far; the page states the
  sample size and marks small samples.
- **Documented crashes** are findings whose title contains `crash` (case-insensitive, so also
  `crashes` or `crashed`). Findings have no crash field, so this title filter is the only clean
  derivation; a crash mentioned only in body text is not counted.
- **Open blockers** are pending items with state `blocked`, as of now. Pending records have no
  date, so blockers are listed and not drawn over time. Closed and dropped pending items,
  recent decisions (ADRs), and every run that did not confirm are listed with links.
- No new record format was added. A crash field and dated pending transitions would let crashes
  and blockers be charted without those limits; see
  `research/pending/intranet-stability-fields.md`.

### Progress over time (`/`, `/api/progress.json`)

- **Saved snapshots** come from `research/progress/history.jsonl`, one line per day saved with
  `records record`. They chart knowledge (`none`/`identified`/`decoded`/`understood`), server
  (`none`/`partial`/`implemented`/`verified`), capabilities, findings, runs and pending over time.
  The first snapshot is 2026-12-23; earlier states were never saved. The page also shows the
  current goal and next step from `STATUS.md`.
- **Records by their own dates** count findings and runs by each record's date for all months on
  record now. A record added or corrected later can change a past month; saved snapshots are what
  was recorded on that day. `records_by_month` in the JSON carries monthly and cumulative counts.
- Current totals equal `tools\blood.ps1 records report`: 35 systems, 152 capabilities, and every
  state shown with its own count. Percentages cover what the systems list so far, never the whole
  game. `history.pending` is the unfinished count (open + blocked) saved by `records record`.

## What it never shows

- `.env` files, `.azoth/`, `research/sessions/`, `research/atlas/observed-endpoints.json` and
  whatever git ignores, neither in a page, a search, nor a JSON endpoint.
- Anything outside the two lists of `src/library.rs`. An address is compared with the names on
  those lists and never becomes a path on the disk.

It listens only on 127.0.0.1 and refuses a request that names another host, so another website
cannot read it through the browser. A record that breaks a rule of
[KNOWLEDGE.md](../../research/KNOWLEDGE.md) counts for nothing: Records, then "Records to
repair", says which one and why. The same page lists what cards and systems cite and is gone.

Nobody records milestones, so Activity computes them: a capability that is served or understood,
on the day of the first confirmed run it cites.

## Changing it

| To | Edit |
| --- | --- |
| Show another file or folder | `FILES` or `FOLDERS` in `src/library.rs` |
| Read a new field of a record | `src/record.rs`. Until then, a finding, run, system or pending item with that field is a record to repair |
| Add a page or endpoint | `src/site.rs`, and `src/api.rs` for the endpoint list and `llms.txt` |
| Change how stability is counted | `src/stability.rs` |
| Change how progress over time is drawn | `src/progress.rs` |
| Change how it looks | `assets/site.css`, after reading [DESIGN.md](../../DESIGN.md) |

```text
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test                        # opens every page and endpoint of the real repository
```