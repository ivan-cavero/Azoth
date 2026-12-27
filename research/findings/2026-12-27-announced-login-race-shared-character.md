---
id: finding-2026-12-27-announced-login-race-shared-character
date: 2026-12-27
title: Two concurrent title-screen token logins both claimed announcement 1 on Windows, giving both clients Azoth_Dev
status: current
replaced_by:
evidence: [static-data, inference]
builds: []
wires: []
functions: []
cards: []
runs: [run-20261227-instance-character]
source: .azoth/gateway/traffic.jsonl.1, world slices, run-20261227-instance-character
---

- All five shared-character crashes had both clients register
  `11111111-1111-1111-1111-111111111111` `Azoth_Dev`; 20 clean cycles had `Azoth_Dev`
  and `0a3b7422-70d3-439f-838b-90f1e1971e2a` `Azoth_Dev_2`.
- Cause: `efm start` wrote `next-logins/1` and `next-logins/2`; both clients exchanged
  tokens at the title screen concurrently in gateway threads; `take_announced_login`
  read the same [1,2] list in both threads and both concurrent Windows `remove_file(1)`
  calls returned Ok (measured 1764/2000), so both callers got announced instance 1.
  `reserve` accepted "1" for both -> historical persona -> seed character 1.
- Fix: serialize `take_announced_login` with `ANNOUNCED_LOCK: Mutex<()>` in
  `server/crates/everfall-gateway/src/identity.rs`; concurrency test failed [1,1]
  before fix and passes [1,2] after.
- Fallbacks still present in gateway: `persona_for_instance(None)` and
  `character_for_instance(None)` map to historical persona / character 1;
  `request_instance`/`credentials` default to historical persona; `queue_fields` and
  `getlogininfo_doc` fall back to first ACTIVE/first world and Azoth defaults.