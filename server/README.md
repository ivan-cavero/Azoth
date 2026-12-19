# Everfall server — build and test

`server/` is the Everfall Cargo workspace, five crates. `everfall-wire` encodes
and decodes named fields. `everfall-net` owns DTLS/UDP transport only: its
socket read stays outside OpenSSL behind a FIFO inbox, each remote address has
its own DTLS session, it links OpenSSL (see below), and it does not depend on
`everfall-world`. `everfall-sim` holds state and the world clock with no I/O.
`everfall-world` holds the dispatcher, the entry ladder, `RepSession`, and the
REP emitter. `everfall-worldd` is the binary: config, log, corpus loading,
`Sessions` (one `RepSession` per peer), the fixed 20 ms `TickSchedule`, and the
main loop. A per-peer fatal SSL error retires only that peer
(`Milestone::Closed { peer, reason }`); Windows `ConnectionReset` on
`recv_from` is treated as no datagram.

## Who owns an inbound action?

`World::dispatch(actor, wire_id, body)` requires the actor assigned by the
server. Obtain it from the session before dispatch. The decoded
`local_actor_id_word0` is a consistency check. A mismatch returns
`ActorMismatch` before either player's state changes.

| Request | What the world may change |
| --- | --- |
| Tracked objectives | Keep known, distinct objectives within the simulation limit |
| Auto-pinning | Store flags within the simulation limit |
| Open UI screen | Record the reported screen |
| Equip item / unlock territory | Record the attempt only; grant nothing |

This is an Everfall rule tested in memory by
[`inbound_requests.rs`](crates/everfall-world/tests/inbound_requests.rs).
The [atlas](../research/atlas/meanings.md) describes the wire fields.
Only the first 64 bits of the actor ID are compared. Binding a live session
to a unique server-owned identity and replicating the decision are still open.

## Prerequisites

1. **Pinned toolchain** — `rust-toolchain.toml` pins `1.98.0` for
   `x86_64-pc-windows-msvc`, with `rustfmt` and `clippy`. rustup installs it on
   the first `cargo` call.
2. **Windows SDK** — an `x86_64-pc-windows-msvc` link needs the Windows API
   import libraries (`kernel32.lib`, `ntdll.lib`, `ucrt.lib`, `userenv.lib`,
   `ws2_32.lib`, `dbghelp.lib`). Install the Windows 10/11 SDK with its **Lib**
   component (Visual Studio "Desktop development with C++"). The CRT libraries
   (`msvcrt.lib`, `vcruntime.lib`) come from the MSVC toolset that `windows-msvc`
   already requires.
3. **OpenSSL development package** — required by `everfall-net` only. Install
   the 64-bit OpenSSL development package (e.g. `winget install
   ShiningLight.OpenSSL.Dev`); the crate links it instead of building OpenSSL
   from source. `server/.cargo/config.toml` points `openssl-sys` at it with
   `OPENSSL_DIR`, `OPENSSL_LIB_DIR` and `OPENSSL_INCLUDE_DIR`. If the package is
   installed elsewhere or at a different version, update those three paths.

## Evidence for replicated state

The periodic record still starts with captured values. Its typed payload measures
codec coverage. Only the simulation establishes authority: a trial session
(`everfall-worldd [port] <32-hex actor GUID> <objective ids...>`) seeds its
assigned actor's initial tracked selection with the catalog ids (at most 8)
before the first periodic bundle, so the server sends trackedObjectives without
waiting for the client's 0x5b2; the snapshot of that entry is still the
simulation's initial choice. A later 0x5b2 still validates the actor and replaces
the selection, updating only the trackedObjectives member of subsequent
periodic bundles. The entry snapshot stays unchanged. `emit` still refuses
count-based corrections.

Run F (`.azoth/logs/runs/run-20261219-journal-F/`, `everfall-netd` (now `everfall-worldd`) `E58DC7C4...E856B`)
used the real six-ID catalog from the captured `0x5b2`
(`research/fixtures/wire/wire-bodies.json` `wire_id` 1458). The launch seeded
six tracked objectives (`Accepted`); client `0x5b2` frames were accepted and the
periodic bundle last chunk was 635 B over 852 bursts. After a journal `Quitar`
click at 16:35:13, the server retained five IDs and 566 bursts ended at 627 B;
the private DTLS-patched client's journal card and HUD tracker showed the
6→5 change. This was **not** the stock client (launcher world patches applied),
the other five IDs were not individually mapped, and `Slice:` stayed 0 in the
log while the UI rendered. Stock application, unchanged/A-B repetitions and
per-ID mapping remain open. See the
[evidence and next test](../research/docs/state-application.md).

