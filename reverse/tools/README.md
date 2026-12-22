# reverse/tools

Static analysis CLIs for the New World client. Prefer:

```text
python ef.py re list
python ef.py re <workflow> …
```

Layout is by kind (`corpus/`, `pe/`, `type/`, `pak/`, `wire/`).
Shared helpers live in `common.py`. Workflows are declared in `catalog.json`.

Do not commit build output; write under `reverse/builds/<sha256>/`.

## Retired tools

Deleted on 2026-12-22 because nothing used them. If one is needed again, write it in
Rust under `tools/`. The old code is in git: `git show 1cb351b9:reverse/tools/<path>`.
The fixed addresses were not checked against the current build.

| Path | What it did | Use today |
| --- | --- | --- |
| `pe/disasm.py` | Disassembled a range of addresses | Zword `instructions_at` |
| `pe/findstr.py` | Found three connection messages that the string index skips for their length | Zword `find_string` |
| `pe/midref.py` | Found code that points at the middle of a string, and pointers to it in `.rdata` | Zword `xrefs`; not checked for the middle of a string |
| `pe/findcalls.py` | Listed the calls to the spawn getters `0x145A92370`, `0x145A905C0` and `0x145A923C0` inside `0x14644A070` | Zword `callees` |
| `pe/find-player-setter.py` | Looked for a write to `[rax+8]` just after each call to the manager singleton `0x141026080` | `pe/find-disp-writes.py` |
| `pe/find-id-writer.py` | Looked for writes to `[reg+8]` in `0x146800000`-`0x146900000`, for the local player's entity id | `pe/find-disp-writes.py` |
| `pe/mgr-storage-refs.py` | Listed the code that uses the manager's storage at `0x14A2FB9F0` | Zword `xrefs` |
| `pe/fsmmap.py` | Read the jump table of the connection state machine: states from 10, index at `0x14644EAB4`, offsets at `0x14644EA94` | Rewrite if needed |
| `pe/gamesec.py` | Listed the configuration keys read near each use of `game-security` (`0x1484CB2F0`) | Zword `xrefs`, then `decompile` |
| `type/dump-type-table.py` | Printed the message type table at `0x14860AFD8` | `type/scan-message-registry.py` |
| `eac/eac.py` | Read the anti-cheat's `Settings.json` and listed its logs, from disk only | `research/docs/EAC.md` |
| `ops/_fetch_cms.py` | Downloaded the public channel, news and tiles JSON that the client asks for | Rewrite if needed, before the official service closes |
