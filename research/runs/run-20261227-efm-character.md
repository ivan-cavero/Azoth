---
id: run-20261227-efm-character
date: 2026-12-27
title: Make efm enter report and verify the character the server registered
result: confirmed
build: 64c739c2dc7d461285bc093b3593cd0907a5d27c222a65cef43fb4d156d0128b
client: private-patched
server: dffc05c4f3d85608997a7ce736829de6c67892b997949deb3c2519b26c15a89d
folder: .azoth/logs/runs/run-20261227-efm-character
findings: []
---

## Question

Make \`efm enter X\` report the character that really entered (name and id), from the server's
registration rather than what efm expected; validate it against X's expected character and
other live clients; show the character of clients in the world in \`efm status\`; record
the gateway fallbacks as one ranked pending item without changing them.

## Setup

New detached worktree at origin/main adfff0ab
(\`...\worktree\b4c77a\efm-character\`). Workspace touched: \`platform/client-manager\` only;
no new dependencies, no game clients, no live services; D:\Dev\Azoth read-only.
Debug efm.exe SHA-256 a7fed95a...; worldd built from the same origin/main tree for the
record SHA-256 dffc05c4... (not run). client: private-patched is the schema value; no
game client was started.

## Result

### Source and tie

- Source is the world log line \`registration answered: character_id=<UUID> ... (peer
  127.0.0.1:<port>)\` (worldd inbound.rs). It is the character the server answered for
  that DTLS/REP peer session. Gateway values are only what efm expected; not used as truth.
- Tie to the right client: each running client PID -> its single local UDP game port
  (\`ports::game_exclusive\`, 27000..27100, owned only by that PID). World log lines carry
  the same local port in \`(peer 127.0.0.1:<port>)\`. The parser matches lines by port, so
  A and B entering in the same second stay separate even when logged out of order.
- Name: the name the server showed for that character in a \`remote-actor enter ... name=\`
  line when present; otherwise the same local table as \`everfall-identity\` maps the
  registered UUID to \`Azoth_Dev_N\` (16 local characters), and unknown is \`Unknown\`.
  The table is copied into efm to avoid adding a dependency.
- Old runs: a new \`everfall-worldd listening on ...\` line clears players from the
  previous run; \`Connected\` also starts a fresh player for that port. A previous run's
  registration cannot be reported for the current client.
- Cannot be told: if X has no exclusive local game port -> error "cannot tell which game
  port client X uses"; if the current log has no registration line after X's Connected ->
  "cannot tell what character client X entered as: no registration answered line for peer
  port N". \`efm enter\` fails non-zero with that clear error; \`efm status\` shows
  \`"character": null\` for an in-world client.
- Status: for a running client whose progress stage is InWorld, \`efm status\` adds
  \`"character": {"name": ..., "id": ...}\` (or null when unknown).

### Validation and prints

- Good \`efm enter B\` (B registered Azoth_Dev_2 and A is Azoth_Dev): exit 0, stdout
  \`{"character":{"id":"0a3b...","name":"Azoth_Dev_2"},"result":"In the world 52.0 s after
  launch as Azoth_Dev_2 (0a3b...). A message may still be open, look at ...png"}\`.
- A different character without a live duplicate (for example the created 4444... from a
  saved character, or B taking A's character after the one-session rule closed A) is a
  warning: exit 0, \`result\` contains \`Warning: character mismatch: ...\`, and stdout adds
  \`"warning":"character mismatch: ..."\`. This avoids a false failure when the user
  legitimately creates or chooses another character.
- Duplicate still fails: two live clients with the same character exit 1 with
  \`duplicate character: client B entered as ...\`, naming the expected character when it
  differs and the other live client. Cannot tie prints the two errors above (game port
  missing/multiple/shared, or no current registration line).
- \`efm status\` in world prints the client's \`progress\` plus
  \`"character":{"id":"1111...","name":"Azoth_Dev"}\`; in good two-client case A shows
  Azoth_Dev and B Azoth_Dev_2. If character unknown while InWorld, \`"character":null\`.
  \`result\`, \`progress\` and the other existing JSON fields are unchanged; \`character\` and
  \`warning\` are additive.

### Gateway fallbacks (unchanged, one pending item)

\`research/pending/gateway-identity-fallbacks.md\`, ranked by harm:
1. no known identity -> instance 1 persona/character (persona_for_instance/character_for_instance,
   request_instance, credentials default); should require known identity or return its own
   distinct identity/error.
2. missing CharacterId in queue -> seed character for instance; should require/validate explicit
   CharacterId or clear error.
3. unknown world/region -> first ACTIVE/first world/Azoth defaults (queue_fields,
   getlogininfo_doc, worlds_for_region); should resolve explicitly or return clear error.

### Tests and checks

- Synthetic log tests in \`platform/client-manager/src/server.rs\`: two entries close
  together (ports swapped in log order), both clients on same character (duplicate names
  both), old log from previous run (old swapped registrations then new listening line and
  only current A; B not old), untied port and missing registration; plus one-session-rule
  Closed-before-registration mismatch warning, reconnect from same/another port and menu
  reentry, and created-character warning. Character mapping and messages tested in
  \`character.rs\` (16 unique table entries, expected ids A/B, mismatch warning, duplicate
  error).
- \`cargo fmt --check\` exit 0.
- \`cargo clippy -j 4 --all-targets -- -D warnings\` exit 0.
- \`cargo test -j 4\` -> 118 passed, 0 failed, 5 ignored (unit) and 15 passed, 0 failed
  (e2e).
- \`tools\blood.ps1 records check\` and \`tools\blood.ps1 checks all\` exit 0.
- Review parser over real \`.azoth/logs\`:
  - Bad 2026-12-26 21:16Z pair \`run-20261226-forced-kill-returns/1a2-world-slice.log\`
    before closes: both A and B report duplicate Azoth_Dev (B also expected Azoth_Dev_2),
    3.5 ms / 1.0 MB prefix. Same for setup \`crash-M2-SETUP-world-slice.log\` (3.1 ms).
  - Good pairs \`trial-realB-T1/T6-world.log\` and \`trial-baseline-1-world.log\`: A
    Azoth_Dev, B Azoth_Dev_2 with no warning (16-22 ms each, 6-7 MB).
  - Old-port good log \`run-20261226-idle-reentry/world-clean-2actor-run.log\` with A
    54520 and B's reconnected port 51042: A Azoth_Dev and B Azoth_Dev_2, no warning
    (80 ms, 25.3 MB).
  - Created character 4444... in \`run-20261225-new-character-id-live/46-worldlog-session.log\`:
    A warning mismatch (Azoth_Dev expected), not failure.
  - Large 30.6 MB / 267k-line \`run-20261226-live-reentry/world-before-3actor.log\`:
    49 ms in one parse, process peak working set 38.9 MB. 28.0 MB soak log: 73 ms.
  - Concurrent append test: 500 parses while writer added 1000 lines without error;
    50 reads of the live \`.azoth/logs/world.log\` while the other agent restarted/wrote it
    succeeded. Rust \`println!\` line flush observed 9 bytes present 500 ms before process
    exit; \`efm enter\` reads after InWorld + 60 frames (~1 s), seconds after V3.

## Not tested

- No live \`efm start/enter/status\` against real clients or services (D:\Dev\Azoth read-only
  and other agent using it); Windows PID->UDP port mapping and real world log flush are
  covered by existing ports tests, not by a live entry.
- No change to gateway fallbacks; one pending item created instead.

## Files

- \`platform/client-manager/src/character.rs\` (new)
- \`platform/client-manager/src/server.rs\` (character snapshot, checks, old-run reset, tests)
- \`platform/client-manager/src/input.rs\` (Entered struct, character on enter)
- \`platform/client-manager/src/main.rs\` (enter JSON character, status character)
- \`platform/client-manager/src/app.rs\` (map Entered message)
- \`research/pending/gateway-identity-fallbacks.md\`, this run, evidence.txt