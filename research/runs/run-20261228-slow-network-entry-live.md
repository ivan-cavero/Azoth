---
id: run-20261228-slow-network-entry-live
date: 2026-12-28
title: Live validation of slow network entry (delayed handshake and long cuts)
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: b9081409d3f6e974ef0d82146c3a7498883b23c4a53292082406e41f6b0b4fbc
folder: .azoth/logs/runs/run-20261228-slow-network-entry-live
findings: []
---

## Question

Does the slow-network entry rule (answer every datagram with a connect request before V3,
up to 16 per connection; after V3 one per second) let a real client enter after a delayed
first handshake (0 ms once, 1 s twice, 4 s twice), return in the world after a 15 s cut
(twice) and 30 s cut (once) without the menu, let A see B leave and come back once after
B's 15 s cut, and resume after a 5 s cut without a new session?

## Setup

- Worktree %USERPROFILE%/.local/share/opencode/worktree/b4c77a/long-cut (origin/main
  43703b60 + uncommitted reviewed changes), not edited. Built with own target
  %TEMP%/opencode/target-long-cut-live; binary SHA-256
  b9081409d3f6e974ef0d82146c3a7498883b23c4a53292082406e41f6b0b4fbc
  (saved long-cut-worldd.exe).
- **Two server builds.** d0 to s5 ran on b9081409, where the bound of 16 replies had no fallback.
  d1c, c15d and c15e ran on 8e1860f4ec9fe0660aeaaa4fee42095de527a98949048980ba437fd9bc899826
  (saved long-cut-current-worldd.exe), which has the merged rule: one reply per second after the
  bound. Inferred from the server restart at 06:03:12, after that file was built at 06:00:53, and
  from its log text; the running process was not hashed. Both builds behave the same below 16
  replies, and no trial passed 11. The `bound=0` metric searched only for the older build's text.
- One/two real clients; EAC absent; no firewall or system changes; no commits; no agents.
  relay-live.ts on 127.0.0.1:9100 -> world 9000 with delay hold, global cut, or keep-one cut;
  services started with AZOTH_REP_ADDRESS=127.0.0.1:9100.
- Per trial: trial-<label>-world.log, -metrics.txt, -relay.log, -control.json, pictures and
  status/players text. Client Game.logs saved where useful. Per-trial results were appended
  to this record with NEXT as the run went.
- Time to world = efm status stage in_world. After a cut that is up to 40 s later than playable:
  see the diagnostic trials. For cuts also report server
  registration and client Game.log InGame where extracted. 30 s trial monitor shell hit
  its tool timeout after cut ended; relay cut and logs were complete and the result was
  reconstructed from world.log/Game.log (cut end 05:18:30.553; no new session through +120 s).

## Result

### Trial table

| Trial | Case | Result | Time to world | Connect requests (total / max per conn) | Connect replies (total / max per conn) | V3 | Sessions | Actors |
| --- | --- | --- | --- | --- | --- | ---: | ---: | ---: |
| d0 | delay 0 ms | pass in_world | 22.7 s enter->world | 3 / 3 | 2 / 2 | 1 | 1 | 1 |
| d1a | delay 1 s #1 | pass in_world | 26.4 s enter->world; 10.3 s release->world | 10 / 10 | 9 / 9 | 1 | 1 | 1 |
| d1b | delay 1 s #2 | pass in_world | 25.1 s enter->world; 9.2 s release->world | 8 / 8 | 7 / 7 | 1 | 1 | 1 |
| d1c | delay 1 s #3 | pass in_world | 29.3 s enter->world; 12.9 s release->world | 10 / 10 | 9 / 9 | 1 | 1 | 1 |
| d4a | delay 4 s #1 | pass in_world | 28.0 s enter->world; 9.3 s release->world | 12 / 12 | 11 / 11 | 1 | 1 | 1 |
| d4b | delay 4 s #2 | pass in_world | 28.0 s enter->world; 9.3 s release->world | 12 / 12 | 11 / 11 | 1 | 1 | 1 |
| c15a | 15 s cut #1 | pass, auto-return no menu, same char/pos/gear | 41.72 s cut end->in_world (server reg 0.10 s; client InGame 1.41 s) | 13 / 10 | 11 / 9 | 2 | 2 | 2 |
| c15b | 15 s cut #2 | pass, auto-return no menu, same char/pos/gear | 41.92 s cut end->in_world | 13 / 10 | 11 / 9 | 2 | 2 | 2 |
| c15d | 15 s cut #3, a picture each second | pass, auto-return | efm at about +43 s; client InGame 1.28 s | 13 / 10 | 11 / 9 | 2 | 2 | 2 |
| c15e | 15 s cut #4, pictures and keys | pass, auto-return; **player walks at +5.2 s** | efm 43.24 s; world on screen 5.15 s; client InGame 1.32 s | 13 / 10 | 11 / 9 | 2 | 2 | 2 |
| c30 | 30 s cut | **did not return**; error 55 popup in-game 2.47 s before cut end; no new session through +120 s | n/a | 3 / 3 | 2 / 2 | 1 | 1 | 1 |
| s3 | 15 s cut on B, A stays | pass; A same pid/alive in_world; B leave once/return once; no duplicate | B 41.75 s cut end->in_world; B server reg +1.96 s; A sees B re-enter +7.08 s | 18 / 12 | 15 / 11 | 3 | 3 | 3 |
| s5 | 5 s cut | pass, same session; no new session/V3/closed | 0.133 s cut end->resumed | 3 / 3 | 2 / 2 | 1 | 1 | 1 |

