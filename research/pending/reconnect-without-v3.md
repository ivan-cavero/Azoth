---
id: pending-reconnect-without-v3
title: After a 15 s cut the client reconnects DTLS but sends no V3 until menu re-entry
area: world-entry
priority: normal
state: done
blocked_by:
system: world-entry
sources: [run-20261227-one-session-per-character, run-20261227-identity-observe-live, run-20261227-delayed-handshake, run-20261228-slow-network-entry-live]
---

Finished when a client returns by itself after a 15 s network cut: DTLS reconnects and V3
registration arrives without manual menu re-entry, and the reason for the missing V3 is known.

## Notes

- 2026-12-27 live ([run](../runs/run-20261227-one-session-per-character.md), relay cut):
  5 s cut resumes in the same session (max gap 5050 ms, no Closed). 15 s cut in 3/3 automatic
  trials (1c/1c2/1c3): world Closed silent at +10 s; client auto-retried ~2 s later on a new
  socket; DTLS connected ~40 ms after cut end but it sent no V3; registration timeout error 55
  popup at cut end +12.5 s; stayed disconnected with no auto recovery in 70 s. Manual menu
  re-entry worked (1c4): registration 51.776 s after cut end, 36.637 s after OK, then loading.
- Observe run ([identity-observe-live](../runs/run-20261227-identity-observe-live.md)) A3 after
  15 s cut also required menu re-entry (then identity refreshed).
- 2026-12-28 cause found and reproduced ([run delayed handshake](../runs/run-20261227-delayed-handshake.md)):
  the delayed handshake queued 8-12 connect requests; the server answered only the first because of
  the 1000 ms pre-registration cooldown, and the client did not send V3. Fix: answer every
  pre-registration connect request in a burst up to 16 per connection, then one per second until V3;
  keep the post-registration cooldown. Evidence:
  [finding](../findings/2026-12-27-long-cut-no-v3.md).

## Closed

- Live validation with the fix ([run](../runs/run-20261228-slow-network-entry-live.md)):
  delayed first handshake 0/1/1/4/4 s all reached in_world (max 12 connect requests, bound 16 not
  hit); 15 s cut twice auto-returned to in_world without menu (+41.72/+41.92 s after cut end,
  same character/position/gear; server registration +0.10 s after cut end; those times are efm's
  late report, the player walked at +5.2 s in c15e); B 15 s cut while A
  stayed: A saw B leave once and re-enter once, no duplicate/crash; 5 s cut resumed the same
  session (0.13 s). 15 s case closed.
- 30 s cut known limit: client error 55 timeout occurs 2.47 s before cut end and no new session
  starts through +120 s; tracked in [long-cut-reconnect](long-cut-reconnect.md).
