# Everfall server — build and test

`server/` is the Everfall Cargo workspace. `everfall-wire` encodes and decodes
named fields. `everfall-net` owns DTLS, links OpenSSL (see below), and builds
`everfall-netd`. `everfall-sim` holds state with no I/O. `everfall-world` holds
the dispatcher, the entry ladder, and the REP emitter.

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
(`everfall-netd <port> <32-hex GUID> <hex objective ids…>`) seeds its assigned
actor's initial tracked selection with the catalog ids (at most 8) before the
first periodic bundle, so the server sends trackedObjectives without waiting for
the client's 0x5b2; the snapshot of that entry is still the simulation's initial
choice. A later 0x5b2 still validates the actor and replaces the selection,
updating only the trackedObjectives member of subsequent periodic bundles. The
entry snapshot stays unchanged. `emit` still refuses count-based corrections.

Run F (`.azoth/logs/runs/run-20261219-journal-F/`, `everfall-netd` `E58DC7C4...E856B`)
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

## Trial builds

Run `./build-trial.ps1` from `server/` before a measured trial. Save its JSON
with the run. Only use the reported path after a successful exit and verify
the hash again at launch. A failed build may leave a previous executable on
disk. The script never starts it. `./test-build-trial.ps1` covers both cases.

## Tests

```text
cd server
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

`cargo clippy` and `cargo fmt --check` do not link; they run on any machine with
the pinned toolchain. `cargo test` links a Windows executable and requires the
Windows SDK above.

## Linker

`server/.cargo/config.toml` selects `linker = "rust-lld"`. `rust-lld.exe` ships
inside the pinned toolchain, so the link step is independent of `PATH` and does
not depend on which `link.exe` is found first.

With the Windows SDK installed, a fresh checkout runs all three commands in a
plain shell with no environment variables set.
