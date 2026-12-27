---
id: pending-simulated-clients
title: Check simulated players against a real client
area: ops
priority: next
state: open
blocked_by:
system:
sources: [user request 2026-12-26]
---

Finished when one simulated client matches a real one in connection, entry, movement rate, acknowledgements, range
exit, reconnect and clean close, with the differences in traffic and timing written down, and a real client sees it.
Keep server-only load apart from networked player counts. Scaling is in [server-capacity](server-capacity.md).

## Notes

- 2026-12-27 (updated after second FAIL review): one simulated player exists in
  `server/crates/everfall-sim-client` (binary `everfall-sim-client`). All simulated-only
  code lives there: local DTLS client (`SslVerifyMode::PEER`, explicit server public
  certificate `--cert`, loopback check, backend OpenSSL directly), local 0x635 and V3
  registration encoders with opaque 29-byte/32-byte fixture blocks labelled test-use only,
  ACK builder, player and freeze drain. `everfall-net` and `everfall-wire` match HEAD;
  no production crate depends on `everfall-sim-client`. ACKs cover only received envelopes,
  split ranges/bitmaps across datagrams for the server decoder without dropping numbers.
  Registration counts only after a decoded successful 0x03 (empty/short/refused tested).
  Entry needs a coherent ordered 48-fragment spawn bundle (variable outfit/backpack
  lengths) and keyed chunk reassembly. Timeout applies only before entry. Client starts
  at zero yaw/pitch and walks +Y. Freeze options (`--freeze-ms`/`--freeze-delay-ms`)
  stop reading/sending after a remote enter/leave and report queued counts on resume;
  measured on base `530d1f9c` and detached `origin/main` `3cb2b981` (same 75 queued
  datagrams / 45 distinct reliable / 17 state bundles; no reliable loss; origin/main
  resends lower). Automatic tests run worldd derived from the test executable and cover
  enter/walk/leave/return, two players, silence/reconnect, changed outfit/backpack, freeze
  recovery and trust failures. Fresh-target workspace tests: 552 passed. Details and
  commands in `research/runs/run-20261226-simulated-client.md`. Still open: a real client
  must see it; traffic/timing/range exit/clean close must be compared with a real client;
  no load test built.

- 2026-12-27 live ([run](../runs/run-20261227-three-players.md)): real A/B plus everfall-sim-client (origin/main ef7fbf07 without the local musket commit, third actor variant 00112233445576778899aabbccddeeff) entered, stood, walked, left clean, returned and went silent; sim entered 0.48-0.49 s, ~25-40 datagrams/s and 7.0-7.6 kB/s inbound similar to real A; B stayed healthy; A crashed 4/4 after sim leave (offsets 0x1439c7a, 0x7e9578, 0x69df5b0; dumps preserved). Still open.
