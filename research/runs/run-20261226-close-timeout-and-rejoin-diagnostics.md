---
id: run-20261226-close-timeout-and-rejoin-diagnostics
date: 2026-12-26
title: Shorten the peer silence fallback to 10 s and log whether a remote re-enter was seen before
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server:
folder: .azoth/logs/runs/run-20261226-close-timeout-and-rejoin-diagnostics
findings: [finding-2026-12-26-close-silence-limit-and-rejoin-diagnostics]
---

## Question

Why does a cleanly closed client send no `close_notify`, how short can the server's silence
fallback be without dropping live clients, and does the server rejoin path have a leave/enter
order or duplicate-enter bug behind the client `RegisterEntity` crash?

## Setup

- Source and saved-log analysis only; no live client or service was started or touched.
- Scanned every `.azoth/logs/runs/**` worldd/netd log with `datagram received` for the largest
  gap between datagrams of one peer; inspected the close path in
  `platform/client-manager/src/client.rs` and the rejoin path in
  `server/crates/everfall-worldd/src/sessions.rs`, `sessions/remote.rs` and
  `rep/stream.rs`.
- Edited `everfall-net/src/server.rs` (`SILENCE_LIMIT` 30 s -> 10 s, two tests),
  `everfall-worldd/src/sessions.rs` (`seen_actors`) and
  `everfall-worldd/src/sessions/remote.rs` (`remote-actor rejoin` diagnostic, one test).

## Result

- Largest client datagram gap in the saved logs: 0.947 s (`run-20261223-efm-live`); 0.673,
  0.668 and 0.660 s are next. `efm close` uses `WM_CLOSE`; no saved server log has a
  `close_notify`, and peers were removed after the silence timeout (~30 s). 10 s is a tenfold
  margin and matches the client's own 10 s transport silence error.
- `cargo test -p everfall-net -p everfall-worldd --locked`: everfall-net 12 unit + 5 handshake
  tests green; everfall-worldd 62 tests green (`cargo-test.txt`).
- `cargo clippy -p everfall-net -p everfall-worldd --all-targets --all-features --locked
  --no-deps -- -D warnings`: clean for both touched crates (`clippy.txt`; the workspace-wide
  run is blocked by a pre-existing `unused_attributes` warning in unmodified
  `everfall-world/src/rep/reliable.rs:53`).
- Server rejoin order verified in code and tests: leave before enter, one enter per observer
  per rejoin, no duplicate enter on an unchanged refresh. Added diagnostic distinguishes a
  returning previously-seen actor (`remote-actor rejoin actor=...`) from first sight.

## Not tested

- No live client close, crash, rejoin or re-entry was rerun in this session (live clients held
  by the main agent).
- The next live check: close A with `efm close` while B stays in world and confirm B gets
  `remote-actor leave` around 10.5 s; kill A and confirm the same; repeat the B leave/restart
  rejoin while A stays and see whether A's crash follows a `remote-actor rejoin` line.
