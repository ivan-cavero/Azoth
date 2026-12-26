---
id: finding-2026-12-26-close-silence-limit-and-rejoin-diagnostics
date: 2026-12-26
title: Closed clients send no DTLS close_notify; the silence fallback is 10 s and a rejoin is logged
status: current
replaced_by:
evidence: [live, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: []
cards: []
runs: [run-20261226-close-timeout-and-rejoin-diagnostics]
source: log scan and source review of server/crates/everfall-net and everfall-worldd sessions
---

## Closed client (`peer-close-ghost`)

- `efm close` posts `WM_CLOSE` to the New World window
  (`platform/client-manager/src/client.rs::close`). Across the preserved server logs there is
  no `close_notify` line from a closed client; the last datagram is followed by the silence
  timeout (`run-20261224-two-clients-low`: peers stayed listed about 30 s after close;
  `run-20261224-a-rejoin-crash`: leave only at `Closed: silent for 30 s`, 30.5 s after the
  crash's fatal dialog ended). So the clean close path exits the client without a DTLS alert;
  the server cannot receive a `close_notify` from it today.
- Measured silence gaps: scanning every worldd/netd log under `.azoth/logs/runs/` that contains
  `datagram received` gives a largest gap between two client datagrams of **0.947 s**
  (`run-20261223-efm-live`); next largest are 0.673 s, 0.668 s and 0.660 s. The old comment's
  "13.7 s while overloaded" matches the 0.9–13.7 s late bodyless-signal range in
  `research/docs/AFTER-INGAME.md:60`, not a transport gap.
- Decision: `SILENCE_LIMIT` in `everfall-net/src/server.rs` goes from 30 s to **10 s**. It is a
  tenfold margin over the largest measured gap and matches the client's own 10 s transport
  silence error (`finding-2026-12-25-entry-states-and-limits`). A closed or crashed peer that
  stops sending is now dropped in ~10.5 s instead of 30.5 s; a crash that leaves the process in
  a fatal dialog still adds the dialog lifetime until its socket stops. A live client silent
  for 10 s is already past its own `transportError 4` threshold; no preserved healthy run
  approached that gap.
- Unit tests: `a_silent_peer_is_closed_once_and_a_talking_one_stays` (reason says `silent for
  10 s`) and `a_peer_silent_under_the_limit_keeps_its_session` (9 s keeps the session, 10 s
  closes it once).

## Rejoin (`client-rejoin-crash`)

- Source review of `sessions.rs::connect/remove`, `remote.rs::refresh_remote_actors/show` and
  `rep/stream.rs::queue_remote_change`: leave is queued before a returning actor's presence,
  a reconnect before the tick still collapses into an `Absent` then `Present` order, and a
  refresh with no new view emits no second enter. With two configured actors a reconnecting
  player reuses the freed actor GUID (`sessions.rs` test), and the server sends `0xa8` then
  `0xa4` + record 90 as before.
- The crash is still consistent with the client failing when it sees a *previously removed*
  actor GUID re-entered (fresh A with the same server/B did not crash), but the available logs
  cannot prove whether the old client actually processed the leave or what the stack was. The
  server-side order was not changed.
- Diagnostic added: `PeerState` tracks `seen_actors`; when an actor enters an observer for a
  second or later time the log now prints `remote-actor rejoin actor=<hex>` immediately before
  the unchanged `remote-actor enter actor=<hex> ... name=<name>` line. Next live crash can then
  say whether it followed a previously seen actor (`rejoin`) or a first sight.
- Unit test: `rejoined_actor_is_logged_and_refreshes_do_not_repeat_enter` checks first sight has
  no rejoin line, leave is logged before rejoin, rejoin precedes enter, and a following refresh
  repeats neither the rejoin nor the enter.
