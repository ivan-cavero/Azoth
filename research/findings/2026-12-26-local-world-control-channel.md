---
id: finding-2026-12-26-local-world-control-channel
date: 2026-12-26
title: efm can retire the exact closed worldd session after real process exit through an owner-only inherited mailslot
status: current
replaced_by:
evidence: [inference]
builds: []
wires: []
functions: []
cards: []
runs: [run-20261226-peer-close-ghost, run-20261226-world-control-channel]
source: run-20261226-world-control-channel
---

## What was checked

Code, unit/integration tests and one simulated efm-launched worldd control query; no game client,
no live DTLS session and no real second player were used.

- `platform/client-manager/src/world_control.rs` creates a fixed inbound mailslot
  `\\.\mailslot\everfall-worldd-control` with SDDL `D:P(A;;GA;;;OW)(A;;GA;;;SY)` (owner and
  SYSTEM only), inherits its server handle into worldd as stdin through `Stdio::from(OwnedHandle)`,
  and sets `EVERFALL_WORLD_CONTROL=1`. No TCP/UDP port, no persistent token or file secret and no
  new dependency; only two existing `windows` crate features were enabled
  (`Win32_System_Mailslots`, `Win32_Security_Authorization`).
- Worldd reads stdin lines only when `EVERFALL_WORLD_CONTROL` is `1`/`true`
  (`config::world_control_enabled`); standalone worldd keeps stdin null and has no control path.
  A reader thread feeds `control.rs` through a channel polled beside the 20 ms loop, so stdin
  never blocks the tick.
- Protocol has only two commands and no generic admin:
  `session <token> <port>` -> `session <token> none` | `session <token> <instance> <generation>`
  | `error <token> ambiguous`; `close <token> <instance> <generation>` -> `close <token> closed
  <generation>` | `close <token> rejected <reason>`. Every reply goes to the per-request
  `\\.\mailslot\everfall-efm-<token>` slot and must echo the request token; tokens are
  ephemeral route ids, not secrets.
- Session identity is `(instance, generation)`: `instance` is a per-worldd-process value from
  wall clock nanos xor PID; `generation` is a monotone per-process u64 starting at 1 and never
  reused. Lookup requires exactly one loopback peer on the port (two peers claiming it answer
  `ambiguous`). Close rejects wrong instance (`foreign-instance`), missing/replaced/duplicate
  generation (`unknown-generation`), or duplicate generation (`ambiguous`).
- A successful close removes only that peer from `Sessions`, `InputLog`, and the DTLS
  `Server`, logs `Closed: control close generation=<g> ...`, and leaves the normal world tick
  `refresh_remote_actors` to queue `remote-actor leave` for other observers. `SILENCE_LIMIT`
  stays 30 s as fallback.

## efm close association

`client::close` holds the verified client process handle (`process(slot)`: PID + creation time
+ exe path), requires a single unshared game UDP port owned by that process
(`ports::game_exclusive`), and only then asks worldd for the port's generation while the process
is still alive and the port still matches. It posts `WM_CLOSE` to the verified window as before
(`Close requested` is not exit confirmation). Only after `WaitForSingleObject` on the same
process handle returns `WAIT_OBJECT_0` (up to 10 s) does it send `close <instance> <generation>`.
If exit is not confirmed the close order is skipped; if control is unavailable/unconfirmed or
rejected, it logs the fallback and worldd's 30 s silence path removes the session.

## Validation (simulated only)

- `cargo test --workspace --locked` (server, including existing everfall-net
  `a_client_close_notify_closes_only_that_peer` handshake test) passed.
- `cargo test --locked` (client-manager): 92 unit tests + 15 e2e passed, 5 ignored; includes
  real mailslot round trips, wrong-token/malformed/missing-channel fallback, and real dummy-child
  exit wait before close.
- Worldd control tests cover: immediate A-only leave with B still active after `world_tick`;
  port reuse gives a new generation and rejects stale/foreign/duplicate close; ambiguous port
  lookup; malformed/admin-like lines rejected with no side effect; silence fallback still retires
  only the silent peer. Integration test spawns standalone worldd and asserts stdin lines
  `session .../close .../shutdown` are ignored while it stays running.
- Simulated launcher check in a scratch repo: `efm services start world` created the owner-only
  mailslot and spawned worldd; a separate process wrote `session probe2 27001` to the mailslot
  and read `session probe2 none` from its reply slot; `efm services stop world` cleaned up.
- Server fmt, clippy `-D warnings`, and client-manager fmt, clippy `-D warnings` all clean.

## Limits / what is not proven

- No live game client, no real DTLS A/B session, no real `efm close` against a game window and no
  measured server log leave; live validation is still required before closing
  `pending-peer-close-ghost`.
- The channel is local same-Windows-user trust: the mailslot DACL allows the current user (owner)
  and SYSTEM, so any process running as the same user that knows the fixed slot name can issue
  the narrow lookup/conditional close. It cannot stop/restart/admin worldd, does not accept orders
  without the live `(instance, generation)`, and other users are denied by the DACL; no
  cross-user authentication claim.
- The 74.6 s crash ghost is unchanged: only clean closes from `efm close` are shortened. A crash
  or kill still waits for close_notify/30 s silence, and `SILENCE_LIMIT` remains 30 s.
- The manual launcher simulation had no session; actual A/B DTLS session leave and port reuse are
  covered by worldd tests with protocol fixtures, not a live socket pair.
