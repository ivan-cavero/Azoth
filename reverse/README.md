# Client reverse engineering

This directory contains the tools and local output for analyzing the New World
client. It does not contain runtime server code.

| Path | Purpose |
| --- | --- |
| `everfall-re/` | Executable, type and message scanners, and log analysis |
| `everfall-ghidra/` | Ghidra driver: one function, a campaign or the whole executable |
| `everfall-pak/` | PAK, table, texture, script and UI readers |
| `everfall-capture/` | Recorder for sessions on the official servers |
| `tools/` | The Java that Ghidra runs, and what replaced each old script |
| `everfall-probe/` | Frida probes for the private client while it runs |
| `builds/<full-executable-sha256>/` | Ignored Ghidra project, function corpus, pseudocode, indexes, and logs for one client build |

Start with the [decompilation workflow](../research/docs/DECOMPILATION.md).
Run `tools\setup.ps1 -Re` once to install the current locked Ghidra and JDK under
`.azoth/tools/`. Use `everfall-ghidra decompile --symbol <confirmed-name>` for
a targeted function, or `everfall-ghidra corpus` for full function coverage.
Generated output is local, keyed by the full executable SHA-256, and
regenerable. Which tool answers which question:
[`TOOLS.md`](../.agents/skills/everfall-decompile/references/TOOLS.md).

After a client update, `tools\blood.ps1 checks check-builds` lists the records of an older
build, and `everfall-re <command> --check` compares one with the installed client (`az-types`,
`traits`, `messages`, `wire-names`, `facets`, `rtti`).

Start a probe with `efm probe`. Read [its README](everfall-probe/README.md) first: an
address belongs to one build.

Confirmed names and evidence belong in
[`research/atlas/client-functions.json`](../research/atlas/client-functions.json).
Candidate names and pseudocode are analysis aids. They are not recovered
source; verify the behavior Azoth depends on against independent evidence.
