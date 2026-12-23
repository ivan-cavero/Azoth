---
id: pending-actor-guid-validation
title: Reject actor GUIDs that the client cannot load
area: server-core
priority: normal
state: blocked
blocked_by: pending-actor-guid-black-load
system:
sources: [docs/archive/logs/status.md:45, research/docs/state-application.md:87]
---

Finished when `everfall-worldd` refuses a bad GUID at start, with a test.

## Notes

- Reject or warn on GUIDs outside the observed working form (byte 8 in 0x80..0xbf, last byte not 00) once the byte test confirms it. State when collected: STATUS says validation is not implemented; it depends on the pending byte test. (`docs/archive/logs/status.md:45`)
- Working GUIDs so far have byte 8 in 0x80..0xbf. The caution is documented but not enforced in the config parser. State when collected: Stated as not implemented; it should wait for the one-byte test that identifies the real rule. (`research/docs/state-application.md:87`)
