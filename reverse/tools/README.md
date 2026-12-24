# reverse/tools

The analysis tools are Rust now:
`reverse/everfall-re`, `reverse/everfall-ghidra`, `reverse/everfall-pak` and
`reverse/everfall-capture`. This file says what replaced each old script.

Do not commit build output; write under `reverse/builds/<sha256>/`.

## Replaced by `reverse/everfall-re`

Deleted on 2026-12-23, and the fixture exporters on 2026-12-24. Build with `cargo build --release`
in `reverse/everfall-re`, then run `reverse/everfall-re/target/release/everfall-re <command>` from the
checkout. The old code is in git: `git show 709b46af:<path>` (later ports `git show 19541086:<path>`).

| Old path | Command |
| --- | --- |
| `reverse/tools/type/scan-az-types.py` | `az-types` |
| `reverse/tools/type/scan-trait-registry.py` | `traits` |
| `reverse/tools/type/scan-message-registry.py` | `messages` |
| `reverse/tools/type/scan-wire-names.py` | `wire-names` |
| `reverse/tools/type/scan-client-facets.py` | `facets` |
| `reverse/tools/type/rtti.py` | `rtti`, `rtti find <text>` |
| `reverse/tools/type/message-names.py` | `message-names` |
| `reverse/tools/type/field-differential.py` | `field-differential` |
| `reverse/tools/type/segment-types.py` | `segment-types` |
| `scripts/measure/inbound-inventory.py` | `inbound` |
| `scripts/export/export-spawn-fragments.py` | `export-spawn-fragments` |
| `scripts/export/export-wire-bodies.py` | `export-wire-bodies` |
| `scripts/export/export-wire-fixtures.py` | `export-wire-fixtures` |
| `scripts/wire/logwire.py` | Decoding in `everfall-re` `export::corpus` and `everfall-wire` |
| `scripts/measure/measure-inventory-grammar.py` | Result in `research/findings/2026-12-24-inventory-grammar-remeasured.md`; not ported |
| `reverse/tools/tests/test_wire_fixtures.py` | Tests in `everfall-re` `export::wire_fixtures` |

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
| `pe/find-player-setter.py` | Looked for a write to `[rax+8]` just after each call to the manager singleton `0x141026080` | Zword `search_instructions` |
| `pe/find-id-writer.py` | Looked for writes to `[reg+8]` in `0x146800000`-`0x146900000`, for the local player's entity id | Zword `search_instructions` |
| `pe/mgr-storage-refs.py` | Listed the code that uses the manager's storage at `0x14A2FB9F0` | Zword `xrefs` |
| `pe/fsmmap.py` | Read the jump table of the connection state machine: states from 10, index at `0x14644EAB4`, offsets at `0x14644EA94` | Rewrite if needed |
| `pe/gamesec.py` | Listed the configuration keys read near each use of `game-security` (`0x1484CB2F0`) | Zword `xrefs`, then `decompile` |
| `type/dump-type-table.py` | Printed the message type table at `0x14860AFD8` | `everfall-re messages` |
| `eac/eac.py` | Read the anti-cheat's `Settings.json` and listed its logs, from disk only | `research/docs/EAC.md` |
| `ops/_fetch_cms.py` | Downloaded the public channel, news and tiles JSON that the client asks for | Rewrite if needed, before the official service closes |

Deleted from `scripts/` on 2026-12-23; old code: `git show f52f29d1:scripts/<path>`.