Run A1 (`.azoth/logs/runs/run-20261219-f1e-variants/`, `everfall-netd` (now `everfall-worldd`) `26D857C6...E445`,
args `9000 1a954abc4b3185bfbe37c3d8592618e0`, no catalog, `EVERFALL_INPUT_VERBOSE=1`)
rotated the four record-1 stream variants `0x98/0x9a/0x9c/0x9e` at 4 Hz with fresh seq. The
periodic last chunk went 584 B ×4 → 587 B after the client's empty `0x5b2` (`journal: ... retained=[]`).
With a clean foreground `New World` environment (BG3 closed, no XInput contamination), the client
reached the loaded 311 B `0x635` form (marker 91, samples 1) at rest and then moved under a clean
4.5 s W hold: moving 401–409 B (marker 101, samples 5, 94 verbose lines, 0 malformed), braking
351/341 B, and a net position change of 22.9939 u from `(9341.4336, 2790.1025)` to
`(9351.5010, 2769.4297)`, visible in screenshots. Limits: private DTLS-patched client copy, not
stock; movement is client-side and the server does not yet validate position authority;
`[WARNING] Slice:` stayed 0 in the log despite rendered UI; stock, independent A/B repetition,
per-ID mapping and direct stream/fragment application remain open.

## Live gate, 2026-12-19 (`everfall-worldd`)

`.azoth/logs/runs/run-20261219-worldd-gate/` (`worldd.log`, empty `worldd.err`,
`Game.log.snapshot`, `private-run.log`, `shot-worldd.png`) ran
`server/target/debug/everfall-worldd.exe`, SHA-256
`F8775660D754F24DED8362EDB1979AB49A92DB84C0E6A4AB445B3996A4865EC4`.
Server: banner `everfall-worldd listening on 127.0.0.1:9000 ...`; seed
`initial tracked objectives seeded by the server: Accepted`; 70-record ladder
rotating `0x98/0x9a/0x9c/0x9e`; `Connected (peer 127.0.0.1:27000)` ×1;
`registration answered` ×1; `ladder sent` 2370 (continuous stream, last chunk
635 B); journal `retained=[...]` with six IDs and `Accepted` with `retained=[]`;
0 `Closed`/`fatal`/`panic`/`rep error`/`NOT PARSED`/`ladder error`; `worldd.err`
0 bytes. Client: `Player Name: Mixed Nuts`, `Player Actor:
1A954ABC4B3185BFBE37C3D8592618E0`, `WaitingForPlayerSpawn -> InGame`,
`player spawn succeeds`, `[GDERenderManager] Init()`, 0
`StateReplication`/`Unmarshal`/`ValidationError`/`GetTypeIdForIndex`; one known
pre-spawn `RMIDispatch GridTracking...` ERROR; the screenshot shows the
rendered world and HUD. `private-run.py` still reports a false negative
(`0 [WARNING] Slice:`): that line does not appear in this build even when the
UI renders.

Honest limits: `world tick summary` at ticks 3000/6000/9000 reports
`overruns=0` (no tick duration >20 ms) and `schedule_overruns=3000/6000/9000`
because Windows timer granularity (~15.6 ms) starts almost every tick
microseconds late; `TickSchedule` has no logical drift, but OS granularity is an
open limitation. `world_tick` is still a skeleton (measures/logs only; gameplay
arrives with F3+). The client is the private DTLS-patched copy, not stock; after
a forced `Stop-Process` kill, worldd kept resending in-flight records without
`Closed`/fatal until stopped (no clean `close_notify`).

## Trial builds

Run `./build-trial.ps1` from `server/` before a measured trial; it builds
`everfall-worldd.exe` at `server/target/debug/everfall-worldd.exe`. Save its
JSON with the run. Only use the reported path after a successful exit and
verify the hash again at launch. A failed build may leave a previous executable
on disk. The script never starts it. `./test-build-trial.ps1` covers both cases
(PASS 2026-12-19).

## Running the trial binary

From `server/`: `cargo run -p everfall-worldd -- [port] <32-hex actor GUID>
<objective ids...>`, or run `target/debug/everfall-worldd.exe` with the same
arguments. The port is `argv[1]`, else `EVERFALL_NET_PORT`, else 9000; the
server always binds `127.0.0.1`. `EVERFALL_INPUT_VERBOSE=1` adds one line per
parsed channel-1 `0x635` record. Every per-peer log line ends with
` (peer <addr>)`.

## Tests

```text
cd server
cargo test --workspace --offline --locked
cargo clippy --workspace --all-targets --offline --locked -- -D warnings
cargo fmt --check
```

On 2026-12-19 the workspace passed 256 tests, 0 failed (including `everfall-net`
lib 8, handshake 4, `everfall-worldd` 23); clippy and `test-build-trial.ps1`
passed. `cargo clippy` and `cargo fmt --check` do not link; they run on any
machine with the pinned toolchain. `cargo test` links a Windows executable and
requires the Windows SDK above.

## Linker

`server/.cargo/config.toml` selects `linker = "rust-lld"`. `rust-lld.exe` ships
inside the pinned toolchain, so the link step is independent of `PATH` and does
not depend on which `link.exe` is found first.

With the Windows SDK installed, a fresh checkout runs all three commands in a
plain shell with no environment variables set.
