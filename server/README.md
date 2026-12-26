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
The [concept cards](../research/atlas/ontology/concepts/) describe the wire fields.
Only the first 64 bits of the actor ID are compared. Binding a live session
to a unique server-owned identity and replicating the decision are still open.

## How others see a player move

The client never sends where its player is. It sends its keys and its camera 20 times per second
(`0x635`), and the server works out the rest:

| Question | Where | How |
| --- | --- | --- |
| What are they doing? | `everfall-world/src/animation.rs` | Follows the keys to the same animation the player's own client plays: `motion`, `arms` and `stance` hold the measured sequences and times |
| Where are they? | `everfall-world/src/body.rs`, `body/view.rs` | Moves the feet with the camera, and only while the keys move the player |
| How high are they? | `body.rs`, `everfall-worldd/src/terrain.rs` | The ground from the game's own height files, plus what the camera shows above it (a crate, a stair) |
| How high is a jump? | `body/leap.rs` | A measured arc, because the camera follows a jump too late |
| Can they dodge? | `everfall-world/src/stamina.rs` | Counts stamina, because a refused dodge sends the same keys |
| Is it allowed? | `everfall-sim/src/movement.rs` | Checks the speed and jumps in place; a player who breaks it too often is stopped, then disconnected |
| Who sees it? | `everfall-worldd/src/sessions/remote.rs` | A step goes to those in sight as it arrives, at most one per 20 ms; the tick decides who is in sight |

Measured in `run-20261224-input-timeline` and `run-20261224-jump-dodge`. Nothing checks the height yet, so a
client that lies about its camera can look higher than it is.

## Prerequisites

1. **Pinned toolchain** — `rust-toolchain.toml` pins `1.100.1` for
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
stock; movement was client-side at A1 (F3 below adds server-side validation);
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
open limitation. `world_tick` now validates and logs movement per peer (F3)
but still has no gameplay. The client is the private DTLS-patched copy, not
stock; after a forced `Stop-Process` kill, worldd kept resending in-flight
records without `Closed`/fatal until stopped (no clean `close_notify`).

## Movement authority, 2026-12-19 (F3)

F3 is four commits: `537e4146` ports the measured policy into
`everfall-sim::movement` (`MovementValidator`: 12 u/s sustained speed, 50 u
teleport step, 500 ms window; `DesyncTracker`: 2 u error floor plus prediction
lead, 5 sustained samples; `LoadGate`; `CorrectionPolicy`: freeze at 5
violations, disconnect at 20, resume after 3 plausible claims); `d54373e5`
tracks `PeerMovement` per peer in `everfall-world` and drains one claim per
datagram in `world_tick` (bounded monotonic FIFO, no pacing/journal change);
`c3322f4c` pauses the record-1 state-stream pump on FREEZE and resumes on
recovery without breaking an in-flight burst, and seeds movement from the
spawn's `spawn_position_wire()` accessor; `bdfa0993` adds the opt-in
`EVERFALL_MOVEMENT_FORCE_FILE` lever (off when unset/blank, contents either a
global `x,y` in wire-frame coordinates or a peer-scoped `<SocketAddr> x,y` such
as `127.0.0.1:27001 9400.5,2700.25`; re-read every world tick; clearing/deleting
the file, or changing the selector, releases only the peers that were forced and
restores their previous positions). Logs:
`movement-ready`, `movement-live`, `movement-held`, `movement-desync`,
`movement-decision` (`hold`/`freeze`/`disconnect`/`accept`),
`movement-forced`, `movement-force-released`, `movement-simulation-summary`,
`movement-disconnect`; `world tick summary` still reports tick timing.

Live F3d evidence (`.azoth/logs/runs/run-20261219-f3d-authority/`; binary
SHA-256 `D9EDCE1A23D9A0A92814931FAC459E8B03CA03D122BC25A08CEE254BB46D315D`,
`worldd.err` 0 B, private DTLS-patched copy `97f17df3...`, not stock; clean
environment, EAC Stopped): healthy W 4.5 s control moved 22.9939 u from
`(9341.4336,2790.1025)` to `(9351.5010,2769.4297)` with
`samples=1001 adopted=1001 held=0 violations=0 stream_flowing=true` and 0
held/desync decisions. Force file `9400.5,2700.25` produced `movement-held ...
84.775 u ... violations=1`, `movement-desync error_u=84.775 threshold_u=2.000
streak=5`, `movement-decision action=freeze ... violations=5
stream_flowing=false`, then on release `restore_position=(9351.501,2769.430)`
and `accept ... recovered after 3 plausible claims` (`held=12 violations=12
stream_flowing=true`). Record-1 stopped for 0.514 s (last chunk 22:50:53.277,
next first chunk 22:50:53.791; zero 1114/635 B chunks in the frozen window, ≈2
bursts not delivered) while the 25 B heartbeat and 17 B keepalive kept leaving;
no `Disconnect` (12 < 20), no `fatal`/`panic`/`Closed`; 13 bursts after
recovery. The W 1.5 s after recovery moved only ~0.065 u because the character
was stuck against the plank (“Carga excesiva”). Workspace tests 330 pass,
clippy/fmt clean, `test-build-trial.ps1` PASS.

