---
id: finding-2026-12-25-shot-field-meanings
date: 2026-12-25
title: The shot body has origin, direction, ray impact, three actor identities and profile/action/event ids
status: current
replaced_by:
evidence: [decompile]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x635, 0x63d]
functions: [0x14256d960, 0x145bfcd10, 0x145bf26e0, 0x1425785b0, 0x145c825e0, 0x145bdeda0, 0x1417123f0, 0x14162f640, 0x14031eb80]
cards: [msg.action-list-receive-input-from-client]
runs: []
source: .azoth/tmp/prioridad/disparos.md round 2 (static analysis of build 30fe6461)
---

## Measured (writer flow in 0x14256d960, 0x1425785b0 and 0x145c825e0)

- +0x10 is the start point of both rays (vector[0] after 0x145bf26e0).
- +0x20 is the unit direction: normalize(vector1 - vector0), then rewritten to normalize(candidate point - +0x10)
  when a target candidate is found.
- +0x40 is the world impact point of the simple ray (0x1425785b0), filled only on a hit.
- +0x30 is the candidate offset vector (candidate point minus property vector, xmm9 - xmm6); it is not proven
  to be a surface normal.
- +0x70 group is the shooter identity (raw16 + actor id word0 from actor+0x60); +0x98 group is the actor hit by the
  simple ray (plus a local key); +0xc8 group is the aim candidate actor and its object id. If the groups differ,
  +0x20 and +0x30 point to the candidate while +0x40 and +0x98 point to the ray hit.
- +0x50/+0x60 is a 16-byte identity plus u32 resolved by name via 0x14031eb80 (candidate attack/script, type not
  proven). +0x110 is the RangedAttackData profile key (vtable+0x300 lookup); +0x10c is an attack/action id with a
  weapon-type fallback; +0x114 is an action/event id. +0x108 is an event float (not named loaded ammo).

## Inferred

The server should use +0x10 and +0x20 as geometry claim and +0x110 to check the ranged profile; +0x40/+0x98/+0xc8
are client hints, not authoritative damage. +0x30 must not be read as a normal until live confirms.

## Not known

Whether +0x30 is ever a normal in a normal shot; which object +0x50/+0x60 names; exact semantic split of
+0x10c/+0x110/+0x114 per weapon/attack; whether +0x80/+0xa8/+0xd8 raw16 is the complete actor identity.
