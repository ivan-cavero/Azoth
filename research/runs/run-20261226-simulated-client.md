---
id: run-20261226-simulated-client
date: 2026-12-26
title: Build one simulated player that uses the real DTLS and REP path
result: confirmed
build: 11796de052f2a263267a511f531dec57384e7f6f4cf7bc462f1161d1923e0efb
client: private-patched
server: 36f45f24dcf331b1576a2eb40681351ae873e5682ad5a58c87d27345e320e6e8
folder: .azoth/logs/runs/run-20261226-simulated-client
findings: []
---

## Question

Can one simulated player complete the real DTLS handshake, registration and world entry,
acknowledge reliable records, send 0x635 input at the measured 20 Hz rate, freeze without
reading or sending, resume and drain the queued datagrams, leave cleanly or go silent, and
reconnect, with counts at the end and automatic tests against a fresh local server?

This record includes the second FAIL review corrections and the freeze/wake measurement
against the server base and detached `origin/main`.

## Setup

Server base commit `530d1f9c` plus worktree changes (not committed). The detached
`origin/main` server used for the freeze comparison is `3cb2b981`
(`fix(replication): accept late ACKs of resent records without releasing other records`).
No game client, `efm`, network beyond loopback, or new dependency was used. Binaries:

- `server/target/debug/everfall-sim-client.exe` SHA-256
  `11796de052f2a263267a511f531dec57384e7f6f4cf7bc462f1161d1923e0efb`.
- `server/target/debug/everfall-worldd.exe` (base `530d1f9c`) SHA-256
  `36f45f24dcf331b1576a2eb40681351ae873e5682ad5a58c87d27345e320e6e8`.
- Detached `origin/main` `3cb2b981` `everfall-worldd.exe` SHA-256
  `2acbc703ea7655f7cc321a1c1c9fa4c1a7c6430b38e5ba1d680a75cd5feedd323`.

The front-matter `client:` is a schema value; no game client was started. The installed
private client is 1.460 `97f17df3...`.

Commands (PowerShell, from the worktree root):

```powershell
$env:EVERFALL_PEER_ACTORS = '00112233445566778899aabbccddeeff'
$env:EVERFALL_PUBLIC_CERT_FILE = 'C:\temp\worldd.pem'
server\target\debug\everfall-worldd.exe 9000
# another shell:
server\target\debug\everfall-sim-client.exe 127.0.0.1:9000 --cert C:\temp\worldd.pem --path walk --seconds 5 --leave clean
```

Options: `--path stand|walk`, `--seconds N`, `--leave clean|silence`, `--reconnect`,
`--freeze-ms N --freeze-delay-ms M` (both together). Both CLI and `DtlsClient` refuse
non-loopback addresses. `--cert` is the server's **public** certificate PEM (never a
private key), used as the explicit DTLS trust anchor.

## Result

### Point 1 - all simulated-only code lives in `everfall-sim-client` (done)

- `server/crates/everfall-net` and `server/crates/everfall-wire` are identical to HEAD
  (`git diff --stat -- server/crates/everfall-net server/crates/everfall-wire` is empty).
  The DTLS client (`src/client.rs` with `SslVerifyMode::PEER`, explicit cert store,
  loopback check, nonblocking reads and close_notify), the 0x635 and registration
  encoders (`src/encode.rs`), the opaque reference blocks, ACK builder and player all
  live in the new crate.
- `everfall-sim-client/Cargo.toml` depends only on `everfall-wire` and the existing
  workspace `openssl = "0.10"`. No production crate depends on it:
  `cargo tree -p everfall-worldd -e normal` (and `-p everfall-world`, `-p everfall-net`,
  `-p everfall-wire`) contains no `everfall-sim-client`. Normal
  `cargo tree -p everfall-worldd -e features` shows only `everfall-net feature "default"`.
- Narrow Blood boundary exception in `tools/everfall-checks/check_rust_boundaries.blood`:
  `everfall-sim-client` may depend on and use `openssl::`, and may read `std::env` in
  its `config.rs` (binary config); all other crates keep the old rules.
  `check_rust_boundaries_tests.blood` has a dedicated test for the exception.

### Point 2 - opaque reference bytes and local encoders (done)

- `encode.rs` labels the measured 29-byte frame reference block and 32-byte V3 prelude
  as opaque reference bytes from fixtures; their meaning is unknown and they are test
  use only, not a production contract. The 29-byte block and flag `0x34` come from
  `STREAM_1460_311` body `0x10..0x2e`; the prelude is the captured retry fixture's
  `flow.world-entry.registration-request.identity` bytes (marker `00 01 13` at offset 24).
- Tests round-trip both encoders through the public HEAD parsers and assert the exact
  measured bytes, flag and zero yaw/pitch.

### Point 3 - ACK only received envelopes, split for the server decoder (done)

- `ack.rs` uses a `BTreeSet` of pending received envelope numbers (bounded by u16 and
  drained on every 50 ms flush and on freeze resume). It sends only numbers actually
  received, never fills holes, and keeps received numbers when a range/bitmap would be
  too large or too wide.