| Path | What it did | Use today |
| --- | --- | --- |
| `export/export-channel-fixture.py` | Wrote the channel document as a parity fixture for the removed `azoth-region` crate | A Rust test that renders from the gateway's `channel-azoth.json` and `worlds.json` |
| `export/export-ladder-fixtures.py` | Wrote greetings, self-identification and LevelInfoChanged bytes for the removed `azoth-wire` crate | `research/findings/2026-10-25-0x663-levelinfo-layout.md`; read the bytes from `research/fixtures/replay/messages-redacted.txt` in a Rust test |
| `export/export-spawn-template.py` | Cut the 46,393 B spawn record from block `0x25`, checked against `0x2a` | `research/findings/2026-12-19-spawn-baseline-extents-and-remote-actor-partial.md` |
| `measure/wire-parity.py` | Ran Python and the removed Rust crate over one fixture; the only allowed difference was a redundant channel byte | `server/crates/everfall-wire/tests` over `research/fixtures/wire/` |
| `measure/ack-coverage.py` | Printed the last acked datagram and bitmap coverage | `measure/ack-window.py` |
| `wire/decode-ch0.py` | Dumped the client's chunked channel-0 records (the 1115 B V3 re-registration) | A decoder over `everfall-wire`'s carrier records |
| `wire/decode-ch1-635.py` | Decoded the local player's channel-1 stream, wire `0x635` | `measure/alc-position.py`; `everfall-wire` in Rust |
| `session/trace-session.py` | Printed one DTLS session's datagrams as a timeline | `session/watch-session.py` |
| `session/run-instrumented-attempt.py` | Restarted the game and attached `frida-record1-chain.py` early (1.400) | `efm probe` |
| `patch/patch-actor-guard.py` | NOPed the branch at `0x1417182D5`; no actor was built | Refuted: `research/atlas/levers.md`, the `[obj+0x18]` trace-level row |
| `test/e2e-entry-stub.py`, `_server_gate.py` | `ef.py test e2e entry`: tested nothing once `server/` existed | `cargo test` in `server/` |
| `session/fix-test-escapes.py`, `toolchain/_fix_roots.py`, `toolchain/_reorg_layout.py` | One-shot repairs after a heredoc and after moving `scripts/` into folders | Nothing |
| `toolchain/rust_openssl_env.py` | Kept GNU rustc, gcc and OpenSSL on one MinGW tree; mixing two fails to link (`_gnu_exception_handler`) | The MSVC toolchain |

Deleted on 2026-12-23 because nothing imported or called them. The code is in git:
`git show 08083967:<path>`. The two memory patches of that day are in
`docs/archive/1.400/PATCHES.md`.

| Path | What it did | What it measured, or what to use today |
| --- | --- | --- |
| `reverse/tools/pe/findwrites.py` | Looked for writes to `+0xE0` | Zword `search_instructions` |
| `reverse/tools/pe/ripxref.py` | Scanned for rip-relative references | Zword `xrefs` |
| `reverse/tools/pe/log.py` | Read an existing `Game.log` | `efm snapshot` keeps the log of a run |
| `reverse/tools/pe/memory.py` | Only refused to read live memory, because Easy Anti-Cheat treats reads like writes | Probes through `efm probe` |
| `reverse/tools/wire/validate.py` | Checked that the tools compiled and the install was present | The tests and `ef.py doctor` |
| `reverse/tools/corpus/disk.py` | Listed the install files and PAK indexes | No replacement |
| `scripts/gui/post-input.py` | Posted `WM_KEYDOWN` and `WM_CHAR` | The game ignores posted keys (`research/docs/LESSONS.md`), but an open text field accepts `WM_CHAR` (`run-20261223-efm-live`); `efm key`, `efm text` |
| `scripts/measure/ack-audit.py` | Compared acknowledged ranges with retransmissions | 2026-10-14: with `ack_first` pinned, the range passed 32768 at 08:42:44 and the first retransmission came at 08:42:45. In 10 minutes, 140,174 channel-0 records carried 660 distinct sequences |
| `scripts/measure/measure-run.py` | Split connection warnings into during and after the replay | Result in `research/atlas/client-functions.json` |
| `scripts/session/night-run.py` | Ran A/B sessions unattended with the Python world | An empty error log does not prove that the client used a message |
| `scripts/session/try-world-shape.py` | Changed the world list reply while the client was open | The client reads `getlogininfo` only at login, so a later change does not redraw the panel |
| `scripts/wire/world-inject.py` | Wrote `inject.hex` for the Python world | No replacement |

Deleted on 2026-12-23 because Zword answers the same questions. The code is in git:
`git show 87834c28:<path>`.

