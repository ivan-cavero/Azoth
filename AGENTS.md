# AGENTS.md

Everfall is a private New World server. Goal: understand the whole client, name every
part of it, and run our own server from what we understood. Azoth is the project's old
name and a resource in the game: never rename the resource.

This file loads in every session. The rules of each domain are in its skill.

## How to work

- **Asked to do it** ("hazlo", "vamos", "implementa", "fix"): do that step, then stop.
- **Asked why or whether**: answer and point at the constraint. Do not start coding.
- **"Por dónde vamos"**: read `STATUS.md`, answer the one next step, wait.
- Unclear which one: ask "¿Lo resuelvo o lo dejamos en guía?"

## Knowledge

Search before you investigate, and write down what you learn. Chat is not a record.

```powershell
tools\blood.ps1 records search <wire id, address, name or words>
tools\blood.ps1 records check      # both must pass before the work is done
tools\blood.ps1 checks all
```

| What | Where |
| --- | --- |
| Formats, states and rules | `research/KNOWLEDGE.md` |
| What a message or field means | `research/atlas/ontology/concepts/` |
| A discovery, one file each | `research/findings/` |
| A test, also when it failed | `research/runs/` (logs and photos stay in `.azoth/logs/runs/`) |
| Systems and how far each one is | `research/progress/systems/` |
| What is left to do | `research/pending/` |
| The state and the next step | `STATUS.md`, under 60 lines and 6 KB |

Say what was measured and what was inferred, the client's SHA-256, and what was not
tested. Do not read `docs/archive/` or `docs/journal/raw/` whole: search them.

## Compare what players see

What one player sees of another is judged with pictures, not only numbers: both clients at the same moment,
side by side, labelled (`efm compare-now`, `efm compare`; how is in the `everfall-live` skill). Do it in both
directions, look at the sheet full size before saying it matches, and keep it in the folder of the run.

## Pictures in notes

A note has a picture only when the note would be worse without it: usually none, at most 3 per note.
`efm keep PICTURE --for ID --note "what it shows"` saves a lossless WebP under `.azoth/history/` and
prints the `![what it shows](history:ID/file.webp)` line to paste into the note. Raw captures are temporary.

## Always record (every session)

Useful records only: don't save data for the sake of it. Save what changes a decision or the
model of the game/server: a measured fact, a failure/error (for the error-rate history), a
decision and its reason, a server consequence, a validated test. Skip noise, duplicates and
chat filler. It must be readable in the internal web and queryable by an AI.

This is not optional and does not wait for the end of a task:

- Write to `research/` **as you go** the useful things: every measured fact, command, probe output,
  failed attempt, crash, anomaly, decision and server consequence. A chat message is not a record.
  If it is not in a file under `research/`, it is lost.
- **Every analysis must reach a file.** For any question about client memory, the binary, offsets,
  vtables/RTTI, codecs, build/compiler references or what the server must do, invoke the
  `everfall-internals` subagent (or follow its contract yourself) and make sure it returns the
  written finding/card/function/pending files, not only an answer.
- **Never lose an execution.** Every test, probe, live run or server run, including failed ones,
  gets its `research/runs/<id>.md` with Question, Setup, Result, Not tested; its logs, photos and
  probe outputs stay under `.azoth/logs/runs/<id>/`. Record the build and server SHA-256.
- Before saying something is done, update `research/pending/`, `research/progress/systems/`,
  `STATUS.md` if the next step changed, then run `tools\blood.ps1 records check`,
  `tools\blood.ps1 checks all`, and `tools\blood.ps1 records record <today>`.
- A session is only finished when the next session can continue from the files alone, without
  asking what happened or what was tried.

## OpenCode scripts (all agents)

- In Code Mode use `filePath`: `path` is a host global. Use the session's tool signatures.
  For a complete small file use `await Bun.file(filePath).text()`; `tools.read` may be paged.
- Derive edits from the current file, preserving CRLF/LF. Check for one exact match before
  writing. For conflicts use the actual marker lines and labels from the file.
- For JSON, parse first, serialize changed values with `JSON.stringify`, then parse the
  complete proposed text **before** one write. Re-read to verify. Avoid reformatting the file.
- A failed script can leave earlier edits applied. Inspect the diff before retrying.
- For `zword.discover_tools`, omit `limit` (default 10) or use 1–20. Pass `next_offset`
  as `offset` for more results. Use `name` alone for a known tool's schema.

## Code

- **Server**: Rust, in `server/`. It encodes a field only after its concept card names it.
- **Everfall Console** (`efm`): Rust, in `platform/client-manager/`.
- **Records tool and repository checks**: Blood, in `tools/`. Read `docs/blood.md`.
- **Analysis tools**: Rust, in `reverse/everfall-re` (types, messages, logs),
  `everfall-ghidra`, `everfall-pak` (game files), `everfall-capture` (official sessions) and
  `everfall-probe` (Frida).
- **Python**: none, and no new one (ADR 0012, ADR 0014). A `services/world/` path in an
  old note is in git: `git show 8900382c:<path>`.
- **Local only**: `.azoth/` has tools, logs and builds. The private client's folder is
  set in `.azoth/private-install.json`. The game's install is read-only.

1. Simple and readable wins. If a few sentences cannot explain the change, redesign it.
2. Delete dead code in the same change.
3. A comment gives a reason or a measurement, never what the code already says.
4. Do not mix a refactor with a behavior change.
5. Correct first, then fast. The world tick has 20 ms.
6. Match the file you edit. Do not reformat what you did not change.

## Builds and worktrees

- Work in the project itself. A worktree only when two agents change the same part at once.
- Whoever opens a worktree closes it: merge, check, then remove the worktree, its branch and its target folder; the task is not done before that.
- Debug by default; release only to measure performance or publish. Do not build the same thing twice.
- Keep one `target/` per workspace; a shared target folder makes parallel agents wait on cargo's lock.
- `tools\blood.ps1 checks check-leftovers` warns about linked worktrees and target folders over 1 GB; it deletes nothing.

## Skills

| Load | When |
| --- | --- |
| `everfall-next` | "qué es lo siguiente", "por dónde vamos" |
| `everfall-meaning` | naming a message or field, writing a card or a finding |
| `everfall-decompile` | a question the game's files can answer |
| `everfall-live` | a question that needs the game running |
| `everfall-server` | server crates, the tick, DTLS, gameplay |
| `protocols` | bytes, messages, DTLS, captures |
| `rust` and `rust-best-practices` | any `.rs` file; `rust` wins when they disagree |
| `rust-review` | reviewing Rust |
| `blood` | any `.blood` file |
| `security` | secrets, login, Easy Anti-Cheat, probes, dependencies |
| `naming` | a new file, type, function or crate |
| `everfall-internals` (subagent) | Reuse current records first. For new client or contract evidence delegate once per build and question, or follow its recording contract yourself. |

## Never

- Read or print `.env` values, tokens, keys or private certificates.
- Run a script straight from a URL.
- Attach Frida or a debugger without confirming that Easy Anti-Cheat is not running.
- Put New World files or assets in git, or claim affiliation with Amazon.
- Add a dependency, delete in bulk or drop data without asking.
- Use or close a game client that another agent or a person holds (`efm status`).

## Git

- Commit and push only when asked. One purpose per commit.
- `type(scope): what changed and why`, with `feat`, `fix`, `refactor`, `chore`, `docs`, `test` or `perf`.
- The repository is public. No secrets, no force-push to `main`, no pull request unless asked.