- **Maximum connect requests seen: 12 on one connection** (d4a, d4b, and B's reconnect in
  s3), 4 below the 16 bound (12/16). Maximum connect replies on one connection: 11,
  5 below 16. Bound verdicts logged: 0 in all trials. Total requests in one trial peaked
  at 18 across three connections in s3 (A 3, old B 3, new B 12).
- Cases where requests=replies+1 are envelope 2 containing two connect request records;
  the rule answers datagrams (the first record per datagram), so 12 request records in 11
  connect-request datagrams produced 11 replies. No datagram was left unanswered before V3.

### Step 1: delayed first handshake (all pass to IN THE WORLD)
- 0 ms: in_world in 22.7 s from enter; max 3 requests.
- 1 s twice: in_world in 26.4 s and 25.1 s from enter (10.3 s and 9.2 s from release);
  requests 10 and 8; requests 10, 9 and 7 replies.
- 4 s twice: both in_world in 28.0 s from enter (9.3 s from release), not left loading;
  requests 12 each, replies 11 each. Time to enter includes loading; max 12 of 16.
- All five left the same character, actor events 1, sessions 1, V3 1; pictures saved.

### Step 2: real cuts (15 s x2 pass; 30 s does not auto-return)
- c15a: cut 05:05:29.763..05:05:44.781; old session Closed at 10 s; new REP connected
  05:05:44.873, V3 answered 05:05:44.886 (0.10 s after cut end), client InGame 05:05:46.191;
  efm stage in_world 41.72 s after cut end. Same character 11111111-1111-1111-1111-111111111111;
  actor changed on new session (old 0011223344557677... -> 0011223344556677..., sessions 2,
  V3 2). No menu lines in Game.log. Position before [9344.006,2785.961], after
  [9343.984,2786.006] (~0.05 m); same gear (pictures).
- c15b: cut end to in_world 41.92 s; same character; position before [9344.071,2785.826],
  after [9343.984,2786.006] (~0.20 m); gear identical in before/after pictures
  (trial-c15b-before.png / trial-c15b-after.png: horned helm, green round shield, armour,
  sword on back, same place); no menu lines; sessions 2, V3 2, actors 2, Closed 1.
- c30: cut 05:18:00.531..05:18:30.553; old session Closed 05:18:10.488; client new REP
  started 05:18:12.539 during cut and timed out with connection_rep_registration_timeout
  (error 55 popup from in-game) at 05:18:28.085, 2.47 s BEFORE cut end; shouldRetry=false;
  no new session/registration through +120 s, peers=0. Requests 3, replies 2, V3 1,
  sessions 1, actors 1, Closed 1. The client never got a chance to run the pre-V3 reply
  rule because DTLS handshake could not complete before cut end (wait 18 s > 15.5 s timeout).

### Diagnostic trials c15d and c15e: when is the player really back?

Offsets are from the end of the cut as the script saw it (`cut_end_utc`; the relay logged its own
cut end 10 ms later in c15e). The Game.log, world log, relay log and script use the same computer's clock.