- `drain_payloads()` splits into continuous ranges (`0x40`, at most 4096 numbers because
  the server requires `span < 4096`) and bitmaps (`0x80|n`, at most 127 bytes / 1016
  relative positions); the player sends one datagram per payload via `ack_datagram`.
- Tests decode every payload with the server's `everfall_wire::acknowledged_envelopes`:
  `{10, 3000}` -> two datagrams, exact union; `0..=4097` -> two ranges, exact union;
  sparse set wider than 1016 -> several payloads, exact union; wrap across `0xfff0..=0x0010`;
  wrap with gap does not add the missing number; a gap wider than a bitmap keeps every
  number; duplicates/reorder ack once.

### Point 4 - registration and entry validation (done)

- `EntryProgress` only counts a `0x03` after `FlowWorldEntryRungRegistration::decode`
  succeeds with the 32-byte unresolved block and a non-empty `[RETAIL].Javelin.`
  server version. Unit test covers valid answer plus empty, short, refused and
  empty-version bodies; they do not register or enter.
- Entry also requires the complete coherent ordered 48-fragment spawn bundle. Fixed
  fragments must match their measured extents (and known codecs decode); variable
  paperdoll (3183) and backpack (key 61, type 1755) decode through their codecs; trailing
  bytes fail. Duplicate registration/spawn keeps the first entry time.
- Unit tests include wrong record id, truncated body, moved prologue and non-spawn 0x08.
- Chunk reassembly is keyed by each message's starting sequence, so several messages can
  be open at once; chunk 0 of another message cannot hijack an incomplete one, orphans
  attach when their starter arrives, duplicates keep the first chunk, and u16 wrap works.
  Session handling counts but does not re-deliver repeated reliable records.

### Point 5 - tests run the worldd built by this build; changed outfit/backpack (done)

- `tests/player.rs` derives worldd from the running test executable by walking ancestors
  to the `debug`/`release` profile directory and joining `everfall-worldd{EXE_SUFFIX}`;
  no fixed `target` path or stale binary. The fresh-target run below built and used
  `...\sim-client-fresh-target-final\debug\everfall-worldd.exe` (present, 3,267,072 bytes).
- `entry_accepts_a_different_outfit_and_backpack_length` starts worldd with a temporary
  `EVERFALL_WARDROBE_DIR` and `EVERFALL_ITEMS_FILE` (`head -`, `bag TestBagItem x2`,
  one item row), requires entry and asserts the received spawn body, paperdoll and
  backpack lengths all differ from the captured fixture; server log shows the item worn,
  no malformed or NOT PARSED.
- Stale docs fixed: walk direction now says +Y (matches zero angles and test), and the
  certificate is documented as the server's public PEM trust anchor, not a private key.
- Integration tests also cover: enter/walk/leave/reconnect; two concrete actors seeing
  each other; silence auto-close and reconnect; missing/wrong trust failure and
  non-loopback refusal (in sim-client tests).

### Point 6 - freeze/wake reporting and 2.5 s two-player test (done)

- `RunConfig.freeze` (`FreezeOptions { duration, delay }`) / CLI `--freeze-ms` +
  `--freeze-delay-ms`. One-shot: arms `delay` after the first remote enter (`0xa4`) or
  leave (`0xa8`), sleeps `duration` without reading or sending anything, then drains the
  queued application datagrams with zero-wait reads (no discard), processes them, flushes
  ACKs, resets input/ACK deadlines and continues. After resume it reports:
  datagrams waiting, distinct reliable messages, repeated reliable copies, repeated
  copies carrying remote create/remove, ordered distinct presence events (enter/leave
  with actor GUID), distinct 0x08 state bundles waiting, and time to drain.
- Integration `freeze_drain_after_leave_and_return_recovers_and_prints_counts` runs A
  with the 2.5 s freeze after 1 s (5 s session) and B entering/leaving/reconnecting
  meanwhile. It checks only must-hold facts: A recovers and leaves cleanly, B returns as
  the same actor, final remote presence is empty, the drain order ends with B leave and
  contains B enter, server has 3 registrations, 3 close_notify, `reliable stalled` 0,
  no `NOT PARSED`/`malformed=1`, and at least one resend; it prints all freeze counts and
  the presence order. Last local test print:
  `datagrams_waiting=74 distinct_reliable_messages=45 repeated_reliable_copies=28
  repeated_presence_copies=1 state_bundles_waiting=17 time_to_drain_ms=0.675`,
  `presence_order = [Enter(0011...), Leave(0011...)]`.

#### Freeze counts against the two servers

Same CLI two-player sequence against each worldd: A `--path stand --seconds 5 --leave
clean --freeze-ms 2500 --freeze-delay-ms 1000`; B `--path stand --seconds 0.6 --leave
clean --reconnect`; both exit 0. Full output is in
`.azoth/logs/runs/run-20261226-simulated-client/freeze-measure.txt` and per-server logs
there.

