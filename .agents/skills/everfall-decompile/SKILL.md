---
name: everfall-decompile
description: >-
  Decompile one New World client function and record what it means for Everfall.
  Use for Ghidra, a virtual address, a wire codec, or static client analysis.
---

# One function

Also load `protocols` and `security` before any live attach. This skill does not attach Frida.

1. Take the one question from `STATUS.md`.
2. Confirm the client SHA-256 before trusting an address.
3. Fast first pass: install Zword once with `python ef.py run zword`, then use the `zword` MCP tools (`function_at`, `decompile`, `xrefs`, `find_string`) or CLI `.azoth/tools/zword/v0.2.4/zword.exe` on the stock `NewWorld.exe` (SHA-256 `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`). Zword is fast but partial: verify addresses and pseudocode with `python ef.py re decompile` before recording. Pseudocode is not source.
4. Write the plain-language result, the address, the build, and what is still unknown into `research/atlas/meanings.md` or `research/atlas/client-functions.json`. Mark guesses as guessed.
5. Stop.

Method, evidence rules, and the client map: `references/REFERENCE.md`.

Corpora under `reverse/builds/<sha256>/` stay on disk. Do not read a corpus into the chat.
