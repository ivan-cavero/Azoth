---
id: run-20261226-world-control-channel
date: 2026-12-26
title: Does the efm-to-worldd inherited local control channel close only a verified session generation after real process exit?
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: stock
server: fe93f0a64294ef940fd1768cebb669c69f1805ea5e0c2d94442f29f4be20ae11
folder: .azoth/logs/runs/run-20261226-world-control-channel
findings: [finding-2026-12-26-local-world-control-channel]
---

## Question

Can efm tell worldd to retire exactly the session of a cleanly closed client, only after the
verified client process really exited, without a new port, persistent secret, generic admin or
silenced timeout fallback?

## Setup

No game client was launched, no private/stock client was attached and no live DTLS player session
was used; the `build`/`client` frontmatter fields are the schema's reference build only. Code was changed in:

- `server/crates/everfall-worldd/src/{control.rs,config.rs,main.rs,sessions.rs,inbound.rs}`
- `server/crates/everfall-worldd/tests/standalone_control.rs`
- `platform/client-manager/src/{world_control.rs,services.rs,client.rs,ports.rs,main.rs}`
- `platform/client-manager/Cargo.toml` (existing windows crate features only)

Built binaries (debug):
- efm `3B39412FE4C88B60899D30281D58DC0374570070C638C4314326A07D47626007`
- everfall-worldd `FE93F0A64294EF940FD1768CEBB669C69F1805EA5E0C2D94442F29F4BE20AE11`

Local control design: efm creates owner-only mailslot
`\\.\mailslot\everfall-worldd-control`, inherits its handle as worldd stdin with
`EVERFALL_WORLD_CONTROL=1`, and exchanges only `session <token> <port>` and
`close <token> <instance> <generation>` replies through ephemeral `everfall-efm-<token>`
reply slots. Session identity is process `instance` + monotone `generation`.

## Result

All results are simulated/local, not a live game run.

- Worldd unit tests: `control_close_retires_only_a_and_b_gets_the_leave_immediately` closes A,
  keeps B, and the normal `world_tick` updates B's remote changes to left=1 while B still handles
  data. `reused_port_gets_a_new_generation_and_rejects_stale_or_foreign_orders` proves a reused
  port gets generation 2, old/foreign/duplicate close orders are rejected and the replacement
  stays. `malformed_foreign_and_ambiguous_orders_are_rejected_without_side_effects` rejects
  admin-like/malformed lines and two loopback peers on one port. `silence_fallback_still_closes_only_the_silent_peer`
  keeps the 30 s `Closed: silent for 30 s` path and B alive.
- Standalone integration test `standalone_worldd_ignores_control_lines_on_stdin` spawns real
  worldd without `EVERFALL_WORLD_CONTROL`, writes `session/close/shutdown` lines to its stdin
  and asserts it keeps running (channel disabled without launcher authorization flag).
- Client-manager tests: real mailslot query/close round trips over OS mailslots; wrong token,
  malformed answer, wrong generation, rejected answer and missing channel all fall back;
  `world_close_is_sent_only_after_confirmed_process_exit` waits for a real dummy child process
  exit (~200 ms observed) before the fake worldd receives `close <token> 55 7`;
  `world_close_is_skipped_without_confirmed_exit` uses a still-running dummy child and proves no
  close order is sent. `only_a_single_unshared_game_port_is_associated` rejects shared/multiple
  game ports.
- Manual simulated launcher check (scratch `EFM_REPO`/`EFM_SESSIONS` outside the repository):
  `efm services start world` returned `{"pid":23008,"service":"world","result":"started"}`;
  a separate process queried the inherited mailslot and got `session probe2 none`;
  `efm services stop world` returned stopped. This proves launcher mailslot creation, inherited
  stdin, worldd reader thread and reply-slot write across two processes. Logs in
  `.azoth/logs/runs/run-20261226-world-control-channel/manual-mailslot.txt`.
- Commands: `cargo test --workspace --locked` (server) green; `cargo test --locked` (client-manager
  92 unit + 15 e2e passed, 5 ignored) green; server fmt/clippy and client-manager fmt/clippy with
  `-D warnings` green. Raw outputs in this run folder.

## Not tested

Integration with origin/main d20d325b: the fallback is now 10 s of silence.
After adapting the control fixtures, server workspace tests (66 worldd unit
tests plus standalone) and manager tests (107 unit, 15 e2e, 5 ignored)
passed with --locked. Format and Clippy with warnings denied passed in both
workspaces. These checks do not measure live client departure latency.

- No live client close, no live A/B view of a remote actor leaving, no live port reuse, no live
  echo of server logs; `pending-peer-close-ghost` stays open for that measured run.
- The close path shortens only clean `efm close` after confirmed process exit; crashes still
  wait 30 s silence and the 74.6 s crash ghost remains.
- Same-Windows-user trust boundary: DACL grants owner (current user) and SYSTEM; another process
  as the same user could open the fixed mailslot and issue the narrow lookup/conditional close,
  but cannot run generic admin or close without a live instance+generation. No cross-user claim.

## Server consequence

- Clean close sequence: efm verifies the client process and exclusive game port, asks worldd for
  the current `(instance, generation)`, posts `WM_CLOSE`, waits on the original process handle
  for real exit, then closes exactly that generation. Worldd removes that peer from
  `Sessions`/`InputLog`/DTLS and the next 20 ms tick emits the normal `remote-actor leave` to
  other players; A-only, B unaffected.
- `SILENCE_LIMIT` remains 30 s; missing/stale/foreign/duplicate/ambiguous control orders and
  unconfirmed exits fall back to it. Standalone worldd and the existing everfall-net close_notify
  handshake test are unchanged.
