# Which tool answers which question

Start at the top and stop at the first row that answers. A static answer is
cheaper than a live one, and it can be repeated.

| Question | Tool | Know before using it |
| --- | --- | --- |
| Do we know this already? | search `research/` for the address, wire id or name | A 1.400 address says nothing about 1.460 |
| What does this function do? Who calls it? Who uses this string? | Zword MCP: `decompile`, `callers`, `xrefs`, `find_string`, `function_at` | Seconds per answer. Results marked `partial` do not prove absence |
| Is this pseudocode right? | `instructions_at` (Zword) for the bytes, or a second decompiler: `ef.py re decompile --target <va>` (Ghidra) | Do this before recording a layout. Two decompilers agreeing is still static evidence |
| A long caller chain, or a whole phase | `ef.py re decompile --serve`, `ef.py re campaign` | The first Ghidra import is slow; keep one project per build |
| Who writes the field at `+0x240`? | Zword `search_instructions`, then `reverse/tools/pe/find-disp-writes.py` | An offset is shared by unrelated classes. Check the object type |
| What is this wire id or type called? | `research/derived/wire-type-names.json`, then `ef.py re message-names` | |
| Where does one field end and the next begin? | `ef.py re field-differential` over many captured bodies | Compares bodies of one width only |
| Which message does this key or panel send? | `ef.py re input-contract`, then `ef.py re segment-types` on a labelled run | |
| What do the game's tables, UI or scripts say? | `ef.py re pak-index`, `pak-read`, `uicanvas`, `luac` | Read-only on the install. Never commit the assets |
| Which address does this code have in a new build? | `reverse/tools/pe/bytepat.py` with a byte pattern | Match the content, never the old number |
| What value does it have while the game runs? Is this code reached at all? | Frida: see the `everfall-live` skill | Only when no row above can answer |
