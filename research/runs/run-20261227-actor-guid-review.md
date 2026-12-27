---
id: run-20261227-actor-guid-review
date: 2026-12-27
title: Actor GUID review follow-up: bounded uniqueness, 38 remote slots, refusal, session limit
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 75c689ea40bfdf067c7dcb679d764fff8a38faa988a18c9a090b86183ff75ca5
folder: .azoth/logs/runs/run-20261227-actor-guid-review
findings: []
---

## Question

Apply the reviewer follow-up to the actor-guid fix: bound generated-actor uniqueness without an
unbounded issued set; make the 38 remote-actor slots count only real sends, give a freed slot to a
waiting actor, remove nothing for a never-shown actor and log full once; contain random-generator
failure to one refused connection with a log line; add a configurable session limit; cover all
with tests.

## Setup

- Worktree `%USERPROFILE%\.local\share\opencode\worktree\b4c77a\actor-guid`, base
  `da0a10af671763b22ab7bfeff9ff98ae8cdd1467`, uncommitted. No client, agent, sim or live service
  started in this run (logs under `.azoth/logs/runs/run-20261227-actor-guid-review/`).
- Debug worldd built for the test run SHA-256 75c689ea40bfdf067c7dcb679d764fff8a38faa988a18c9a090b86183ff75ca5.
- `cargo test --workspace`, `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`.

## Result

- Bounded uniqueness: removed `Sessions.generated_actors` (the per-process endless BTreeSet).
  Generated actors are checked against configured actors, live actors, every observer's
  `remote_views` and each RepSession's `shown_remote_actors()`. With 127 random bits a repeat of
  a long-gone GUID is negligible; test generated actor reconnect before refresh avoids the actor
  observers still show.
- Remote slots (90..=127 = 38, `REMOTE_ACTOR_LIMIT`): worldd caps `remote_views` at 38, does not
  count/log a waiting actor as entered, logs one line `remote-actor full shown=38 waiting=1` while
  overflow persists, and fills a freed slot in the same refresh (leave then enter). A waiting actor
  that leaves unseen logs no leave/enter and queues no removal. RepSession now leaves a full-slot
  Present pending, processes Absent/registered updates around it, removes only registered actors
  (no 0xa8 for never shown), and sends the waiting actor as soon as a slot frees. Limit for more
  than 39 players in one place is documented at `REMOTE_ACTOR_LIMIT`: actor-GUID order, no
  distance priority, two-byte record ids not implemented.
- Generator failure: `generate_actor_guid_with` takes injectable random bytes; Sessions holds
  the random source. `handle_events` catches `sessions.connect` failure, logs
  `session refused: <error>`, closes only that peer (`server.close_notify`), and keeps the server
  and other sessions alive; `handle_events` no longer returns an error.
- Session limit: `EVERFALL_MAX_SESSIONS`, default 50 (doc: 50 sessions took 3.2 ms per debug tick
  and cost grows with the square, leaving room under the 20 ms tick). Positive integer parse
  validates at startup; at limit `connect` returns
  `session limit reached: N session(s) (EVERFALL_MAX_SESSIONS)`, refused only that connection via
  the same log/close path; remove frees a slot.
- Tests added: 40 players (38 shown, one waiting, one full line, repeats quiet); freed slot;
  waiting leaves unseen (worldd + RepSession no 0xa8 + 39 actors through 38 slots); generated
  reconnect before refresh; generator failure (config, Sessions, inbound refusal keeps first
  session); session limit refusal and slot free; max-sessions parse default/invalid; remote
  presence waiting/unseen integration. Workspace 667 passed, 0 failed; fmt/clippy clean.

## Files changed

- `server/crates/everfall-world/src/rep.rs`, `server/crates/everfall-world/src/rep/stream.rs`,
  `server/crates/everfall-world/src/lib.rs`, `server/crates/everfall-world/tests/post_registration.rs`
- `server/crates/everfall-worldd/src/config.rs`, `src/inbound.rs`, `src/main.rs`,
  `src/control.rs`, `src/sessions.rs`, `src/sessions/remote.rs`

## Not tested

- No live client/service in this run. Live parity/generated run is recorded separately by the
  live agent (`run-20261227-actor-guid-parity`); this follow-up only changes server tests and code.
