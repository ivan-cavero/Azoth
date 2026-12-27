---
id: run-20261227-login-owner
date: 2026-12-27
title: Give each efm client its own login turn deterministically
result: confirmed
build: b3350f27f79b9849cca745ce5060e0dfc5ea4d4b6dc4040f8823a956000bdcc2
client: private-patched
server: a5efd6be97deb508b63e127deb9a0af9835c53f3bc546f050607f85d3d3a2f6f
folder: .azoth/logs/runs/run-20261227-login-owner
findings: []
---

## Question

Characters differed after the login race fix, but in 4 of 6 fresh A+B pairs they were
swapped (A got instance 2, B instance 1), and restarting B announced turn 2 and took the
character A used. Make each client get its own character every time.

## Setup

New detached worktree at origin/main 68df2be7 (`...\worktree\b4c77a\login-owner`).
D:\Dev\Azoth read-only; no live clients/services; only the platform/client-manager workspace
was touched. Debug efm.exe SHA-256 5663d63b...; worldd built from the same tree for the record
SHA-256 a5efd6be... (not run). client: private-patched is the schema value; no client started.

## Result

### Choice (c): efm launches one at a time and waits for that turn to be claimed

- \`efm start X\` clears any leftover numeric turn files, writes X's turn (A=1, B=2...),
  launches X, and waits until the gateway removes that file at the title-screen token
  exchange (45 s limit). Only then does \`start\` release the manager lock and the next
  client launch. One turn exists at a time, so whichever client requests first is its owner.
- **Time added:** recorded launch-to-/tokens is 12.0-17.0 s (A 14.9-17.0 s, B 12.7-14.7 s,
  B restart 12.1-16.6 s). Recorded launch spacing was 2.2-2.3 s; waiting for the first
  turn therefore adds about 13 s to the second launch (and \`efm start X\` itself now
  returns after ~13-17 s). Cap is 45 s (>2.5x the slowest recorded 17.0 s).
- **Client that never reaches login:** after 45 s \`start\` clears its turn,
  closes the launched client and returns
  \`login_timeout: client X did not claim login turn N within 45 s; its turn was cleared so
  the next client cannot take it; the launched client was closed\`, exiting non-zero.
  Closing prevents a late login without a turn (which would fall back to instance 1).
- **Why not (a) caller TCP port -> PID:** Caddy terminates TLS and proxies to the gateway
  from its own connection; recorded requests carry no X-Azoth-Instance and only
  X-Forwarded-For: 127.0.0.1 (no source port). Passing the port needs a Caddyfile
  header_up addition and a gateway TCP-port->PID lookup (Windows table/new API) that does
  not exist, plus announcing the PID in the turn. More moving parts, none proven live.
- **Why not (b) per-client request/profile field:** recorded /tokens request has no
  per-client header; launch args are only +lc_listWorlds and -logfile; TEMP/TMP differ per
  slot but do not appear in requests; clients share one saved login/fallback token. Own
  saved token needs APPDATA/LOCALAPPDATA isolation and pre-seeding (first login still
  unnamed); own host/port needs multiple gateway endpoints/config; all larger or
  unproven without a live client.
- **Why (c) wins:** uses the existing turn file and manager lock; no gateway, Caddy or
  launch-argument change; only adds a bounded wait. Reversed start order, leftover turn,
  restart of one client and simultaneous starts are deterministic.
- **Gateway before launch (review correction):** \`start\` checks that the gateway answers on
  port 8080 before launching and fails fast with
  \`gateway_down: the gateway is not running on port 8080; run \`efm services start\` first\`.
  A gateway restart during the wait leaves the turn file for the new gateway to claim; if it
  stays down the wait still ends at the 45 s limit.
- **Review correction on the test claim copy:** \`claim_oldest\` now mirrors the gateway's
  freshness (300 s), instance >= 1 filter and claim mutex, and names the gateway function it
  copies (\`server/crates/everfall-gateway/src/identity.rs::take_announced_login\`). It can
  still drift if that function changes without this copy.

## Tests

Synthetic turn tests in \`platform/client-manager/src/turn.rs\` (gateway oldest-turn claim
simulated):
- \`reversed_order_still_gives_each_slot_its_own_turn\`: B first -> turn 2, A -> turn 1.
- \`a_turn_left_by_a_client_that_never_started_is_not_taken_by_the_next\`: stale turn 1 is
  cleared; B claims 2, not 1.
- \`a_client_that_never_claims_times_out_clears_its_turn_and_the_next_still_owns_itself\`:
  timeout message, file cleared, next B gets 2.
- \`restarting_one_client_while_the_other_plays_keeps_its_turn\`: A=1, B=2, B closed and
  restarted -> B=2, A unaffected.
- \`two_clients_started_at_once_get_their_own_turn_100_times\`: 100 rounds of concurrent
  start calls under the one-at-a-time gate -> A=1 and B=2 every round.

Commands in \`platform/client-manager\`:
- \`cargo fmt --check\`: exit 0.
- \`cargo clippy -j 4 --all-targets -- -D warnings\`: exit 0.
- \`cargo test -j 4\`: 123 passed, 0 failed, 5 ignored (unit) and 15 passed, 0 failed
  (e2e).
- \`tools\blood.ps1 records check\`: ok; \`tools\blood.ps1 checks all\`: all ok.
Exact check output is in \`.azoth/logs/runs/run-20261227-login-owner/checks.txt\`; choice
notes in \`notes.txt\`.

## Pending update

`research/pending/gateway-identity-fallbacks.md` notes deterministic turn ownership and
that a title-screen return with no turn still uses the shared fallback token / lowest free
lease slot (it can still swap or duplicate); gateway per-caller identity fallbacks remain
## Files

- \`platform/client-manager/src/turn.rs\` (new: turn announce/cleanup/wait + tests)
- \`platform/client-manager/src/client.rs\` (start uses Turns, waits for claim, clears on
  launch/log failure)
- \`platform/client-manager/src/main.rs\` (module + login_timeout error note)
- \`research/pending/gateway-identity-fallbacks.md\`
- this run, notes.txt, checks.txt

## Not tested

- No live clients or services (D:\Dev\Azoth read-only): \`efm start A B\`, then B close and
  \`efm start B\`, were not run. The gateway/Caddy/server workspace was not changed.
- Live test required: 6 pairs started together, each with its own character (A=11111111,
  B=0a3b7422), then close B and \`efm start B\` while A plays; B must get 0a3b7422 and no
  duplicate loop; also test a never-login client timing out and next start.