# Plan: per-peer sessions, a 20 ms world tick, `everfall-worldd`

## Status 2026-12-19

S1–S6 are done and committed on `main`: `2096f615` (socket outside OpenSSL +
FIFO inbox), `3139a696` (one DTLS session per peer), `e7fba843` (binary moved to
`everfall-worldd`, `time` authorized, `everfall-netd` retired), `0ac855c8`
(`Sessions` with one `RepSession` per peer), `f2938b79` (fixed 20 ms
`TickSchedule`, overruns, summary), `8d7354bf` (`Milestone::Closed { peer,
reason }`, `ConnectionReset` as no datagram, fatal write retires the peer).
Gate live `run-20261219-worldd-gate/` **PASS** (evidence in `server/README.md`).
R7 (`under ~600 lines`) was superseded: the moved binary includes
`InputLog`/`MotionTracker` and its tests, so `everfall-worldd/src` is ~2.2k
lines (2,294 currently). The historical plan below is unchanged.

Spec-first and disposable: this file is not kept in sync once the work is done. Intended home: `docs/plans/worldd-restructure.md` (the planning agent may write only `PLAN.md`; move it there).

## Requirements (from the request, verbatim)

- R1 "per-client sessions (one RepSession per peer, keyed by remote address)"
- R2 "a fixed 20 ms authoritative world tick driven by a monotonic clock"
- R3 "a new binary `everfall-worldd` that owns the tick and the sessions, while `everfall-net` keeps only transport (DTLS)"
- R4 "do NOT mix behavior change with the refactor"
- R5 "each step must keep tests green (cargo test --workspace, clippy -D warnings) and the live client reaching InGame"
- R6 "no new dependencies without asking"
- R7 "keep it simple"

## Objective, scope

Reshape the process, not the protocol. Every byte the client gets from one client session stays the same. Out of scope: time authoring (`0x1098`), the `0x08` stream, interest management, idle eviction, DTLS cookies, channel/region processes.

**Chosen approach.** The world tick (R2) is a fixed 20 ms schedule for the simulation. Transport pacing (ladder 4 ms chunk gap, ACK coalescing, resends, keepalive) stays deadline-driven per session, as it is today. Trade-off: the tick has almost no work until time and `0x08` land, but forcing the ladder onto 20 ms boundaries would change the measured 4 ms/30 ms pacing (`ladder.rs:91,95`). That would be a behavior change (R4), so it is left out.

## Verified facts (current tree)

- `everfall-net/src/server.rs:104` `Server` has one `SslStream<UdpPeer>`. `UdpPeer::read` (`:245`) calls `recv_from` inside OpenSSL and pins `peer` to the first sender (`:250`). Datagrams from any other address go into the same SSL.
- `server.rs:164` `step()` calls `accept()` on every step while unconnected. That is what drives OpenSSL's DTLS retransmit timer. It then calls `ssl_read` once per step.
- Windows UDP read timeout is `TimedOut` and gets normalised to `WouldBlock` (`server.rs:257`).
- `everfall-net/Cargo.toml:35` depends on `everfall-world`. Only the binary uses it.
- `everfall-netd.rs` (412 lines) contains: config (`:283`), log/stamp (`:46`), `clock_ms` (`:65`, monotonic `Instant`, u32 wrap), the loop (`:114`, `wait = min(ladder_wait_ms, IDLE_STEP_MS=20)`), `pump_ladder` (`:157`), `answer` (`:191`), `report_inbound` (`:240`) and corpus loading (`:298-412`).
- `RepSession` (`everfall-world/src/rep.rs:703`) has no I/O and is per connection: `on_app_data_reported` (`:1019`), `tick` (`:893`), `resend_due` (`:810`), `ladder_wait_ms` (`:953`). `PostV3Ladder` derives `Clone` (`ladder.rs:269`).
- Measured: across all 6 live netd runs of 2026-12-03 (`.azoth/logs/runs/run-20261203-*/netd.log`) the client used one source address (`127.0.0.1:27000`), with 1 `Connected` and 0 `close_notify`. So keying by address is identical for today's client.
- Live command: `research/docs/PRIVATE-CLIENT-RUNBOOK.md:114` `cargo run -p everfall-net --bin everfall-netd`. No script parses netd stdout (`scripts/session/` grep: none).

