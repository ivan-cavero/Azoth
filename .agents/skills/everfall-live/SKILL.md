---
name: everfall-live
description: >-
  Run a measured Everfall session on one or several private New World clients,
  with `efm` (the client manager) and Frida probes. Use when a question needs the
  live game: a value in memory, a before/after log, a comparison between two
  clients, or what one player sees of another.
---

# Live measurement

Also load `security` and `protocols`. If the question can be answered without the
game, use the table in `../everfall-decompile/references/TOOLS.md` instead.

## Procedure

1. Write the question and the result that would prove you wrong. Run
   `tools/blood.ps1 records search <text>` in case it was already asked.
2. Confirm that Easy Anti-Cheat is not running. If you cannot tell, stop.
3. `efm services status`. If something is missing, `efm services start` starts it.
   With no arguments, two clients get different actors and can see each other. The log must
   say `session actor=<GUID>` for each; `(none)` means they cannot.
4. `efm status`. Never use a client that another agent or a person holds.
5. Set `EFM_AGENT` to your name, then `efm start A` and `efm enter A`.
6. Change one thing. Record the time, the input, the server log and a capture.
7. Write the run in `research/runs/` (format: `research/KNOWLEDGE.md`), also when
   the answer is no or the run failed. Then `efm unlock A`, or `efm close A`.

Do not repeat a failed run without a new reason.

## Keep a picture in a note

A note has a picture only when the note would be worse without it: usually none, at most 3 per
note (a before/after of what changed, the clearest failure, a first time something works). Keep
one with `efm keep PICTURE --for ID --note "what it shows"`; paste the printed
`![what it shows](history:ID/file.webp)` line into `research/runs/<id>.md` or another note. The
picture lives in `.azoth/history/` on this computer, not in git. Raw captures are temporary and
get deleted; keep only what the note needs.

## Pick the instrument

| Need | Use |
| --- | --- |
| What the client reported | `efm logs A` |
| What the server received and decided | `efm server` and the world log |
| What the player sees | `efm capture A` |
| Movement, keys, mouse | `efm key`, `look`, `click`, `wheel` |
| A value in memory, or whether code runs | a Frida probe |

Prefer a log line or a counter to a picture. A picture only answers visual questions.

Offline scene checks: `efm verdict DIR [--actor A|B]` compares the owner and other recording (exit 0 PASS, 1 FAIL, 2 cannot judge), and `efm show DIR FROM_MS TO_MS` prints at most 20 state changes in a window. Use these instead of writing comparison scripts for animations, direction, place, height and weapon state.

## Several clients at once

`efm` runs up to four clients, A to D, each on its own desktop. Use them for:

- **Comparison:** A unchanged, B with the one change, same server and same moment.
  Repeat with the roles swapped, so that a difference between clients does not pass
  for the result.
- **Two points of view:** A acts, B observes. Needed for anything another player sees.
- **Separate questions in parallel:** only when they do not share server state.

Rules:

- Start every probe with `efm probe`, and give each one its own `--out` file.
- One probe per client, unless the question is how two probes interact.
- All clients share one settings profile and one world. Changing a setting or
  restarting the server affects everyone, so ask the other holders first.
- Do not compare timings taken while something was compiling.

## Compare what two clients show

`efm compare-now OUT.png LABEL` captures clients A and B at the same moment and writes a
one-row sheet; `efm compare OUT.png ROW...` builds a sheet from pictures already on disk
(`LABEL|LEFT.png|RIGHT.png`, optionally with a crop per side). Before judging a sheet:

- Take both pictures at the same moment. A few hundred milliseconds apart is normal network
  jitter; the sheet marks anything over 250 ms in the warning colour, and that gap alone can
  explain a mismatch.
- The watcher needs a free view: lying down or stepped to one side, with its own weapon not
  covering the other character.
- One row per action, with the label naming the action, not the client.
- Look at the sheet at full size before saying it matches or not. A thumbnail hides the
  small differences this exists to catch.
- Say which rows cannot be judged (view blocked, wrong moment, picture missing) instead of
  guessing.
- Keep the sheet in `.azoth/logs/runs/<run id>/` and name it in the run record.

## Frida

Attaching does not slow the game. The work done on every call does, and it can freeze it
(`research/runs/run-20261223-frida-cost.md`). So:

1. **Start it through efm:** `efm probe A -- reverse/everfall-probe/target/release/everfall-probe.exe <command>`.
   It gives the probe its client, keeps the reservation while the probe runs, and refuses
   if Easy Anti-Cheat is running.
2. **Measure the rate first:** `everfall-probe call-rate <address>`.
3. **Do only what that rate allows:**

| Work per call | Rule |
| --- | --- |
| Count in C (`CModule`) | Fine at 80,000 calls per second |
| Count or read an argument in JavaScript | Fine at 10,000. Above that, use C |
| Keep samples | Keep the first few in an array and read them at the end |
| `send()` | Never per call. Send one summary per second |
| Backtrace | Take a few, then stop. Never `ACCURATE` on every call: it froze the game |

4. **Never** hook the allocator, locks, the loader or logging, wait for a message inside a
   hook, or call a game function from a thread that is not the game's. These come from
   Frida's design; we have not measured them.
5. **Let the probe remove its hooks, unload and detach**, never a bare detach. If it says
   the hooks could not be removed, close that client.

To write a probe, copy `src/call_rate.rs` and `js/call-rate.js` of `reverse/everfall-probe`.
The shared code checks the build, Easy Anti-Cheat and the client; compare the live bytes with
the file before each hook.

A count of 0 proves nothing until a second hook, on code known to run, counts more than 0.
`0x14486e6f0` runs once per frame.

If the game is slow or frozen: stop the probe and wait up to 90 s before you kill anything.
In every freeze we measured, the game came back when the hook was removed.

A probe that writes memory shows what the client can do, not what the server makes it do.
Say so in the run.

More: `reverse/everfall-probe/README.md` (builds and existing probes) and
`references/REFERENCE.md` (input checks and in-game keys).
