---
id: run-20261227-delayed-handshake
date: 2026-12-27
title: Delayed handshake: controls, first-2 s message diff, and cooldown variants
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: d877d776ebad1629daa999bf8ec5377b8396b11252b45cf8ea74c4e42463f5f2
folder: .azoth/logs/runs/run-20261227-delayed-handshake
findings: []
---

## Question

1. First short run: does a delayed REP handshake (1/2/4/6 s before the server sees the
   client's first DTLS ClientHello) still let the real client send V3 registration?
2. Follow-up: with 0 ms delay as control, and 100/200/500 ms, save the first 2 s of each
   trial on both sides, compare 0 ms with 1 s message by message, and test two throwaway
   origin/main variants at 1 s: (a) answer every connect request without the 1000 ms
   cooldown; (b) answer the last request of the batch acknowledging all of them.
One real client, no firewall or system changes, no commits, no agents, at most 10 more
entries in the follow-up.

## Setup

- One real client A (character 11111111-1111-1111-1111-111111111111); EAC absent.
- Services started with AZOTH_REP_ADDRESS=127.0.0.1:9100; relay 9100 -> world 9000.
  relay-delay.ts (first run) and relay2.ts (follow-up) hold a new mapping by dropping
  client datagrams for DelayMs. relay2.ts writes a full C>S / S>C trace (trial-*-relay.tsv).
- Controls and threshold used the restored main worldd d877d776... (same handshake code
  as origin/main; controls were run before variant builds). Variants were built from
  origin/main 43703b60 in throwaway worktree
  %TEMP%/opencode/dh-variants (never merged or committed) with
  target %TEMP%/opencode/target-dh-variants.
- Per-trial files in the folder: trial-<label>-server-2s.log, trial-<label>-client-2s.log,
  trial-<label>-relay-2s.tsv, trial-<label>-messages.txt, plus full world/client logs and
  relay logs/traces. "First 2 s" is anchored at server Connected (first REP message
  exchange); raw trigger/start times are in the relay and client logs.
- Scripts: relay2.ts, trial3.ps1, analyze_trial.ps1; summarizes in entries.txt and
  compare-c0-vs-c1000.txt. Variant binaries: variant-a-worldd.exe sha256
  11b6484e452d6393c2379a3fc3182f42574e372fa11a9626034c251003507864,
  variant-b-worldd.exe sha256 5f0612de6511cf9655015373d3b52f59a2f4409982dcb1f1231eec32e63b3192;
  diffs variant-a.diff / variant-b.diff. Services/client closed, main worldd restored.

## Result

### First short run (previous, 10 entries)
- Four usable fixed-relay entries at 1/2/4/6 s all connected DTLS, assigned a session actor,
  logged "REP socket connection established, now waiting to register", sent no V3 and hit
  error 55 after ~10 s. (First-pass buffered relay and start-race entries are in entries.txt.)

### Follow-up entries (10 more, budget met)
| # | Label | Delay | Server binary | Outcome |
| ---: | --- | ---: | --- | --- |
| 1 | c0 | 0 ms | main d877d776 | **works**: in_world, V3 envelope 5 answered 5.4 ms after Connected |
| 2 | c100 | 100 ms | main d877d776 | fails: connected/session, no V3, entering_world then error 55 |
| 3 | c200 | 200 ms | main d877d776 | fails: no V3 |
| 4 | c500 | 500 ms | main d877d776 | fails: no V3 |
| 5 | c1000 | 1000 ms | main d877d776 | fails: no V3 |
| 6 | va-1s | 1000 ms | variant a | **works**: V3 envelope 34 answered |
| 7 | vb-1s | 1000 ms | variant b | fails: connected/session, no V3 |
| 8 | va-rep-1s | 1000 ms | variant a | **works**: in_world, V3 envelope 16 |
| 9 | va-rep-4s | 4000 ms | variant a | **works**: registered, V3 envelope 52, status loading_world at wait end |
| 10 | va-rep-0s | 0 ms | variant a | **works**: in_world, V3 envelope 5 |

### Control result and threshold
- 0 ms control works, so the relay/method is not the cause of failure.
- With the same relay, 100, 200 and 500 ms fail just like 1 s. Tested failing threshold is
  between 0 and 100 ms (0 works; 100/200/500/1000 fail). Mechanism: any positive hold drops
  the first ClientHello; the client's next ClientHello is about 1 s later (and a second
  drop can push it to ~3 s), so even a 100 ms relay hold produces an effective ~1 s handshake
  delay. The client has queued 8-12 connect requests by the time DTLS connects.