## Crate boundaries after the work

| Crate | Owns | Must not |
| --- | --- | --- |
| `everfall-net` | UDP socket, one DTLS `SslStream` per remote address, cert | depend on `everfall-world`; know Carrier |
| `everfall-world` | `RepSession`, ladder, emitter, dispatcher (unchanged) | open a socket |
| `everfall-sim` | unchanged | I/O |
| `everfall-worldd` (new, bin) | config, log, corpus loading, `Sessions` (addr -> `RepSession`), `TickSchedule`, main loop | OpenSSL types; encode bytes itself |

## File plan

- `server/crates/everfall-net/src/server.rs`: central `recv_from`, a per-peer inbox transport, peers map.
- `server/crates/everfall-net/src/lib.rs`, `Cargo.toml`: remove the binary docs and the `everfall-world` dependency.
- delete `server/crates/everfall-net/src/bin/everfall-netd.rs`
- `server/crates/everfall-net/tests/handshake.rs`: adapt to the API; add a two-client test.
- new `server/crates/everfall-worldd/{Cargo.toml,src/main.rs,config.rs,corpus.rs,log.rs,sessions.rs,tick.rs}`
- `server/Cargo.toml`: add the member.
- `server/README.md`, `PRIVATE-CLIENT-RUNBOOK.md`, `STATUS.md`, `AGENTS.md` (Stack line): new binary name.

## Steps