Honest limits of F3d: no stock client; single peer (the live two-client trial is
below); no world or other-entity replication; `world_tick` validates and logs
movement but has no gameplay yet; Windows timer granularity still makes
`schedule_overruns` ≈ ticks; the known `0 [WARNING] Slice:` false negative in
`private-run.py` remains.

## Two live clients, 2026-12-20 (`everfall-worldd`)

`.azoth/logs/runs/run-20261220-two-client/` (logs 2026-12-19T23:xxZ, local
2026-12-20) ran `everfall-worldd.exe` SHA-256
`DD2FA7B6E4F6E1A69A26957ACCBE5A381D291488542844C33401C055B5A9A621` (F4
`58244f3a`: peer-scoped force selector and character_id in the registration
log), seed `Accepted`, 70-record ladder, `worldd.err` 0 B. Client 1 (pid/hwnd
4616/0x1270ce0) connected as `(peer 127.0.0.1:27000)` at 23:12:49.259Z; client 2
(pid/hwnd 29340/0x710a20) ran `private-run.py --instance 2 --settle 60
--render-timeout 20` (`scripts/session/run-second-client.py` failed with
`ModuleNotFoundError: No module named 'winwindow'` during that run; fixed in
`0e29b945`, which adds `scripts/gui` to its import path) and connected
as `(peer 127.0.0.1:27001)` at 23:16:35.718Z. Both logged `registration
answered: character_id=11111111-1111-1111-1111-111111111111` (same gateway
UUID) and render world/HUD (`shot-client1`, `shot-client2-now`). `Game.log`
is shared/locked by client 1; `worldd.log` with `(peer …)` suffixes is the
authority. `private-run.py` still reports `0 [WARNING] Slice:` (false negative).

- **Independent input:** W 4.5 s with only client 1 foreground gave peer 27000
  109/110 moving samples, `(9341.4336,2790.1025)` → `(9351.5010,2769.4297)`
  (22.9939 u), while peer 27001 had 0/110 moving samples. W 4.5 s with only
  client 2 reversed the result: peer 27001 109/110 on the same route (22.9939 u),
  peer 27000 0/110. `movement-ready`/`movement-live` appeared per peer at
  different times.
- **FREEZE isolation:** selector `127.0.0.1:27001 9400.5,2700.25` written
  23:19:38.714Z and emptied 23:19:39.328Z (615 ms). Only peer 27001 logged
  `movement-forced`, `movement-held … 84.775 u … violations=1`, `hold
  stream_flowing=true`, `movement-desync error_u=84.775 … streak=5`, `freeze
  reason=5 stream_flowing=false` 23:19:38.971Z, `force-released
  restore_position=(9351.501,2769.430)` 23:19:39.344Z, `accept reason=first
  sample`, and `accept reason=recovered after 3 plausible claims; stream
  resumed stream_flowing=true` 23:19:39.485Z (summary `held=12 violations=12`).
  Peer 27000 had 0 held/desync/freeze lines and kept receiving 8 chunks
  (7×1114 + 635) during peer 27001's frozen window. Peer 27001's in-flight burst
  ended 23:19:39.048, then ~450 ms with no 1114/635 B chunks, then resumed at
  23:19:39.498 with 42×1114 + 7×635 in 1.75 s. Heartbeat 25 B and keepalive 17 B
  continued ~1/s for both peers. 0 `movement-disconnect`/fatal/panic/`Closed`/
  rep error/NOT PARSED/ladder error in the main trial and symmetry.
- **Symmetry:** selector `127.0.0.1:27000 9400.5,2700.25` (608 ms) forced/held
  23:20:20.833Z, froze 23:20:21.033Z, released 23:20:21.433Z, recovered
  23:20:21.534Z, only on peer 27000; peer 27001 stayed healthy.
