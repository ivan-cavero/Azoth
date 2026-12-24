---
id: finding-2026-12-03-time-messages-shared-host
date: 2026-12-03
title: The 0x1096 and 0x1097 time replies write one shared host, but their units and enum remain unnamed
status: corrected
replaced_by:
evidence: [live, decompile, capture, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: [0x140877280, 0x1416bd7c0, 0x14406f4b0, 0x144072f10, 0x144072fc0, 0x14408d5f0, 0x14408d6b0, 0x14408e9f0, 0x1469e75e0]
cards: []
runs: []
source: research/atlas/meanings.md:4609-4658
---

## The three time messages: what the server must author, and what it cannot (2026-12-03)

**The client asks for its clock once, and the server answers with two messages of the
same component.** Measured, live (Python run `2026-12-03`, `.azoth/logs/runs/run-20261203-python-raw/`):
the client's `0x1098` `TimeComponentServerFacet_SyncToClient` arrives 0.39 s after `InGame`, and
its head carries the client's own `TimeComponentClientFacet` local id `0x93a3e477cb5fd51e`.
The capture answers `0x1096` `SyncTimeChange` and, 9.2 s later, `0x1097` `SyncDayPhase`. Both
reply headers name the same facet, so they must be addressed to it: the 2026-10-13 measurement
in `rep.py` ("the facet target ID couldn't be found", `targetLocalId: 10638597947943539998`)
is what happens when a reply carries the capture session's id instead of the live one.

**Both replies land in ONE shared time host, and that is the measured part worth keeping.**
`0x1097`'s apply handler `FUN_14406f4b0` takes the object at `param+0x20`, resolves the host
through the singleton `FUN_1416bd7c0` (the Context facet map: key = the accessor
`FUN_14408e9f0`, slot array at `+0x1b0`, value at `+8`), and passes the value to
`FUN_14408d5f0`, which stores it at `host+0xe0` and then pushes it to every listener that
comes back from the same accessor. `0x1096`'s writer `FUN_144072f10` does the same resolution
and hands nine `u64` to `FUN_14408d6b0`, which stores them at `host+0x98..+0xd8` of the SAME
`FUN_1406c6ba0()` host. So the two messages are not two independent calendars: they are two
facets writing one host object that the client's clock reads. (The reader confirms the
fourteen-field order: `FUN_144072fc0` -> `FUN_1469e75e0`, an explicit 14-call list.)

**`0x1096`'s `time_of_day` is a 64-bit count and its axis is NOT established.** Measured
value `0b 87 9f b3 34 82 a0 b7` = 830 808 248 302 084 279, one `u64be` through the split
writer `FUN_140877280`. Read as nanoseconds that is 830 808 248.302 s, i.e. 26.3 years. A ns
reading against an epoch near 2000 is the only scale that lands in a plausible range (as
microseconds it is 26 326 years, as 100-ns ticks 263 268 years), and it puts the implied epoch
around `2000-06-02`. That is ARITHMETIC ON AN ASSUMPTION, not a measurement: no symbol, no
second sample and no client-side read of that field was found, and the atlas has already
rejected the 1970/2001/1601 conventions for this byte. So the field stays `layout-only`, with
the ns reading recorded as a hypothesis.

**The `0x14f` counter is on a DIFFERENT axis, and that is measured.** `TimeSynchMsg`'s
48-bit counter reads 155 479.881 s at its first sample in the same session, ≈ 1.80 days; its
own gaps inside the session (103.7 ms, 3.038 s, 3.000 s) match the capture's wall time, so it
advances in real time. It is an uptime-like counter of a different magnitude from
`time_of_day`, and no relation between the two is measured. The earlier atlas note that called
both "independent uptime clocks" stands.

**`0x1097` is head + one `u32`.** `FUN_14408d5f0` writes the single value to `host+0xe0`
and fans it out; only the value `2` has ever been seen, so the phase enum stays unnamed.

**The serving rule, stated only as far as the evidence goes.** Sending the two captured bodies
addressed to the client's own facet is measured to work: the Python replay does exactly that
every second and the client accepts it (`rep.py::maybe_input_response`, and the pair is what
the 1.460 client treats as activity). Authoring a NEW `0x1096` needs the units and the epoch
of `time_of_day`, neither of which is named yet; authoring a NEW `0x1097` needs the phase and
its enum is unnamed too. `0x1098` itself needs no reply at all: it is 16 bytes of head, and the
server's only job is to read its first `u64` and remember it as the reply's target.

## Correction

2026-12-24.

The part about `0x14f` is wrong. Its first two bytes are not a prefix: the body is one u64 big
endian in nanoseconds, and it sets the client's world clock. It is not an uptime counter. See
`finding-2026-12-24-remote-state-clock`. The rest, about `0x1096` and `0x1097`, still stands.