| Path | Use today |
| --- | --- |
| `reverse/tools/pe/bytepat.py` | Zword `search_bytes`. It finds the DTLS site `0x145dcf9ed` and only that one |
| `reverse/tools/pe/callers.py` | Zword `callers` |
| `reverse/tools/pe/find-rip-lea.py`, `pe/xrefmap.py` | Zword `xrefs` and `find_string` |
| `reverse/tools/pe/xref-data.py` | Zword `xrefs` for code and function pointers, `search_bytes` for pointers to strings |
| `reverse/tools/pe/find-disp-writes.py` | Zword `search_instructions`. The script needed capstone, which is not installed. Not compared |
| `reverse/tools/pe/analyze.py` | Zword. Its full Ghidra analysis never finished (`research/docs/PAK-FORMAT.md`) |

**Measured on the 1.460 client (`30fe6461…`).** 300 random targets, 150 strings and 150
functions, compared with a byte scan of the whole executable:

| Reference | In the scan | Found by Zword |
| --- | --- | --- |
| `lea` in code to a string or function | 253 | 253 with `xrefs` |
| `call` or `jmp` to a function | 307 | 307 with `xrefs` |
| Pointer in data to a function | 75 | 75 with `xrefs` |
| Pointer in data to a string | 24 | 0 with `xrefs`, 24 with `search_bytes` |

`xrefs` took 76 ms per target. It also listed 16 references that the scan did not look for;
they were not checked.

Deleted on 2026-12-24. The code is in git: `git show 43a64fc9:<path>`.

| Path | Use today |
| --- | --- |
| `reverse/tools/pe/strings.py` | Zword `find_string`. On 1.460 it finds the 56 URLs, the 2 certificates and the 44 imported DLL names that the script listed. It finds the names as text: it does not read the import table |
| `reverse/tools/type/namer.py` | Zword `find_string`, which names the functions that use a string. Not compared: the script reads a Ghidra corpus that does not exist for 1.460 |

Deleted on 2026-12-24 with the Ghidra driver, now `reverse/everfall-ghidra`. The code is in
git: `git show 0e60d429:<path>`.

| Path | Use today |
| --- | --- |
| `reverse/tools/corpus/decomp.py` | `everfall-ghidra decompile`, `serve` and `stop`. Two functions, of 251 and 20,404 bytes, gave the same bytes as the script |
| `reverse/tools/corpus/corpus.py` | `everfall-ghidra corpus`. Tried with `--limit 40`, not with every function |
| `reverse/tools/corpus/campaign.py` | `everfall-ghidra campaign`. The script paired results by order, so a range without a function shifted the ones after it; the new one pairs them by range |
| `reverse/tools/pe/peutil.py` | `everfall-re pe` |
| `scripts/re/corpus-fn.py`, `corpus-contains.py` | Zword `decompile` and `function_at`. Not compared: the scripts read a Ghidra corpus that does not exist for 1.460 |
| `scripts/re/find-codec-facet.py`, `map-descriptors.py` | No replacement. Their method is in `research/atlas/presence-codecs.json` |

Deleted on 2026-12-24 with the PAK readers, now `reverse/everfall-pak`. Build with
`cargo build --release` there. The code is in git: `git show a1e1e28e:<path>`.

| Path under `reverse/tools/` | `everfall-pak` command |
| --- | --- |
| `pak/pakread.py`, `pak/pakindex.py`, `pak/pakwrite.py` | `pak-read`, `pak-index`, `pakwrite` |
| `pak/datasheet.py`, `pak/dds.py`, `pak/luac.py` | `datasheet`, `dds`, `luac` |
| `pak/uicanvas.py`, `pak/uiassets.py`, `pak/lyshine.py` | `uicanvas`, `uiassets`, `lyshine` |
| `pak/input-contract.py` | `input-contract` |
| `vendor/ooz/` | `src/kraken.rs`, a Rust port under the same licence, GPL v3 or later |

2,000 entries spread over 121 PAKs decoded with the right CRC-32, and 164 of 164 canvases came
back byte for byte. 101,700 damaged copies of 339 real Kraken entries caused no panic.
