# Which tool answers which question

Start at the top and stop at the first row that answers. A static answer is
cheaper than a live one, and it can be repeated.

| Question | Tool | Know before using it |
| --- | --- | --- |
| Do we know this already? | search `research/` for the address, wire id or name | A 1.400 address says nothing about 1.460 |
| What does this function do? Who calls it? Who uses this string? | Zword MCP: `decompile`, `callers`, `xrefs`, `find_string`, `function_at` | Seconds per answer. Results marked `partial` do not prove absence |
| Which data table points at this string? | Zword `search_bytes` with the address as 8 little-endian bytes | `xrefs` lists code and function pointers but not these: it found 0 of 24 |
| Is this pseudocode right? | `instructions_at` (Zword) for the bytes, or a second decompiler: `everfall-ghidra decompile --target <va>` | Do this before recording a layout. Two decompilers agreeing is still static evidence |
| A long caller chain, or a whole phase | `everfall-ghidra serve`, `everfall-ghidra campaign` | The first Ghidra import is slow; keep one project per build |
| Who writes the field at `+0x240`? | Zword `search_instructions` | An offset is shared by unrelated classes. Check the object type |
| What is this wire id or type called? | `research/derived/wire-type-names.json`, then `everfall-re message-names <wire>` | `everfall-re` is built with `cargo build --release` in `reverse/everfall-re` |
| Where does one field end and the next begin? | `everfall-re field-differential` over many captured bodies | Compares bodies of one width only |
| Which message does this key or panel send? | `everfall-pak input-contract`, then `everfall-re segment-types` on a labelled run | A Rust server log does not name record types; use a Python world log |
| What do the game's tables, UI or scripts say? | `everfall-pak pak-index`, `pak-read`, `datasheet`, `uicanvas`, `luac` (`cargo build --release` in `reverse/everfall-pak`) | Read-only on the install. Never commit the assets |
| Which address does this code have in a new build? | Zword `search_bytes` (through `invoke_tool`) with a pattern such as `48 83 bf ?? ?? 00 00 00 0f 84` | Match the content, never the old number |
| What value does it have while the game runs? Is this code reached at all? | Frida: see the `everfall-live` skill | Only when no row above can answer |

## Ghidra

For a long investigation, use one foreground worker per stock build. From the
repository root in PowerShell, set these in each terminal (change the hash
when the installed build changes):

```powershell
$gh = '.\reverse\everfall-ghidra\target\release\everfall-ghidra.exe'
$work = 'reverse/builds/30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033'
$q = "$work/decomp-queue"
Get-Process everfall-ghidra,java,javaw -ErrorAction SilentlyContinue
if (Test-Path "$q/server.pid") { Get-Process -Id (Get-Content "$q/server.pid") }
Get-Item "$q/ready" -ErrorAction SilentlyContinue
```

Reuse a live launcher with a fresh `ready`. A stale marker can survive
`stop`. If opening, wait for `ready` and check `$work/decomp-server.log`.
There is no service `status` command; `campaign status` reports research progress.

Only when idle, with `ghproj/azoth.gpr` and `ghproj/azoth.rep` present under
`$work`, run `& $gh serve` in a dedicated persistent terminal. Coordinate
startup: it clears the old queue. Requests use local files, with no port.
From a second terminal run `& $gh decompile --target <VA>` or
`& $gh campaign run --phase <phase>` serially. Both reuse the worker.
Leave it open between queries. Only the owner should run `& $gh stop`
when everyone is finished.
