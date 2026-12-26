---
id: run-20261226-peer-close-ghost
date: 2026-12-26
title: Why does a cleanly closed client stay visible 30.5 s, and can everfall-net shorten it safely?
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server: dd631e4703510e8d1e7b474f904e51f53f3a5d04e190bd1dc72ccb098d9a75f1
folder: .azoth/logs/runs/run-20261226-peer-close-ghost
findings: []
---

## Question

The manager closed client A cleanly at 2026-12-24 10:22:38.342Z and B still saw A until
the server logged `Closed: silent for 30 s` 30.5 s later. Does the client send
`close_notify` or another close signal, what is the measured mechanism, and can
`everfall-net` safely shorten the silence fallback without dropping live clients?

## Setup

Local logs only; no client or probe was attached.

- Server `dd631e...` (from `run-20261224-a-rejoin-crash`), `.azoth\logs\world.log`
  (321,118,752 B, 2,765,516 lines), `.azoth\sessions\events.jsonl`.
- Client A peer `127.0.0.1:27001`, installed build `30fe6461...`, private copy
  `97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c`.
- Silence sweep over four more logs with the same `datagram received` parser:
  `run-20261223-unpatched-soak/world.log`, `run-20261223-efm-live/world.log`,
  `run-20261223-frida-cost/worldd.log` and `.azoth\logs\world.previous.log`.
- Code read: `server/crates/everfall-net/src/server.rs` (`SILENCE_LIMIT`, `step`,
  `Peer::advance`, `is_no_datagram_error`) and `platform/client-manager/src/client.rs`
  (`close` posts `WM_CLOSE`).
- Evidence files: `cargo-test.txt`, `log-audit.json` in this folder.

## Result

- **Clean close sends no close signal (measured).** `Close requested` is at
  1798107758342 ms = 10:22:38.342Z; the client's own `Closing, 1366.7 s after launch`
  line is timestamped 10:22:38.395Z. A then sent plaintext channel-3 system records
  (application data 18, 16, 18, 18 B) ending with envelope 26175 at
  **10:22:38.845881Z** (55 B datagram, `40 a7 f6 a7 e7 06`). It then stopped without a DTLS
  alert or app-level leave. `close_notify` appears **0 times** in the 2,765,516-line
  world.log; no `Milestone::CloseNotify` reached worldd. The server's close_notify path
  exists but New World never uses it on WM_CLOSE.
- **30.5 s is exactly the silence timer (measured).** `Closed: silent for 30 s (peer
  127.0.0.1:27001)` at **10:23:08.8478626Z** is 30.00198 s after the last datagram and
  30.50586 s after `Close requested`. `remote-actor leave actor=0a1b...` to B
  (127.0.0.1:27000) leaves at 10:23:08.8524709Z, 4.6 ms later.
- **Live silence audit (measured).** Healthy clients' longest gap: 1.185 s in the
  20-minute standing soak, 2.137 s in efm-live under tool load, none > 1 s in frida-cost
  or the healthy windows of the Dec 24 world.log. The crashed client A (fatal error
  09:56:41.284Z) stayed alive but silent for 3.228 s then 13.043 s, sent its last
  datagram at 09:57:25.865572Z and was closed at 09:57:55.8712634Z (30.006 s later;
  74.6 s after the fatal error). The 13.7 s quoted in the code/pending has no run file
  here; the closest measured figure in these logs is 13.043 s, so 13.7 s remains the
  conservative recorded worst case.
- **No safe lower timeout in everfall-net.** 30 s is about 2.2x 13.7 s. Lowering to 20 s
  leaves only 6.3 s margin over the recorded worst case, still leaves a 20.5 s ghost
  (not "a few seconds"), and can drop a live client after a longer client-side stall.
  No second measurement or second signal supports a lower bound.
- **Transport-close unavailable inside this crate.** While A's port was closed, the
  server kept resending 1114-byte chunks to 27001 for 30 s without a write error
  (`send_application_data` never failed). Windows surfaces ICMP port-unreachable as
  `WSAECONNRESET` on the shared receive socket, which cannot attribute the peer and is
  already ignored by `is_no_datagram_error`. Attributing it by last destination or
  dropping silent peers on any reset could drop a live peer, so it is not safe.