| Measure | Base `530d1f9c` worldd | Detached `origin/main` `3cb2b981` worldd |
| --- | --- | --- |
| datagrams waiting | 75 | 75 |
| distinct reliable messages | 45 | 45 |
| repeated reliable copies | 29 | 29 |
| repeated copies of 0xa4/0xa8 | 1 | 1 |
| state bundles (0x08) waiting | 17 | 17 |
| time to drain | 0.693 ms | 0.819 ms |
| presence order in drain | enter 0a1b..., leave 0a1b... | enter 0a1b..., leave 0a1b... |
| A resends seen / enter time | 81 / 0.496 s | 36 / 0.493 s |
| server resent lines | 267 | 220 |
| server checks | 3 reg, 3 close, 0 stalled, 0 malformed, stderr 0 | 3 reg, 3 close, 0 stalled, 0 malformed, stderr 0 |

Both servers queue the same counts for the 2.5 s freeze and recover with no reliable
stall; the `origin/main` late-ACK change reduces the repeated resend lines seen by the
client from 81 to 36.

### Test results (exact)

- `cargo fmt --check`: exit 0.
- `cargo clippy -j 4 --workspace --all-targets -- -D warnings`: exit 0.
- Fresh target: `Remove-Item <fresh>; $env:CARGO_TARGET_DIR='<fresh>';
  cargo test -j 4 --workspace` where `<fresh>` =
  `%LOCALAPPDATA%\Temp\opencode\sim-client-fresh-target-final`:
  **552 passed, 0 failed** across 39 test binaries; full log saved in
  `.azoth/logs/runs/run-20261226-simulated-client/fresh-workspace-test.log`.
  This includes 16 sim-client unit tests and 6 sim-client worldd integration tests
  (12.71 s).
- `cargo tree -p everfall-worldd -e normal` (and world/net/wire): no
  `everfall-sim-client`.
- `tools\blood.ps1 records check`: ok.
- `tools\blood.ps1 checks all`: all ok (docs 58/60, paths, builds 13 records,
  atlas 131 concepts, ports, rust-boundaries 8 crates 6/6 opaque sites, index-atlas);
  `records record 2026-12-27` exit 0.

### Differences from a real client / remaining limits

- No gateway HTTP, queue or ticket; direct game port; generated session UUID, default
  character, world `00000000-0000-4000-8000-000000000001`.
  - 2026-12-27 note: the simulator's default V3 world is now world 002 (the captured real 1.460
    client's value); `--world UUID` selects another world, and the world 001 above records the
    first version and was not rewritten.
- DTLS uses explicit public-certificate trust (`SslVerifyMode::PEER`), not real client
  pinning; connect request is one record; V3 registration is one plaintext record with
  the opaque 32-byte prelude, not the 3-chunk LZ4 request.
- 0x635 uses measured head fields and the opaque 29-byte reference block, 5-frame delta
  history, Forward/stand actions, zero yaw/pitch, camera height 87.5, path +Y; unnamed
  real client fields vary.
- No 0x1098 time sync, 0x5b2 objectives, inventory or UI traffic; reconnect restarts at
  spawn. Freeze is a deliberate local pause (socket queue), not a simulated network loss;
  measurements are with two players on loopback only.
## Not tested

- A real stock/private client seeing this simulated player, screenshots, packet
  loss/network impairment, crashed process, long soak, >2 players, or gateway.
- Terrain/wardrobe/animation assets from `.azoth/` were absent in the worktree (tests
  with changed wardrobe use a temporary wardrobe).

## Files changed

- `server/Cargo.toml`, `server/Cargo.lock` (workspace member + openssl dependency)
- `server/crates/everfall-sim-client/{Cargo.toml,src/{lib,config,client,encode,ack,player,main}.rs,tests/player.rs}`
- `tools/everfall-checks/check_rust_boundaries.blood`, `check_rust_boundaries_tests.blood`
- `research/runs/run-20261226-simulated-client.md`, `research/pending/simulated-clients.md`,
  `research/progress/systems/{transport,scale-soak}.json`, `research/progress/history.jsonl`
- Local logs: `.azoth/logs/runs/run-20261226-simulated-client/` (`fresh-workspace-test.log`,
  `freeze-measure.txt`, `base-freeze-*`, `origin-freeze-*`, untracked).

### Failures and corrections

- Second FAIL review: `everfall-net`/`everfall-wire` had worktree edits; reverted both to
  HEAD and moved all simulated code into `everfall-sim-client`. Earlier test-util
  `everfall-net` client and moved wire encoders were replaced by local `client.rs` and
  `encode.rs`.
- ACK builder could exceed server decoder limits; rewritten to split ranges/bitmaps across
  payloads/datagrams and verified with the server decoder.
- Entry previously counted any 0x03; now requires a decoded successful answer, with
  empty/short/refused tests.
- Chunk assembler previously had one active message; rewritten keyed by starting sequence
  with interleaved/orphan tests.
- Freeze test initially saw wrong presence order because duplicate reliable records were
  delivered twice; duplicates are now counted but not re-delivered.
- Fresh-target integration test proves worldd is derived from the test executable, not a
  stale fixed path.