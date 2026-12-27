---
id: run-20261227-withheld-record
date: 2026-12-27
title: Withhold one reliable 0x08 chunk, deliver a later 0x08 bundle completely first, then resend
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 2829aabb050f06cb76603e9562e521bd3dce270d6307a07713d56fe73741b547
folder: .azoth/logs/runs/run-20261227-withheld-record
findings: []
---

## Question

When one reliable 0x08 bundle chunk is lost on the network and a later 0x08 bundle arrives
first, does the client apply the lost chunk when it is resent, for (in the revised order)
1. B's entry spawn (one middle chunk), 2. the stop list when B leaves, 3. remote create
(record 90)? Three times each, plus a control where nothing is withheld.

## Setup

- Throwaway build in detached worktree of origin/main outside D:\Dev\Azoth:
  `<TEMP>\opencode\everfall-withhold-3cb2b981` at
  3cb2b981c8a95ba776c70c216d6c267c9740f84a, own target folder. Only there server edited:
  new `withheld.rs` + call in `outbound.rs`/`main.rs` + everfall-wire dependency in
  worldd Cargo.toml. Switch env: EVERFALL_WITHHOLD=spawn|stoplists|remote90|off,
  EVERFALL_WITHHOLD_PEER=<port>, EVERFALL_WITHHOLD_DELAY_MS (default 200). Withholds the
  first chosen chunk (middle chunk = total/2), holds its resend until a later 0x08 bundle
  has gone out completely plus 200 ms, logs UTC and envelope/sequence for withheld send,
  resend, and every later 0x08 in between; logs a row when no later bundle was complete.
- Server test written first and passed: `cargo test -p everfall-worldd withheld`:
  4 passed (config parse; middle spawn chunk 21/43 withheld, later state bundle 7/7 complete,
  resend held then released at +200 ms; stoplist 9/18 and record90 identified; a4).
- Client private 97f17df3...; EAC absent; no agents; only A and B. All times UTC. Logs and
  pictures under .azoth/logs/runs/run-20261227-withheld-record/; dumps/logs if any stay
  under .azoth and are not quoted.

**Hypothesis before the first trial:** if the client holds or reorders reliable 0x08 chunks, the effect
appears after the withheld chunk is resent (B enters, B disappears, or the remote appears). If the
effect is missing while the server counted the record delivered/ACKed, the hypothesis is confirmed
(the early later bundle was applied and the missing old chunk was not). Refuted for a case if the
effect appears after the resend; three identical clear results per case move on.

## Result

Build used for all live trials: a97e7968eddc7c684643143870ae72c0037b77e4f9735ae92dcc8de44429dd05
(earlier spawn pass on 2829aabb... agreed and was rerun on a97e7968). Measured chunk counts live:
spawn 28 (middle chunk 14/28; note model said 43), stop list 3 (middle 1/3; note model said 18),
state after spawn 7, remote record 90 1. World log lines show the real counts. In every withheld
trial a later 0x08 bundle (state 7 chunks) went out completely before the resend, and the resend
was 200-259 ms after the logged complete time; every log line is kept in trial-*-world.log.

### Case 1 — B entry spawn, one middle chunk (spawn, peer 27001, delay 200 ms)

| Trial | Vault withheld | Later 0x08 complete | Resend sent | in_between_0x08 / bundles | B result |
| --- | --- | --- | --- | --- | --- |
| spawn-1 | chunk 14/28 env 43 msg 36 rel 36 at 03:23:32.1541 | state 7 at 03:23:32.2674 | 03:23:32.4742, after_complete 206 ms | 27 / 2 | InGame 39.4 s, B in_world |
| spawn-2 | chunk 14/28 env 43 msg 36 rel 36 at 03:25:35.1278 | state 7 at 03:25:35.2424 | 03:25:35.4544, after_complete 212 ms | 27 / 2 | InGame 39.5 s, B in_world |
| spawn-3 | chunk 14/28 env 43 msg 36 rel 36 at 03:27:51.4575 | state 7 at 03:27:51.5719 | 03:27:51.7727, after_complete 200 ms | 27 / 2 | InGame 38.7 s, B in_world |
| spawn-control | none | none | none | none | InGame 38.6 s, B in_world |

