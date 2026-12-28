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

- 2026-12-27 validation ([run](../runs/run-20261227-leave-crash-fix-validation.md)): sim default character
  is now its own third character (not A's), with `--character UUID`; 08d88527 added the duplicate-character
  rule. Sim forced to A's character + real A exercised duplicate close/reconnect (2.07-2.14 s auto retry)
  and ~2.2 s kick loop, no crash; own-character sim 5 rounds; two real + sim 10 min all saw all, no crash.
  Validation required temporary worlds.json all world 001. 6d3296fe later changed duplicate rule to character-only/living-session (sim defaults world 002, --world UUID), live-validated in run-20261227-one-session-per-character; login order fixed 6/6 in run-20261227-login-order-live. Still open: traffic/timing/range exit/clean close comparison for the full checklist.
- 2026-12-27 [three players](../runs/run-20261227-three-players.md) earlier crashed A 4/4 because the sim
  default character equaled A's own; fixed by sim's own default above.
- 2026-12-27: `everfall-sim-client --actions light,heavy,block,aim,shoot,reload` (optional `:MS` and
  `+` chords such as `aim+shoot:100`) sends the measured action bits (AttackPressed only on the edge,
  AttackHeld while heavy, Block held for aim/block); `reload` waits for the automatic reload because the R
  input bit is not proven yet. Empty actions keep idle/walk byte-identical. Unit and loopback tests cover
  parsing, frame edges and an action session; a live real client watching one sim across weapons is still open.