| c15e, 2026-12-28 UTC | Offset | Source |
| --- | ---: | --- |
| Cut ends 06:10:04.942 | 0 | timeline |
| Server answers the registration 06:10:05.012 | +0.07 s | world log |
| Client state InGame 06:10:06.263 | +1.32 s | Game.log |
| Last picture with the loading screen 06:10:09.049 | +4.11 s | pic-04 |
| First picture of the world, with the HUD 06:10:10.091 | +5.15 s | pic-05 |
| Key W sent for 400 ms 06:10:10.157 | +5.22 s | timeline |
| Player seen running 06:10:11.242; place moved 2.25 u in 0.9 s | +6.30 s | pic-06, timeline |
| `worlds.override.json` read 06:10:47.158 | +42.22 s | Game.log |
| efm says in_world | +43.24 s | timeline (one sample per second) |

- **Measured: the player is playable about 5 s after the cut, not 42 s.** All three keys (+5, +10
  and +20 s) moved the character 2.24 to 2.25 u. The server adopted the moves (0 held, 0 violations),
  and efm still said loading_world each time.
- c15d: same shape (InGame +1.28 s, efm in_world between the +42 and +43 s samples). Its script left
  the elapsed times empty and sent no key, so it says nothing about control.
- **Measured: why efm is late.** `platform/client-manager/src/progress.rs` calls a client in_world at
  the first `worlds.override.json` line after InGame. On a first entry the client reads that file
  6.7 to 8.7 s after InGame. After a reconnect the next read came 60.1 s after the previous read in
  5 of 5 returns (c15a, c15b, c15d, c15e, s3 B), whenever the player had come back. In s3, A, which
  stayed in the world, read it again 59.8 s after its previous read too.
- Inferred: that later read is a 60 s refresh of the world list and not the end of loading. The code
  that starts it was not read.
- So the +41.7 to +41.9 s of c15a, c15b and s3 B are when efm noticed, not when the player was back.
  Their InGame was +1.41, +1.23 and +3.13 s; the end of their loading screen was not photographed.
  First-entry times (d0 to d4b) use the first read and are not affected.
- Tracked in [efm-in-world-late-after-reconnect](../pending/efm-in-world-late-after-reconnect.md).

### Step 3: B cut 15 s while A stays
- A pid 11204 same before/after, running true, stage in_world throughout; no crash.
- Server old B Closed at 05:37:46.687 (10 s into cut) and sent remote-actor leave to A;
  B new REP connected 05:37:53.855 (1.94 s after cut end 05:37:51.912), V3 answered
  05:37:53.867 (+1.96 s), A saw remote-actor enter once at 05:37:58.988 (+7.08 s);
  B status in_world at +41.75 s. Same B character id 0a3b7422-70d3-439f-838b-90f1e1971e2a;
  new actor 0011223344556677... (old 0a1b2c3d...); sessions 3, actors 3, V3 3, Closed 1.
- Pictures: trial-s3-before.png (B Azoth_Dev_2 visible by A), trial-s3-during.png (B gone),
  trial-s3-after.png (B present once, one nameplate, no duplicate); trial-s3-B-after.png.

### Step 5: 5 s cut
- Cut end to first resumed inbound datagram 0.133 s; same PID 19124, stage in_world,
  same character, position [9343.984,2786.006] before and after; no new session/V3/Closed
  after cut; requests 3, replies 2, V3 1, sessions 1, actors 1.

### Notes
- No crash and no duplicate occurred; all requested trials ran.
- 30 s cut is the only failing case: fix handles the post-cut queued requests, but the
  client times out WaitingForREPConnection before the cut ends. Needs a separate client or
  retry-after-timeout decision.
- Bound 16 was not approached: max requests 12 (4 spare). Replies max 11 (5 spare).

## Not tested

- Delays between 1 and 4 s; cuts between 15 and 30 s (where the 15.5 s client timeout meets
  cut end); client retry/menu after error 55 on 30 s; firewall/OS changes.
- Gear item-by-item server data; gear checked visually in pictures and character id/position
  from status/players. 30 s has only before picture (no return).
- Moving after the return in c15a, c15b, c15d and s3 (only c15e sent keys).
- The rule at its bound of 16: no trial reached it. It is covered by tests only.
