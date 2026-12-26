---
name: everfall-decompile
description: >-
  Answer one question about the New World client from its files, and record what it
  means for Everfall. Use for a virtual address, a function, a wire codec, a string,
  a game table, or to choose between Zword, Ghidra, the PE tools and Frida.
---

# One function

Also load `protocols` and `security` before any live attach. This skill does not attach Frida.

1. Take one question: the one asked, or the next step in `STATUS.md`. Run `tools/blood.ps1 records search <address, wire id or name>` first: it may be answered.
2. Confirm the client SHA-256 before trusting an address. Reuse matching evidence unless the question needs new coverage. For new work follow [shared queries and timings](../../../docs/runbooks/zword.md#shared-queries): group by build and function, batch independent calls, and reuse saved artifacts. For extended work use the warm Ghidra workflow in `references/TOOLS.md`.
3. Choose the tool with `references/TOOLS.md`. Usually that is Zword (MCP tools, or `.azoth/tools/zword/v0.2.4/zword.exe`; install once with `tools\setup.ps1 -Re -Register`) on the stock `NewWorld.exe`, SHA-256 `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`. Check the result a second way before recording it. Pseudocode is not source.
4. Write the plain-language result, the address, the build, and what is still unknown into a finding in `research/findings/` (format in `research/KNOWLEDGE.md`), and the function into `research/atlas/client-functions.json`. Mark guesses as guessed.
5. Link the run and record tool timings, coverage, failed attempts and unresolved questions. For messages or fields follow `everfall-meaning`; keep unknowns in `research/UNNAMED.md`. The coordinator closes checks and history once.

Method, evidence rules, and the client map: `references/REFERENCE.md`.

Corpora under `reverse/builds/<sha256>/` stay on disk. Do not read a corpus into the chat.
