---
id: run-20261225-new-character-id-gateway-tests
date: 2026-12-25
title: Gateway queue keeps the requested new CharacterId and world through token refresh
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: stock
server:
folder: .azoth/logs/runs/run-20261225-new-character-id-gateway-tests
findings: [finding-2026-12-25-new-character-prologue-live]
---

## Question

After the live new-character bug (queue token and refresh returned the old 11111111-... id and
world ...0001 everfall while LoginQueueRequest carried 33333333-...), does the gateway use the
requested CharacterId and world on queue/token and refresh, and does world registration keep the
requested new id?

## Setup

- Source and gateway tests only; no client or service restarted.
- `everfall-gateway`: queue parses `LoginQueueRequest.CharacterId` and `WorldId`; world id
  selects a registry world when present, otherwise the region-selected gateway world; issued
  ticket identity is kept in memory per gateway process for refresh. Missing CharacterId keeps
  the old per-instance fallback.
- `everfall-world` test uses the synthetic V3 registration request with the new 3333... UUID.

## Result

- `cargo clippy -p everfall-gateway -p everfall-world --all-targets --all-features -- -D warnings`
  from `server/`: clean.
- `cargo test -p everfall-gateway -p everfall-world` from `server/`: all green (gateway 38 tests,
  world lib 88, post_registration 44, all other suites ok; output in
  `.azoth/logs/runs/run-20261225-new-character-id-gateway-tests/cargo-test.txt`).
- New tests:
  - `tests::gateway::queue_uses_the_requested_new_character_and_world`: initial and refresh return
    33333333-... and windsward, not 11111111-....
  - `tests::gateway::queue_without_a_requested_world_uses_the_gateways_region_world`: empty
    WorldId uses Monarch's Bluffs for pdx-prod and keeps the new CharacterId.
  - `a_new_characters_registration_uses_its_own_character_id`: world registration answer carries
    33333333-..., not 11111111-....

## Not tested

- Live client rerun; gateway was not restarted.
- No persistence: create/getlogininfo/delete and character state still need a store; ticket cache
  is in-memory only.
- FTUE world/queue selection, prologue steps and objective tracking remain pending.
