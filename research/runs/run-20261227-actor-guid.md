---
id: run-20261227-actor-guid
date: 2026-12-27
title: First-byte parity separates known good/bad actor GUIDs; server validates and generates even GUIDs
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: b73f302cd7691aaa6521a08f09fbe014ddf770985f9d459a057f5346c48662db
folder: .azoth/logs/runs/run-20261227-actor-guid
findings: []
---

## Question

Does one property of the actor GUID separate every known good GUID (local live-working and
retail captures) from both client-failing GUIDs, what differs in the whole decoded entry stream,
how does worldd pick actors today, and how do we make every admitted player enter with no actor
list configured?

## Setup

- New detached worktree `%USERPROFILE%\.local\share\opencode\worktree\b4c77a\actor-guid`
  at `da0a10af671763b22ab7bfeff9ff98ae8cdd1467` (origin/main base), own target.
  Server debug worldd binary SHA-256 B73F302C... only for the test run; no code edits outside the
  worktree. Worktree changes uncommitted.
- Unit/integration tests in `server/`; full workspace logs in
  `.azoth/logs/runs/run-20261227-actor-guid/` (`workspace-tests.log`, `clippy.log`, `fmt.log`).
  `cargo test --workspace`, `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`. No client, sim, gateway or service started.

## Result

### Measured GUID table and hypotheses

- Known good: 19 GUIDs (7 local/captured: 001122...eeff, 0a1b...f8f9, V1 0011223344557677..., V2
  ...ee0f, V3 ...7677...ee0f, V4 ...ee0a, captured local 1a954abc...18e0; plus 12 retail actors
  from `research/fixtures/wire/wire-fixtures.json`: 3c75..., e291..., e440..., fe77..., 5eea...,
  4c48..., c229..., 8451..., dcf7..., c0f6..., 9c5c..., 8e49...). All 19 have an even first byte
  (bit 0 of byte 0 = 0). Both known bad GUIDs (`1b2c3d4e5f60718293a4b5c6d7e8f90a` first byte 0x1b;
  `ffeeddccbbaa99887766554433221100` first byte 0xff) are odd.
- Only bit 0 of byte 0 separates all 19 good from both bad. Ruled out over the full set:
  - UUID version/variant bits: 1b2c has version 7 and variant 10 (byte6=0x71, byte8=0x93), same as
    good V1; retail roles vary across versions 2..15 and variants 00/01/10/11.
  - last byte: 1b2c ends 0x0a like good V4; old bad ends 00 while good captured/retail do not.
  - old byte-8 working range 0x80..0xbf: 1b2c byte8=0x93 is inside; old bad 0x77 is outside.
  - sign bits: 1b2c low (0x1b) like good 0a1b/0a1b...; old bad high (0xff) like good retail
    fe77/e440/dcf7/c0f6; both sides vary.
  - marker/framing bytes: good 0a1b and bad 1b2c contain neither 0x00 nor 0x01; good 0011 has 0x00.
  - truncated/hashed 32/64-bit collision: neither bad shares first/last 4 or 8 bytes with any good.
  - spawn 43-chunk shape/length: identical for both GUIDs (43 chunks, 42 x 1,100 plus 1 x 210,
    VLQ32(46407) 3 bytes, 46,407-byte body); only the 16-byte actor span differs.
  - varint/chunk limits: 0xa4 body fixed 16 bytes, frame/record lengths equal, all chunks <= 1,100.
- Whole entry stream built and decoded for good 0011...eeff and bad 1b2c...f90a in
  `server/crates/everfall-world/tests/post_registration.rs`
  (`good_and_bad_actor_streams_decode_to_the_same_fields_except_actor_identity`): same rungs,
  offsets, chunks and payload lengths; both 0xa4 cards decode only `actor_id`; 0x18a6 decodes equal
  except `local_actor_id_word0` (= little-endian first 8 actor bytes); 0x40a, 0x1be, 0x65c, 0x14f,
  0x663 and the first state bundle decode to equal fields; spawn baseline's 43 chunks and every
  decoded fragment equal except GDE metadata `actor_id` (and raw spawn bytes differ only in its
  16-byte span). `changing_actor_re_targets_only_actor_fields_and_matches_a_fresh_ladder` also
  proves retargeting equals a fresh ladder for the bad GUID.
- Cause is inferred from this measured property (not decompiled): the 1.460 client stalls at
  WaitingForPlayerSpawn when emitted actor GUID has an odd first byte; first-byte low bit is the
  only tested property shared by all known good and both bad values.

### Old trials: character/login swap check

- Not spoiled by shared character or swapped login: run-20261226-third-actor-guid r1 had A char
  1111... stall solo as 1b2c before B (char 0a3b...) entered; r2 reversed order had B (0a3b...)
  stall solo before A (1111...) entered. run-20261220-actor2-single was a single client black load
  with ffeed...; distinct characters and solo stall times hold.

### Actor selection before and after

- Before: `EVERFALL_PEER_ACTORS` (comma list, 1..=16 unique) and CLI actor; `efm services start`
  injects two defaults 001122...eeff,0a1b...f8f9 unless env/args set. Free listed actor chosen in
  rotation; when all N listed actors were live, connect reused `actors[start]` so N+1 shared a live
  actor. Empty list: session had `actor=None`/no journal, all peers used fallback captured ladder
  1a954...; max list 16.
- After: configured/CLI GUIDs must have even nonzero first byte; `EVERFALL_PEER_ACTORS entry N:`
  or CLI error names odd first byte (e.g. `first byte 0x1b is odd; the client loads only actor GUIDs
  with an even first byte (bit 0 clear)`). Free configured actors still preferred/reused after
  reconnect. No list, N+1, or any count beyond 16: generate fresh random 16-byte GUID via OpenSSL
  `everfall_net::random_bytes` with first byte even and nonzero, unique among configured, live and
  every generated GUID issued in the process; session gets its own journal and ladder
  (`with_actor_guid` updates 2 x 0xa4 and 0x18a6; spawn seals the actor). Unlimited by actor list
  (16 remains only env-list maximum).
- Tests added: known-good/bad parity/hypothesis table, explicit odd/zero configured errors, CLI
  odd error, generated even/unique/nonzero, 32 sessions no list and 16 configured + 8 generated
  unique, near peers list unique generated actors; decoded whole-stream test above.

### Verification

- `cargo test --workspace`: 656 passed, 0 failed (log saved).
- `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings`: clean.
- Files changed in worktree: everfall-world `src/ladder.rs` (`with_actor_guid`),
  `tests/post_registration.rs`; everfall-worldd `src/config.rs`, `src/sessions.rs`,
  `src/sessions/trial.rs`, `src/sessions/remote.rs`.

## Not tested

- No live client or service in this run. Smallest live test to run after: start worldd with
  `EVERFALL_PEER_ACTORS` unset or blank and two real clients A/B with distinct characters plus four
  simulated clients with their own characters (6 generated entries total, even first-byte unique
  GUIDs; all six must reach InGame/enter and A/B see them; confirm no duplicate GUID and no odd
  first byte in session log). Old bad control: on the new server a configured 1b2c is rejected at
  start with the clear message (expected); to confirm the client still stalls on it use one fresh
  real client with pre-fix binary da0a10af and 1b2c configured (at most two real clients total).
- The client's internal check of the first byte is not decompiled; testing a GUID identical to
  1b2c except first byte bit0 cleared (1a2c3d4e...) live would isolate that single bit.