Every step is one commit. Its gate is **G**: `cd server; cargo test --workspace; cargo clippy --workspace --all-targets -- -D warnings; cargo fmt --check` green, **plus** one live run (runbook steps 1-5 with the step's binary) where `Game.log` shows `InGame` and the server log has 1 `Connected`, `registration answered`, `ladder sent` >= 20, and no `fatal`. Save each run to `.azoth/logs/runs/run-<date>-worldd-s<N>/`.

0. **Baseline (no commit).** Live run on current `main`. Record the line counts (`Connected`, `ladder sent`, `rep reply sent`, `resent`) for the later comparisons.
1. **refactor(net): read the socket outside OpenSSL.** `Server::step` does one `recv_from` with `max_wait` and pushes the datagram into an inbox `VecDeque<Vec<u8>>` on the transport. Then it calls `accept()` (always while unconnected, even with no datagram, for the retransmit timer). Then it loops `ssl_read` until `WantRead`. `Read` pops the inbox or returns `WouldBlock`. `Write` uses `send_to(peer)`. Still one peer. Public API unchanged. Result: G; counts within noise of S0.
2. **refactor(net): one DTLS session per remote address.** `peers: HashMap<SocketAddr, Peer>`, each with its own `Ssl` and a `try_clone()` of the socket. Events carry the peer: `Connected { peer }`, `ApplicationData { peer, data }`, `CloseNotify { peer }`. API: `send_application_data(peer, &[u8])`, `is_connected(peer)`, `remove(peer)`. Fatal errors still end the run (unchanged). netd keeps one `RepSession` and replies to the event's peer. New test: two openssl clients on two ports each get their own pong. Result: G.
3. **refactor: move the binary to `everfall-worldd`.** Create the crate. Move the netd code over verbatim, split by responsibility: `config.rs` (port, the only `std::env`), `log.rs` (`log`/`stamp`), `corpus.rs` (`post_v3_ladder` and helpers; `repo_root` must still resolve: the crate sits at the same depth, so `../../..` holds), `main.rs` (loop, `answer`, `report_inbound`, `pump_ladder`). Rename only the banner `everfall-netd listening` -> `everfall-worldd listening`. Delete the netd binary and the net -> world dependency. Update the runbook command to `cargo run -p everfall-worldd`. Result: G with the new command; `Cargo.lock` adds only the `everfall-worldd` package.
4. **feat(worldd): one `RepSession` per peer.** `sessions.rs`: `Sessions { by_peer: HashMap<SocketAddr, RepSession>, ladder: Option<PostV3Ladder> }`. A session is created on `Connected` with `ladder.clone()` and removed on `CloseNotify`. `on_app_data(peer, data, now) -> Outgoing` and `pump(now) -> Vec<(SocketAddr, Vec<u8>)>`. Wait = min over sessions' `ladder_wait_ms`, capped at 20. Log lines keep their text and get a ` (peer <addr>)` suffix. Unit tests without sockets: two peers get independent envelope sequences; an unknown peer's data is dropped. Result: G; one session, so the bytes are as in S3.
5. **feat(worldd): fixed 20 ms world tick.** `tick.rs`: `TickSchedule { start: Instant, period: 20 ms, next: u64 }`. `due(now) -> Option<u64>` returns the next index when `start + next*period <= now`. It never drifts, because deadlines are computed from `start` and not by adding to the last one. When late it runs one tick per loop pass and counts `overruns`. The loop timeout becomes `min(time to next tick, session wait)`, at least 1 ms. `world_tick(index)` measures its own duration and logs only overruns, plus a summary every 3,000 ticks (60 s). Sessions are not touched by the tick. Unit tests on `Duration` inputs: indices 0,1,2 at 0/20/40 ms; there's no drift after 10,000 ticks; a 100 ms stall yields one tick per call and counts the overruns. Result: G; outbound bytes and pacing are as in S4.
6. **fix(net): one peer cannot end the process.** This is a behavior change and is kept separate. A per-peer fatal SSL error removes that peer and emits `Closed { peer, reason }`. On Windows, `recv_from` returning `ConnectionReset` (ICMP port unreachable after a client quits) is treated as no datagram. Test: garbage from a second address does not break the first client's round trip. Result: G.
7. **docs:** STATUS (crates, binary), server/README, AGENTS Stack line, runbook. Result: `STATUS.md` <= 80 lines.

## Acceptance criteria

- R1: the S4 unit test, plus the S2 two-client test.
- R2: the S5 schedule tests; `rg "SystemTime|OffsetDateTime::now" server/crates/everfall-worldd/src` matches only `log.rs`.
- R3: `cargo tree -p everfall-net` shows no `everfall-world`; `rg openssl server/crates/everfall-worldd` finds nothing.
- R4/R5: G passed at every step, with the evidence directories present.
- R6: the `Cargo.lock` diff adds only `everfall-worldd`.
- R7: `everfall-worldd/src` total under ~600 lines.

## Decision to confirm (R6)

`everfall-worldd` needs `time` (0.3, `formatting`) for the RFC 3339 stamp. It is already in `Cargo.lock` through `everfall-net`, so no new package comes in, but the crate gets a new edge. Ask the user before S3.

## Risks and pitfalls

- If `accept()` is only called when a datagram arrives, handshake retransmits stop and a lost flight stalls the join. Call it on every step for unconnected peers.
- `set_read_timeout(Some(Duration::ZERO))` is an error. Keep `max(1 ms)`.
- Windows timer granularity (~15.6 ms) already applies to the 4 ms gap today. Do not "fix" it here.
- The client reuses `127.0.0.1:27000`. A reconnect from the same address after a dead session lands in the old `Ssl`. That is today's behavior; S6 or later handles it.
- Do not move `pump` into `world_tick`: it turns 4 ms chunk gaps into 20 ms (behavior change).
- ADR 0006 prefers the public name `world`; the `*d` package name is allowed. Keep `everfall-worldd` as asked.
- "Handshake off the tick" (`.agents/skills/rust/SKILL.md:54`): `world_tick` must never call into `everfall-net`.
- Peers are never evicted without `close_notify` (memory). That is out of scope; it's listed for later.
