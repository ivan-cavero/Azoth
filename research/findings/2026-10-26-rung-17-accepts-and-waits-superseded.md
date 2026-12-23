---
id: finding-2026-10-26-rung-17-accepts-and-waits-superseded
date: 2026-10-26
title: Rung 17: the client accepts the spawn and waits, but this is superseded by the patched result
status: superseded
replaced_by: finding-2026-10-26-rung-17-passed-wall-never-bundle
evidence: [live, decompile, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: [0x1464768a0]
cards: []
runs: []
source: research/atlas/meanings.md:962-1037
---

## Rung 17: the client accepts the record and waits

> **SUPERSEDED 2026-10-26 -- rung 17 is passed.** Everything in this section is
> still true about the run it was measured on, but that run launched the client and
> clicked Play **without the world-phase patch set**. With the patches applied at
> character select, the same build reaches `player spawn succeeds` and `new state
> InGame`. The wall was never the bundle's contents: it was
> `ClientContext::Initialize` self-cleaning because the predicate returned 0, which
> dropped every bundle with `clientContext == nullptr`. Read the section below for
> the diagnosis of the unpatched run, and "Rung 17 is passed, and the wall was never
> the bundle" for the correction.

The open question after the spawn fragments were named was whether the client
**rejects** the captured spawn or **accepts it and waits** for something. The
client's own log answers it, with no probe and no new address: it accepts.

Measured on the 1.460 run in `.azoth/logs/runs/run-20261026-1460-ladder/`:

| Signature | Count | Meaning |
| --- | --- | --- |
| `Failed to unmarshal` | **0** | nothing was rejected as malformed |
| `ValidationError` | **0** | nothing was rejected as invalid |
| `player spawn succeeds` | 0 | the spawn never completed |
| `Errors::connection_player_timeout` | 1 | the failure is a wait that expired |

So the 46,407-byte spawn record was decoded without a single complaint and the
state machine still expired. That is the "accept and wait" branch, and it retires
the line of investigation that looks for a wire field the capture omits: a record
the client parses cleanly is not missing a field it knows how to reject.

Two details from the same log that constrain what comes next.

**The baseline is skipped once and then retried.** At `10:00:13.831`, 20 ms after
`Calling clientContext->Initialize`, the client logs
`HandleUnexpectedMessage skipping ReceiveStateBundle for bundle message due to
clientContext == nullptr`, and at `10:00:14.306` it logs
`ProcessPendingReliableMsgQueue processing 2 messages from m_pendingUnexpectedMsgs`.
The bundle is not dropped; it is deferred past a window where the client has no
context to apply it to. The spawn sends that follow (`seq` 42, 43, 46, 48, 51, 52,
53 of type `0x8`, each 46,407 bytes in 43 chunks) all arrive after that window, so
the timing race alone does not explain the timeout. It is also why "the spawn
arrives 15-18 ms too early" was recorded as the cause earlier and is not
sufficient on its own.

**The stream that follows carries no position.** The world loops record 1 at
`player_period_s: 0.25` while the client waits. That is the 9-fragment, 7,153-byte
record, which was measured to contain no position pair at all (see "The fragment
payload is not a fixed layout"), so everything the client receives while it waits
is a delta against a baseline it is holding, not new position information.

**Decision 2026-10-26: the version mismatch stays a candidate on purpose.** It is
recorded and not fixed, because fixing it would be making the replay work, and the
replay working is not the goal. The goal is a complete, named inventory so the Rust
server can be written against named fields. A one-line change to `v3.py:23` would
move the experiment and say nothing about the protocol, so it waits until someone is
actually working on the ladder. What the inventory owes the Rust port is the fact
that the field exists, that it is called `Server version`, that the client records
both versions, and that nothing in this build was found comparing them -- all four
are now written down.

**A concrete defect found in the same run, unrelated to the decode.** At
`10:00:13.190` the client logs
`Server version: [RETAIL].Javelin.1.400.6031.6004151` -- the lab declares a 1.400
server to a 1.460 client. The value comes from
`services/world/src/azoth_world/javelin/v3.py:23` (`DEFAULT_SERVER_VERSION`), no
test pins it, and the registration-response row above had already recorded that a
1.460 client should be told `#[RETAIL].Javelin.1.460.6033.6024067`. Decompiling the
handler `FUN_1464768a0` on `30fe6461` shows why the mismatch is unproven rather
than proven-harmless: it writes the server's string through virtual slot `+0x2d0`
of the game-connection object (the label passed with it is `Server version`,
recovered from `.rdata` `0x1484ffe38`), then fetches the client's own version
through slot `+0x50` of the client object and writes it through slot `+0x110`. It
never compares them itself. Whether a comparison exists behind `+0x2d0` or
`+0x110` is **unmeasured**, so "the version mismatch causes the timeout" is a
candidate, not a finding.
