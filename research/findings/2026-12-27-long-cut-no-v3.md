---
id: finding-2026-12-27-long-cut-no-v3
date: 2026-12-27
title: A 15 s all-traffic cut leaves the client connected in Carrier but sending no V3 registration
status: current
replaced_by:
evidence: [live]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: []
functions: []
cards: []
runs: [run-20261227-one-session-per-character, run-20261226-network-cuts, run-20261227-delayed-handshake, run-20261228-slow-network-entry-live]
source: logs and code comparison; corrected with run-20261227-delayed-handshake (2026-12-28)
---

**Correction 2026-12-28: the client-side cause stated below (~70% confidence) was wrong; this was a server defect; live-validated 2026-12-28.** Delayed-handshake evidence (`run-20261227-delayed-handshake`) shows that when the first ClientHello is lost or late, 8-12 connect requests queue and flush together at handshake completion. The server answered only the first because `CONNECT_REPLY_COOLDOWN_MS = 1000` suppressed the rest; the client waited for matching answers and never sent V3. With the cooldown set to 0 (answer every connect request), V3 arrived at 1 s twice, 4 s once and 0 ms once. Answering only the last request of the same datagram failed because the remaining envelopes were still suppressed. The fix answers every pre-registration connect request in a burst of up to 16 per connection, then falls back to one reply per 1000 ms until V3; it keeps the 1000 ms cooldown after registration and preserves normal-entry bytes.

## Live validation 2026-12-28

- [run-20261228-slow-network-entry-live](../runs/run-20261228-slow-network-entry-live.md): delayed handshake 0/1/1/4/4 s all in_world (max 12 requests of 16, max 11 replies); 15 s cut four times auto-returned without menu (playable about 5 s after the cut in c15e; the +41.7/+41.9 s of the first two is efm's late report), same character/position/gear; B 15 s cut while A stays: A saw B leave once and re-enter once, no duplicate/crash; 5 s cut resumed same session in 0.133 s. 30 s cut known limit: client error 55 timeout 2.47 s before cut end, no new session through +120 s.

## Question

Why does a real client not return by itself after a 15 s UDP cut, while an earlier
2.1 s reconnect succeeded? Compare method, length, builds, Game.log states, datagrams
and handshake timing, and decide server, relay or client.

## Comparison

| Item | run-20261226-network-cuts step 2 | run-20261227-one-session 1c/1c2/1c3 |
| --- | --- | --- |
| Cut | relay 9100->9000; dropped only B's old downstream port 27002 for 30 s | relay 9100->9000; global cut drops both directions for all sockets for 15 s |
| Server | worldd e9ed8cf26b33... | worldd d877d776ebad... (origin/main da0a10af) |
| Client | private-patched 97f17df3... | same 97f17df3... |
| Cut start -> old close | last old datagram 19:08:52.072; server Closed silent 19:09:02.079 | 1c cut 38.801; Closed 48.768; 1c2 cut 37.393; Closed 47.374; 1c3 cut 05.206; Closed 15.158 |
| Client retry | QueryGameUpdateCheck 19:09:02.327; QueueGameLogin 02.377; WaitingForQueuedLogin 02.427; refreshed 03.576; StartREP 04.078; WaitingForREP 04.143 | 1c: retry 49.005; ticket 49.157; refreshed 50.256; StartREP 50.760; WaitingForREP 50.809. 1c2: retry 47.619; refreshed 48.875; StartREP 49.370; WaitingForREP 49.425 |
| New socket during cut | 27003 was outside the cut; handshake completed ~96 ms after StartREP (server Connected 04.174) | 1c new map 50.833; 1c2 49.449; 1c3 17.240; all packets dropped until cut end (1c 54.130; 1c2 52.400; 1c3 20.212) |
| Handshake after cut end | not applicable; new port was open | 1c first ClientHello 55.870 (+1.74 s); Connected 55.873. 1c2 first ClientHello 52.438 (+38 ms); Connected 52.440. 1c3 +4 ms; Connected 20.218 |
| Connect requests | normal entry (~3 retries) | 9-11 queued retries flushed in 3-5 ms; server answered only envelope 2 (1000 ms cooldown) |
| Acceptance / ACK | client sent V3; server answered registration 04.189 | server sent 39-byte acceptance; flight sent 76 bytes to new peer; client ACKed server envelope 2 (SM_CT_ACKS 00 00 02 06) 3 times; no V3 |
| Result | client sent V3 and returned in 2.1 s after close | 3/3 trials: client log REP socket connection established (+40 ms or +1.74 s depending ClientHello retry), no registration response; 10 s later disconnected from REP, error 55 connection_rep_registration_timeout; stayed out |

## What happens at the missing V3

- Server saw every post-handshake datagram and logged it: the queued connect requests, the
  client's ACK of server envelope 2, then SM_CT_ACKS keepalive-only records (20 06) at ~60 Hz.
  It never received a channel-0 V3 registration request, so it did not drop one silently.
- After DTLS connects the server needs nothing before V3 beyond the acceptance flight it sent:
  SM_CLOCK_SYNC + SM_CONNECT_ACK + SM_CT_ACKS. The client ACKed that datagram, so the relay
  delivered it on the new mapping. The relay continued carrying 60 Hz client keepalives to
  the server after the cut.
- The old peer was at the old relay upstream port and was closed at 10 s silence; the new peer
  has a new upstream port and a fresh DTLS generation. The delayed handshake left no stale state
  on the server.
- Difference from the earlier 2.1 s return: the old cut covered only the old downstream port,
  so the new socket handshook in ~0.1 s; the 15 s global cut forced the new client REP to start
  during the cut, queue 9-11 connect-request retries + keepalives in DTLS, and finish the
  handshake after cut end. Only in that case did the client stop at Carrier-connected and not
  emit V3.

## Decision

**Server defect, proven by the delayed-handshake controls (corrected 2026-12-28); earlier
client-behaviour decision superseded.** With a delayed handshake the client queues 8-12 connect
requests; old server code answered only the first because of the 1000 ms cooldown and the
client never sent V3. Answering every request (variant a, cooldown 0) made V3 arrive at 1 s
twice, 4 s once and 0 ms once; answering only the last request of one datagram failed
(variant b). WHY the client requires all queued requests answered is still inferred, not
decompiled. Live validation (run-20261228-slow-network-entry-live): delayed first handshake 0/1/1/4/4 s all
reached in_world; 15 s cut twice auto-returned without menu; 5 s cut resumed the same session;
max 12 connect requests seen (bound 16 not reached); 30 s cut still fails because the client
times out 2.47 s before cut end (known limit).

## Cheapest live test

1. Repeat 15 s with the same relay but cut only the old downstream socket (or all old ports),
   leaving a new socket mapped after 10 s outside the cut. If it succeeds, the trigger is
   handshake waiting during the cut, not cut length.
2. Repeat with a Windows firewall rule blocking NewWorld.exe UDP to 127.0.0.1:9000 for 15 s
   (no relay). If V3 is still missing, relay artefact is ruled out.
3. Sweep 8, 12, 15 and 20 s, one run each. 8 s should not close; 12 s ends around retry.
   Log Game.log full states in ms, relay cut/map lines, and world raw datagrams/records
   (datagram size, envelope, record ids) from first post-cut ClientHello to timeout. Record
   whether the first V3 is present and whether the client ACKed the acceptance flight.