- **Cumulative violations (policy):** in an optional extra, changing the
  selector directly without emptying the file after peer 27001 had 12 violations
  and recovered accumulated the counter (13 → `held violations=13`, later
  `freeze reason=13`, and at 20 `movement-disconnect`); the same happened to
  peer 27000, and both clients showed disconnect. `violations` is cumulative per
  simulator session and `CorrectionPolicy` reads it (matches `movement.py`); it
  does not reset after recovery. To re-provoke a peer without Disconnect, restart
  the session, use a peer with fewer than 5/20 cumulative violations, or change
  the policy later. The main trial and symmetry were already complete and clean.
- **Limits:** both clients share the same gateway character_id (the client sends
  no `X-Azoth-Instance`); they do not see each other as remote bodies (no
  world/entity replication; `remoteplayer.dynamicslice` blocked in 1.460);
  private DTLS-patched copy, not stock; `run-second-client.py` import fixed in `0e29b945`;
  `Game.log` shared. See [state application](../research/docs/state-application.md)
  and the [private-client runbook](../research/docs/PRIVATE-CLIENT-RUNBOOK.md).

## Per-peer world state and actor identities, 2026-12-20 (F5)

F5a `b5540d62` adds `PeerId`, `PeerView` and `WorldState` to
`everfall-sim::world_state` and `PeerMovement::view` in `everfall-world`;
`Sessions` updates a view per peer on connect, drain and remove and logs
`world-state: peers=N frozen=M` every ~10 s. No wire message or pacing changed
(tests 340).

F5c `934810e3` adds `EVERFALL_PEER_ACTORS`: comma-separated 32-hex actor GUIDs
(no dashes, no `0x`), 1..16 entries, unique, ASCII hex only. Unset or blank
falls back to the CLI actor; when defined and non-blank its complete list
replaces the CLI actor (a CLI actor is still validated if present); a non-Unicode
environment value fails closed. Parse/config errors start with
`EVERFALL_PEER_ACTORS ...`. `main::build_actor_ladders` builds a ladder per
actor; `Sessions::connect` assigns actors in connection order (cycling modulo
the list length) and takes that actor's journal, ladder and seed; the server logs
`session actor=<hex> (peer ...)` and emits `0xa4`, `0x18a6`, spawn
`actor_id` and `0x5b2` per actor. The strict-hex parse retouch is included in
`934810e3`. Workspace 344 tests pass, clippy/fmt clean; binary SHA-256
`C321F0D19E05A220E09D91B922DAA67C5535EBE240E30CC26B318E25F8B0F246` (after the
retouch).

Evidence: `.azoth/logs/runs/run-20261220-actor-guid/` (single client, actor
`00112233445566778899aabbccddeeff` -> `Player Actor:
00112233445566778899AABBCCDDEEFF`, 0 old GUID, new GUID in `0x635`, W 22.9939 u,
`adopted=1401 held=0 violations=0`, `0x5b2` Accepted six IDs, journal open, 0
state/unmarshal errors: the client adopts the server GUID). Two actors:
`.azoth/logs/runs/run-20261220-two-actors-b/` with
`EVERFALL_PEER_ACTORS=00112233445566778899aabbccddeeff,0a1b2c3d4e5f60718293a4b5c6d7e8f9`;
peer27000 actor A, peer27001 actor B; both InGame and rendered, `0x5b2` Accepted
(retained six IDs), `0x1098` answered; inbound `0x635` heads differ per peer
(tail8 A `00 11 22 33 44 55 66 77`, B `0a 1b 2c 3d 4e 5f 60 71`), 0
`ActorMismatch`. Independent W moved only the focused client's peer 22.9939 u;
peer-scoped FREEZE on peer27001 (616 ms) froze only that peer (~462 ms without
record-1 chunks; peer27000 got 12 chunks), recovered after release, 12<20.

Failed GUID warning: `ffeeddccbbaa99887766554433221100`
(`run-20261220-two-actors`, `attempt1`, `run-20261220-actor2-single`) left
the client 1.460 stalled after InGame in a black load (no `GDERenderManager
Init`, `Player Actor`, `0x5b2` or `0x635`), even as a single client; the
server was correct. Cause not isolated. Every observed working GUID has byte 8
(index 8) in the RFC variant-10 range `0x80..=0xbf`; the failed GUID has `0x77`
(and `ff` first / `00` last). Practical caution, not implemented validation:
use byte 8 in `0x80..=0xbf` and avoid `00` last; one-byte A/B test pending.
Limits: both clients still share the gateway `character_id`, do not see each
other as bodies, and run the private DTLS-patched copy (not stock); `Game.log`
is shared/locked by client 1 (`worldd.log` is the authority); in two-actors-b
the driver's automatic JUGAR click missed client 2 and a manual click with focus
worked.

