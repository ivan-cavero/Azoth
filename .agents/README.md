# Agent skills

`AGENTS.md` loads in every session and lists when to use each skill. A skill is the
rulebook of one domain; it loads only when needed.

## How a skill is written

- `SKILL.md` is the procedure, in under about 60 lines. Long detail goes to
  `references/` in the same folder, one level down.
- The description says what the skill does and when to use it: it is all an agent sees
  before loading it.
- It says how to work, never how the project is going. The state lives in `STATUS.md`
  and `research/`, so a skill does not go stale.
- One rule has one home. Link to it instead of copying it.
- `blood`, `rust-best-practices` and `rust-review` come from other projects. Their
  `VENDORED.md` says from where. Do not edit them: the project's own skills win.
