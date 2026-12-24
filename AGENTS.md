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

## Code

- **Server**: Rust, in `server/`. It encodes a field only after its concept card names it.
- **Client manager** (`efm`): Rust, in `platform/client-manager/`.
- **Records tool and repository checks**: Blood, in `tools/`. Read `docs/blood.md`.
- **Analysis tools**: Rust, in `reverse/everfall-re` (types, messages, logs),
  `everfall-ghidra`, `everfall-pak` (game files), `everfall-capture` (official sessions) and
  `everfall-probe` (Frida).
- **Lab** (`ef.py`, `lab/`, `scripts/`, `services/world`): the last
  Python, being retired. No new Python (ADR 0012). Before deleting any, record what it measured.
- **Local only**: `.azoth/` has tools, logs and builds. The private client's folder is
  set in `.azoth/private-install.json`. The game's install is read-only.

1. Simple and readable wins. If a few sentences cannot explain the change, redesign it.
2. Delete dead code in the same change.
3. A comment gives a reason or a measurement, never what the code already says.
4. Do not mix a refactor with a behavior change.
5. Correct first, then fast. The world tick has 20 ms.
6. Match the file you edit. Do not reformat what you did not change.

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
| `python` | changing the lab |
| `security` | secrets, login, Easy Anti-Cheat, probes, dependencies |
| `naming` | a new file, type, function or crate |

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