## Remote actor replication, 2026-12-20

Remote observers now receive presence + state replication when a peer is inside
the 50-unit AOI: `ClientAddEntryMsg` (`0xa4`, actor GUID) first, record-90
`ReplicatedStateBundle` one 4 ms chunk gap later (same replication counter as
the local record-1 stream), record 90 only on accepted moves, and
`ClientRemoveEntryMsg` (`0xa8`, actor GUID) on leave/disconnect; a reconnect
re-registers with `0xa4`. The record-90 template remains the partial fixture
from `0x8a_T0x8_R.bin` with actor GUID and `worldPosAbs` substituted; the other
14 fragments are opaque.

Live two-client evidence (`.azoth/logs/runs/run-20261220-124242-multiplayer/`,
private 1.460 client `97f17df3...`, not stock): both peers reached InGame with
distinct actor GUIDs A/B, enter/move/leave events and `world-state: peers=2`;
B moved 16.531 u and A logged 66 remote move updates. Verified OpenSSL peers
received `0xa4` for the other actor + record 90 on enter, `0xa8` on close and
`0xa4` + record 90 on reconnect. **Remote visuals are still blocked:** the
1.460 client logs 26 `Slice: Couldn't get Transform component on the slice!`
warnings for `slices/remoteplayer.dynamicslice` at remote enter and renders no
remote body; screenshots show both local worlds only. Attempt 1 without `0xa4`
(`run-20261220-122336-multiplayer/`) sent record 90 alone and drew no body (its
post-join Game.log was not preserved, so no warning count is claimed).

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
parsed channel-1 `0x635` record. `EVERFALL_MOVEMENT_FORCE_FILE=<path>` enables
the off-by-default desync lever: `x,y` in wire coordinates applies globally, and
`<SocketAddr> x,y` (e.g. `127.0.0.1:27001 9400.5,2700.25`) scopes it to that
peer; it is re-read each tick, and empty/missing/blank or a selector change
releases only previously forced peers and restores their previous positions.
The ground heights come from `.azoth/terrain/`, or the folder in `EVERFALL_TERRAIN_DIR`; write them
once with `everfall-pak terrain export`. Without them others see a player at the height their camera
gives. Every per-peer log line ends with ` (peer <addr>)`.

## Temporary remote render shim (client-side, not server)

For a demo of visible remote bodies the private 1.460 client still needs a
two-field runtime shim (`*(u32*)(renderNode+0x40) |= 0x10`,
`*(u32*)(CCCharInstance+0xcf0) &= ~0x2000`; raw offsets, no promoted
semantics). `everfall-probe remote-render-shim`
auto-applies it once per remote, supports `--dry-run`, refuses a non-private
build or active EAC, prints JSONL/status and kills the client on teardown.
From the repo root with the private client in game:
`efm probe A -- reverse/everfall-probe/target/release/everfall-probe.exe remote-render-shim --min-remotes 12 --timeout 180`
(or `--dry-run`). This is not the real route: remoteplayer `GDE+0x20` listener
metadata (descriptor `+0x30`) is still missing and pose/nameplate/movement
remain open; see `research/docs/state-application.md` and
`.azoth/logs/runs/run-20261222-render-init-23/summary13.md`.

## Tests

```text
cd server
cargo test --workspace --offline --locked
cargo clippy --workspace --all-targets --offline --locked -- -D warnings
cargo fmt --check
```

On 2026-12-20 the workspace passed 344 tests, 0 failed; clippy, `cargo fmt
--check` and `test-build-trial.ps1` passed. `cargo clippy` and `cargo fmt --check` do not link; they run on any
machine with the pinned toolchain. `cargo test` links a Windows executable and
requires the Windows SDK above.

## Linker

`server/.cargo/config.toml` selects `linker = "rust-lld"`. `rust-lld.exe` ships
inside the pinned toolchain, so the link step is independent of `PATH` and does
not depend on which `link.exe` is found first.

With the Windows SDK installed, a fresh checkout runs all three commands in a
plain shell with no environment variables set.
