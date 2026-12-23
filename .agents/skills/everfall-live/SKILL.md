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
3. Check that the gateway, Caddy and the world server the question needs are
   running. `ef.py dev` starts the frozen Python world, not `everfall-worldd`
   (`server/README.md`).
4. `efm status`. Never use a client that another agent or a person holds.
5. Set `EFM_AGENT` to your name, then `efm start A` and `efm enter A`.
6. Change one thing. Record the time, the input, the server log and a capture.
7. Write the run in `research/runs/` (format: `research/KNOWLEDGE.md`), also when
   the answer is no or the run failed. Then `efm unlock A`, or `efm close A`.

Do not repeat a failed run without a new reason.

## Pick the instrument

| Need | Use |
| --- | --- |
| What the client reported | `efm logs A` |
| What the server received and decided | `efm server` and the world log |
| What the player sees | `efm capture A` |
| Movement, keys, mouse | `efm key`, `look`, `click`, `wheel` |
| A value in memory, or whether code runs | a Frida probe |

Prefer a log line or a counter to a picture. A picture only answers visual questions.

## Several clients at once

`efm` runs up to four clients, A to D, each on its own desktop. Use them for:

- **Comparison:** A unchanged, B with the one change, same server and same moment.
  Repeat with the roles swapped, so that a difference between clients does not pass
  for the result.
- **Two points of view:** A acts, B observes. Needed for anything another player sees.
- **Separate questions in parallel:** only when they do not share server state.

Rules:

- Give every probe its client: take `pid` from `efm status` and pass `--pid`, or set
  `EVERFALL_CLIENT_PID`. Give each probe its own `--out` file.
- One probe per client, unless the question is how two probes interact.
- All clients share one settings profile and one world. Changing a setting or
  restarting the server affects everyone, so ask the other holders first.
- Do not compare timings taken while something was compiling.

## Frida

Read `reverse/probes/README.md` first. In short:

- Most probes hold addresses of the retired 1.400 build. They attach without an error
  and measure unrelated code. A probe is usable only if it calls `require_build`
  with the hash of the running build.
- A new or revived probe declares its build, calls `require_build` and
  `choose_client`, and ends with `safe_shutdown`. With `kill=True` that closes the
  client it measured, and only that one.
- Observe first. A probe that writes memory proves what the client can do, not what
  the server makes it do. Say so in the run.

Details, input checks and known in-game keys: `references/REFERENCE.md`.