### First 2 s message comparison, 0 ms (c0) vs 1 s (c1000)
| Step | c0 (0 ms) | c1000 (1 s) |
| --- | --- | --- |
| Server Connected | 01:36:37.9907 | 01:53:08.3772 |
| Client connect requests | 3 records in envelopes [2,3]: env2 has payload 5B (answered) and 6B (ignored only-first), env3 payload 7B (ignored cooldown) | 10 records in envelopes [2,3,4,5,6,8,11,17,26]: env2 payload 5B (answered) + 6B (only-first), env3..env26 payloads 7B..14B all ignored cooldown |
| Server answer | 39B acceptance flight at 01:36:37.9966; connect_request_answered count=1 | 39B acceptance flight at 01:53:08.3833; connect_request_answered count=1 |
| Client ACK of server env2 | envelope 4, sys 0x06 payload 4B head 00 00 02 06, at 01:36:37.9999 | envelopes 33,34,35, sys 0x06 payload 4B head 00 00 02 06, from 01:53:08.3880 (three times) |
| V3 registration | envelope 5 at 01:36:38.0021, answered; client "received registration response from REP" 01:36:38.002 | none; client only logs REP socket established 01:53:08.385, times out later |
- **First message difference:** the client's envelope 4. In c0 envelope 4 is the
  ACK (sys 0x06, payload 4B, head 00 00 02 06); in c1000 envelope 4 is another queued
  connect request (sys 0x01, payload 8B, head 00 00 00 05 01 01 01 01) and envelopes
  5,6,8,11,17,26 follow within 1.6 ms before the ACK. Both have only one connect answer
  (envelope 2); c0 sends V3 3 ms after its ACK, c1000 never sends V3.
- Raw side-by-side: compare-c0-vs-c1000.txt; each trial's server-2s.log, client-2s.log,
  relay-2s.tsv and messages.txt are saved.

### Variants at 1 s (origin/main worktree, one change each)
- **Variant a (works):** exchange.rs CONNECT_REPLY_COOLDOWN_MS 1000 -> 0 (variant-a.diff).
  Answers every connect request: in va-1s the 10 queued connect requests (envelopes
  2..26) all got acceptance answers within ~2 ms, then V3 envelope 34 was answered
  02:12:17.3254 (4.7 ms after the burst); client received registration response and
  entered WaitingForActorGameConnection. Repeats: va-rep-1s works (8 requests), va-rep-4s
  works (12 requests, registered; still loading_world at wait end), va-rep-0s works.
- **Variant b (fails):** exchange.rs answers the last connect request record of a
  datagram (connect_requests.last(); log rposition; variant-b.diff) and acknowledges the
  envelope (same acceptance flight ACK range). In vb-1s it answered envelope 2 record 1
  (payload 6B) instead of record 0; the remaining envelopes 3..26 stayed ignored, client
  ACKed server envelope 2 three times, no V3; fails at 1 s.
- **Conclusion:** the cooldown-suppressed queued connect requests are the trigger; answering
  every connect request (variant a) is the variant that works at 1 s twice, 4 s, and 0 ms.

## Not tested

- Delays 1-99 ms below the tested 100 ms point; exact first-retransmit timing.
- Variant b as an across-envelope batch (if "batch" meant the whole burst rather than the
  per-datagram connect request list) was not separately built; variant a already works.
- Merging/committing the cooldown change; client-side change; firewall/OS changes (none).
- Full in-world movement after va-rep-4s (registration answered, status loading_world).

NEXT: apply variant a (CONNECT_REPLY_COOLDOWN_MS=0 or equivalent answer-every-request) in main when asked; then test delayed handshake end to end.
