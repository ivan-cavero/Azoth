# Everfall dev ledger

A local, private web page that shows what the project knows about the 1.460
client and how it knows it: runs against the client, concept cards, the
`meanings.md` dictionary, wire ids, decompilation landmarks, fixtures, builds,
`STATUS.md` and the feature logs, and git activity.

It is separate from `platform/web` on purpose. That site is public (GitHub
Pages); this one reads `.azoth/logs/`, which git ignores, and must never be
published. Nothing here is committed except the code: `site/data/` is ignored.

Runtime: **Bun 1.5.0** (`bun --version`). No packages, no `package.json`, no
install step: `build.ts` and `serve.ts` use only Bun and Node built-ins, and
the page is plain HTML, CSS and JavaScript.

## Run it

From the repository root:

```text
bun platform/dev-web/serve.ts                 # http://127.0.0.1:8091/
bun platform/dev-web/serve.ts --port 8095
platform\dev-web\ledger.cmd                   # the same, from Explorer or any folder
```

`serve.ts` builds every section once (about 0.6 s), keeps the data in memory
and watches the sources with native file events. A change is debounced for
250 ms, then only the sections that read the changed path are rebuilt
(a new run folder rebuilds Runs in about 40 ms) and open pages are told over
Server-Sent Events (`/api/events`). The page redraws the open section in
place, keeping scroll, filters and focus.

The badge in the rail and top bar says where the page stands: **Live**
(stream open), **Reconnecting** (the browser is retrying), **Polling** (the
stream has been down for 10 s; the page re-reads the manifest every 30 s),
**Paused** ("Follow changes" is off; new data waits behind a toast), or
**Static** (no server). It binds to 127.0.0.1 only.

To write the data files without serving, for any static server over
`platform/dev-web/site/`:

```text
bun platform/dev-web/build.ts
```

Raw file links (`/raw/...`), Regenerate and live updates need `serve.ts`.

## Using the page

- `Ctrl K` (or the search button) jumps to any section, run, card, meaning,
  wire id or landmark. `/` focuses the current page's filter.
- Filters live in the address: `#/runs?outcome=stalled`,
  `#/wire?q=0x65c&only=all`, `#/atlas/msg.receive-player-spawn-point`,
  `#/meanings/12`. Copy the address to share the exact view.
- Under 1100 px the section list becomes a drawer; under 760 px tables turn
  into one card per row.

## Endpoints

| Path | What |
| --- | --- |
| `/data/<name>.json` | one section; ETag and gzip; `.cache.json` is never served |
| `/data/thumbs/<run>--<shot>.small.jpg` | run screenshots, resolved inside `.azoth/logs/runs/` |
| `/raw/<path>` | allowlisted repository text, last 2 MiB; refuses `..`, `\`, `:`, `//`, trailing dots or spaces, and key or env suffixes |
| `/api/events` | SSE: `hello`, `update {changed}`, `reload` when the page code changes |
| `/api/health`, `POST /api/regenerate` | liveness; full rebuild |

## Where each section reads from

| Section | Source |
| --- | --- |
| Ledger | everything below, plus `STATUS.md` "Next" and git |
| Runs | `.azoth/logs/runs/*/` (private-run/phase logs, netd.log, Game.log, probe.log, preflight files), `.azoth/logs/ab-runs.jsonl`, file names under `.azoth/logs/` |
| Atlas, Graph | `research/atlas/ontology/concepts/*.json`; card add dates from git |
| Dictionary | `research/atlas/meanings.md` |
| Wire | `az-type-registry.json`, `javelin-messages.json`, cards, `wire-bodies.json`, `research/derived/inbound-requests.json`, wire ids quoted in `meanings.md` |
| Decompilation | `client-functions.json`, `decomp-campaign.json`, `research/derived/decomp/`, `research/derived/*.json`, the decomp docs |
| Fixtures | `research/fixtures/wire/` |
| Builds | `research/atlas/builds.json` |
| Roadmap | `STATUS.md`, `odd/tasks/*.md`, `docs/adr/`, `docs/plans/`, `research/docs/` |
| Activity | `git log`, `git status` (refreshed with any rebuild at most every 30 s) |

## Limits

- A run's outcome is the launcher's own verdict line; without one it falls back
  to Game.log (InGame plus `[WARNING] Slice:` lines). It is not a field-level
  measurement.
- netd.log and Game.log are summarised line by line and cached by size and
  mtime; loose logs under `.azoth/logs/` are listed, never read (one is 1.7 GB).
  Appending to a loose log does not rebuild; creating or deleting one rebuilds
  Runs.
- Git runs with `GIT_OPTIONAL_LOCKS=0`, so the ledger never writes
  `.git/index` and never wakes its own watcher.
- The test count on the Ledger is the one `STATUS.md` states; the page does not
  run `cargo test`.