Case 1: B reached the world in 3/3 with the withheld middle chunk resent after a later 7-chunk 0x08
bundle was complete (200+ ms); control also in_world. Effect present after resend. Pictures
trial-spawn-*-before.png / -after.png (A before B enters and 5 s after resend), logs trial-spawn-*.

### Case 2 — stop list when B leaves, one middle chunk (stoplists, peer 27000, delay 200 ms)

| Trial | Withheld | Later 0x08 complete | Resend sent | in_between / bundles | A picture 5 s after |
| --- | --- | --- | --- | --- | --- |
| stoplist-1 | chunk 1/3 env 1774 msg 1712 rel 1712 at 02:49:16.4056 | state 7 at 02:49:16.5374 | env 1784 at 02:49:16.7399, after_complete 202 ms | 8 / 1 | B gone |
| stoplist-2 | chunk 1/3 env 1749 msg 1688 rel 1688 at 02:52:21.7771 | state 7 at 02:52:21.9880 | env 1759 at 02:52:22.1909, after_complete 202 ms | 8 / 1 | B gone |
| stoplist-3 | chunk 1/3 env 1781 msg 1719 rel 1719 at 02:54:25.5328 | state 7 at 02:54:25.7166 | env 1791 at 02:54:25.9259, after_complete 209 ms | 8 / 1 | B gone |
| stoplist-control | none | none | none | none | B gone (5 s after leave) |

Case 2: after the stop-list middle chunk was withheld, a later state 7-chunk 0x08 bundle went out
completely 200+ ms before the resend; A's before picture shows B near the gate and after picture
shows the old place empty in 3/3; control also gone. Effect present after resend. Logs
trial-stoplist-*; pictures trial-stoplist-*-before.png / -after.png.

### Case 3 — remote create record 90, one chunk (remote90, peer 27000)

| Trial | Withheld | Later 0x08 complete | Resend sent | in_between / bundles | A after picture |
| --- | --- | --- | --- | --- | --- |
| remote90-1 | chunk 0/1 env 1597 msg 1539 rel 1539 at 03:11:54.9675 | state bundle 7 chunks complete at 03:11:55.0086 | env 1611 at 03:11:55.2675, after_complete 259 ms | 13 / 7 | B visible with nameplate |
| remote90-2 | chunk 0/1 env 1620 msg 1561 rel 1561 at 03:14:50.5787 | complete at 03:14:50.6233 | env 1634 at 03:14:50.8801, after_complete 256 ms | 13 / 7 | B visible with nameplate |
| remote90-3 | chunk 0/1 env 1611 msg 1553 rel 1553 at 03:17:41.9528 | complete at 03:17:42.0008 | env 1627 at 03:17:42.2538, after_complete 253 ms | 13 / 7 | B visible with nameplate |
| remote90-control | none | none | none | none | B visible (control) |

Case 3: after record 90's only chunk was withheld and a later state 7-chunk 0x08 bundle was
complete 200+ ms before the resend, A's before picture (alone) and after picture show B with
nameplate in 3/3; B itself entered in_world 38.1, 39.3, 38.9 s (control 39.0 s). Effect present
after resend; logs trial-remote90-*; pictures trial-remote90-*-before.png / -after.png.

### Conclusion

All three cases: the effect is present after the withheld chunk is resent, with a later 0x08
bundle completely sent before the resend (200-259 ms after the logged complete time; in-between
counts 27, 8 and 13 respectively, all listed in trial-*-world.log). The client reorders or
tolerates the late old reliable 0x08; the static queue-blocking hypothesis is ruled out for these
three tested cases only, not for other chunk types or the loading stuck. Result confirmed.
The throwaway server edits (`withheld.rs` and the outbound/main hooks) are not in origin/main. One transient trial of remote90-1 hung at A's enter before B was
started and was rerun; no crash or dump.

## Not tested

- Cases where the withheld chunk IS preceded by no later complete 0x08 (our switch waits for the
  later complete bundle by design; every trial has one).
- 0xa4 or a chunk of another chunked bundle (only if case 1 or 2 failed; both passed, so not run).
- Actor-slot probe: the probe binary at reverse/everfall-probe/target/release is from 24/12 and
  reports "unknown command actor-slots"; EAC was absent, no probe attached.
- Stock client, network packet loss in the real sense (switch drops one send in server output),
  or crash behavior.
