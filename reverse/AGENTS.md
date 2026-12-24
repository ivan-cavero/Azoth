# reverse/ agent notes

Static and live client analysis. Root [`AGENTS.md`](../AGENTS.md) still applies.
Skill: `.agents/skills/everfall-decompile/SKILL.md`.

## Rules

- Isolate all generated output under `builds/<full-sha256>/` (gitignored).
- Prefer xref, then strings, then one decompile (Zword, or `everfall-ghidra decompile`).
- Tools live under `reverse/tools/<kind>/`; workflows in `catalog.json`.
- Pseudocode is not verified source. Confirmed names → `research/atlas/client-functions.json`.
- AI annotations stay under `builds/<sha>/ai/` until promoted.
- Never attach Frida/debugger if EAC state is uncertain.
- Presence layouts on 1.460 need live unmarshal (runtime-built descriptors).