- **Change applied (test only).** The added factor-2 test in `server.rs` was
  removed because it fixed an unapproved policy (`SILENCE_LIMIT >= 2 x 13.7 s`).
  It is replaced by `a_client_close_notify_closes_only_that_peer` in
  `server/crates/everfall-net/tests/handshake.rs`: a real OpenSSL DTLS client A
  sends `close_notify`; the server emits `Milestone::CloseNotify` for A only,
  does not emit `Closed` for A, and client B still completes its round trip.
  Missing coverage before this: no unit or integration test exercised the
  `close_notify`/`CloseNotify` removal path. `cargo test -p everfall-net --locked`:
  11 unit + 6 handshake tests passed (the new close_notify test passed 5/5
  repeats); `cargo fmt -p everfall-net -- --check` clean; `cargo clippy -p
  everfall-net --all-targets --all-features --locked -- -D warnings` clean.
  `SILENCE_LIMIT` stays 30 s.
- **No authorized local efm-worldd control channel exists (code audit, no live
  run).** `everfall-worldd` listens only on its DTLS UDP socket, with no admin
  command on it; its stdin is `Stdio::null` when efm starts it. Its other inputs
  are startup argv/env (port, actors, objectives, verbose) and the optional
  `EVERFALL_MOVEMENT_FORCE_FILE` position lever (no session roster, not written
  by efm). EfM `client::close` only posts `WM_CLOSE` to the verified client
  window and immediately logs `Close requested`, without waiting for process
  exit or notifying worldd; only `client::restart` waits on the process handle,
  inside its own relaunch flow. `services::end` kills the whole worldd process
  with `TerminateProcess`, not a session, and has no session association. Worldd
  keys sessions only by `127.0.0.1:2700x` UDP address; that port and PIDs are
  reusable, and efm's `ports::game(pid)` lookup is only a log-display mapping,
  not an authenticated channel. `Close requested` is therefore not exit
  confirmation, and adding a channel would need a new listener/port or new
  permission/token design. No efm/worldd code was changed.

## Not tested

- No live client, probe or run; stock client not tested. No live efm/worldd
  control-channel test was run because no such channel exists.
- The origin of the 13.7 s figure is not in a run file; only the 13.043 s copy in
  world.log was re-measured. Dec 23 server binary hashes are those recorded in their
  run fronts (unpatched soak has none).
- Whether the client has another shutdown path that sends close_notify; only WM_CLOSE
  from efm was audited.
- ICMP/WSAECONNRESET attribution on another socket design or OS; not tried because the
  safe result is unknown and dropping a live peer is the risk.
- The 44.6 s between the fatal error and A's last datagram is client dialog/process
  lifetime, outside everfall-net, and not isolated here.

## Server consequence

- Direction/rate/lifetime: the client sends input (~30 Hz) and channel-3 system
  keepalives (~1 s quiet, faster during active streams) over DTLS; on clean close it
  stops after about 0.5 s and sends neither close_notify nor an app-level leave.
- Server currently detects this only by `SILENCE_LIMIT` (30 s after last datagram),
  then worldd removes the session and sends remote-actor leave to observers 4.6 ms
  later. That is a server-faked guess, not a close signal.
- Invariants: do not lower `SILENCE_LIMIT` below a measured margin over 13.7 s; do not
  infer peer death from unattributable UDP resets (could drop a live peer). Smallest
  regression check: `cargo test -p everfall-net --locked` (real close_notify peer
  test). efm and worldd have no authorized local control channel with session
  association and exit confirmation, so an early-close path cannot be added without
  new ports/permissions or unsafe PID/port reuse; no timeout change.
- What a proper implementation needs (outside everfall-net): (1) client sends DTLS
  close_notify or a REP leave on shutdown (clean close only; crashes still silent), or
  (2) an approved authenticated efm-to-worldd channel with unambiguous session
  association and exit confirmation (covers the 30.5 s case only), or (3) a
  transport/OS peer-death signal with exact attribution (not available on the shared
  Windows UDP socket). Until then the 74.6 s crash ghost and 30.5 s clean-close ghost
  remain; next experiment is a measured overload-run dataset for live-client silence,
  or a private-client probe on the shutdown path to add close_notify, then a live run.
