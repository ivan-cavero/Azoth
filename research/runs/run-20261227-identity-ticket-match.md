---
id: run-20261227-identity-ticket-match
date: 2026-12-27
title: Does the game send its queue ticket id back in the V3 registration?
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 2ddb8a35f741407f5fa9d6113475408323495236082a48291f2fa56d8838607f
folder: .azoth/logs/runs/run-20261227-identity-ticket-match
findings: []
---

## Question

Does the game send our queue ticket id back in its V3 registration? Entries: A, then B, then A
again as a fresh process after closing to the menu. Conclusion one of: initial, refreshed, none or mixed.

## Setup

- Built character-identity worktree (HEAD e0d8c631; that local commit and its identity
  code changes are not in origin/main):
  gateway release SHA-256 a59bc9c829cfcd7f5300ae39749e134ad794cc0caca2d37df03feda723b98ac3,
  worldd SHA-256 2ddb8a35f741407f5fa9d6113475408323495236082a48291f2fa56d8838607f.
  Originals backed up here: gateway 8f837ca5..., worldd 9c0699b1....
- Gateway compile-time repo root is the worktree, so a junction
  worktree\.azoth\gateway -> D:\Dev\Azoth\.azoth\gateway was made for the live gateway data
  (to remove afterwards, target untouched).
- Both servers replaced in D:\Dev\Azoth\server\target while services were stopped; both
  EVERFALL_IDENTITY_COMPARE and EVERFALL_IDENTITY_DIAGNOSTIC set to a free loopback port before
  efm services start.

## Result

Only the `identity-diagnostic:` lines are copied (file identity-diagnostic-lines.txt); no
ticket, UUID, signature or discovery file was printed. All three entries logged elapsed_ms=0
(no timeout, so none of them is a "none" by timeout).

| Entry | UTC | Client / PID | Last state | ticket-match | character-match | world-match | elapsed_ms |
| --- | --- | --- | --- | --- | --- | --- | --- |
| A1 | 03:50:46.8856 | A PID 24184 | in_world | refreshed | yes | yes | 0 |
| B | 03:53:06.7305 | B PID 19016 | in_world | refreshed | yes | yes | 0 |
| A2 (fresh process after menu) | 03:59:18.4820 | A PID 14940 | in_world | refreshed | yes | yes | 0 |

**Conclusion: refreshed.** Every entry (A, B, and A again after A was closed to the menu and
started fresh, PID 14940) sent the queue ticket id back in V3: ticket-match=refreshed,
character-match=yes, world-match=yes. No initial, none or mixed case appeared; elapsed_ms=0
means no timeout.

Gateway data folder: the new gateway log says `listening 127.0.0.1:8080`
with schemas from the worktree `research\schemas\live`, and `identity compare listening
127.0.0.1:61309`; through the junction the live .azoth\gateway data was written during
entries (traffic.jsonl updated and new mock_discovery\20261227-035927-*.json files). Junction removed only, target untouched.

Restore: A and B closed, services stopped, original gateway (8f837ca5...) and worldd
(9c0699b1...) copied back and hashes checked; env vars cleared.

## Not tested

- No timeout repeat was needed (all elapsed_ms=0). A's second entry was a fresh process after
  `efm close A` (from the menu/title), not the same process idle-return.
- Stock client; no other tickets or gateway data inspection.

Note 2026-12-27: entry A2 was a fresh process after efm close A + start A, so 'back to the menu and in again within the same process' was NOT measured; all three entries read refreshed.
