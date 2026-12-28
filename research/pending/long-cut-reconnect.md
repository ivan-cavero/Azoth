---
id: pending-long-cut-reconnect
title: 15 s cut returns; a 30 s cut still times out before the network returns
area: world-entry
priority: normal
state: open
blocked_by:
system: world-entry
sources: [run-20261227-one-session-per-character, run-20261226-network-cuts, run-20261227-delayed-handshake, run-20261228-slow-network-entry-live]
---

Finished when a 30 s network cut returns by itself or the client retry after error 55 is
recorded as an accepted limit.

## Notes

- Cause of the 15 s cut failure (solved): during a delayed handshake the client queues 8-12
  connect requests, and the old server answered only the first because of its 1000 ms cooldown;
  the client never sent V3. Delayed-handshake control: 0 ms works; 100/200/500/1000 ms fail;
  answering every request (variant a) works at 1 s twice, 4 s and 0 ms; last-only variant b fails.
- Live validation ([run](../runs/run-20261228-slow-network-entry-live.md), build b9081409...):
  delayed first handshake 0/1/1/4/4 s all in_world, max 12 connect requests (4 below the 16
  bound), max 11 replies; 15 s cut four times auto-returned without menu. The player walked 5.2 s
  after the cut (c15e); the +41.7/+41.9 s first noted is a late report by efm
  ([efm](efm-in-world-late-after-reconnect.md)),
  same character/position/gear; B 15 s cut while A stays: A sees B leave once and re-enter once,
  no duplicate/crash; 5 s cut resumes same session in 0.133 s. 15 s case solved.
- 30 s cut, known limit with what is measured: old session Closed at 10 s; client new REP started
  during the cut and timed out WaitingForREPConnection (error 55 popup) at 05:18:28.085, 2.47 s
  BEFORE cut end (wait 18 s > 15.5 s timeout, shouldRetry=false); requests 3, replies 2, V3 1,
  sessions 1, actors 1; no new session/registration through +120 s. The server reply rule handles
  post-cut queued requests; the client gives up before the network returns. Needs a separate
  client or retry-after-timeout decision.
- Evidence and corrected reasoning: [finding](../findings/2026-12-27-long-cut-no-v3.md).
