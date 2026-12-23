# Agent skills

`AGENTS.md` is the session file. It stays short. A skill is the rulebook for one domain. Load the skill before editing that domain. Load `reference.md` in the same folder only when the task needs the detail.

## Workflow

| Skill | When |
| --- | --- |
| `everfall-next` | Where the project is going |
| `everfall-meaning` | A concept card or a finding: what a message means |
| `everfall-decompile` | One client function |
| `everfall-live` | One measured private-client session |
| `everfall-server` | Server crates, the tick, DTLS, gameplay |

## Domain

| Skill | When |
| --- | --- |
| `rust` | Any Rust |
| `blood` | Any `.blood` file. Read `docs/blood.md` first |
| `python` | Lab, `ef.py`, scripts |
| `javascript` | `platform/web` |
| `protocols` | Bytes, messages, DTLS, captures |
| `security` | Secrets, auth, EAC, admin, supply chain |
| `naming` | New names |

The retired `azoth-*` skills and `.agents/prompts/` were removed on 2026-12-03. Their measured method lives in each skill's `references/`.

## How a skill is written

`SKILL.md` is the procedure. Longer checklists live in `references/REFERENCE.md` in the same skill folder, one level down. Cursor only shows the description until the skill is relevant, and `paths` in the frontmatter limits Rust, Python, JavaScript, and protocol skills to the files they govern.
