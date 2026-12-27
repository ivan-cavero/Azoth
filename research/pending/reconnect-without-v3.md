---
id: pending-reconnect-without-v3
title: After a 15 s cut the client reconnects DTLS but sends no V3 until menu re-entry
area: world-entry
priority: normal
state: open
blocked_by:
system: world-entry
sources: [run-20261227-one-session-per-character, run-20261227-identity-observe-live]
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
- Another agent is investigating the missing V3; not fixed. A full server/own dead session can
  separately delay the reconnect (see [session and crowd limits](session-and-crowd-limits.md)).
