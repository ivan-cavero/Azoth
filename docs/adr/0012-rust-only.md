# 0012. Everything we write ends up in Rust, and Python leaves without losing knowledge

Date: 2026-12-22
Status: proposed

## Context

The goal is a Rust server and Rust tools, with no Python. On this date the repository
tracks about 350 Python files. 146 of them drive Frida against the client, and
`services/world` alone is 16,000 lines that replay a capture. Many hold measurements in
comments and constants that are written nowhere else, so deleting the code deletes them.

Rust build folders also grow without limit: the client manager's reached 32 GB.

## Decision

1. No new Python. A new tool is a crate in `tools/`; server code goes in `server/`.
   Fixing a Python file that is still in use is allowed.
2. A Python file is deleted when these three are true:
   - what it knows is in a finding, a card or a run;
   - nothing in use calls it: its replacement works, or nobody needs it any more;
   - if it was the control for an experiment, the Rust server passes that experiment.
3. Order: checks and small scripts, then the gateway and the lab commands, then the
   replay world, then the Frida probes. The replay world waits for point 2 because it is
   still the only control for some client probes (ADR 0010).
4. Build folders have a budget. Development profiles use `debug = "line-tables-only"`,
   and no debug information for dependencies. One pinned toolchain is shared by every
   workspace. A `target` folder is disposable: evidence never lives in it.
5. Performance is measured before it is optimized. The number that matters is the time
   used out of the 20 ms tick with N players, taken from a release build.

## Consequences

- During the change both languages live together, and each deletion is a small change.
- The Frida probes need a Rust driver, which is a new dependency and a decision of its own.
- Stepping through dependencies in a debugger needs a one-off build with full
  debug information.

## Alternatives considered

- **Delete Python now.** Loses the control client run and unrecorded measurements.
- **Translate file by file.** Would carry the replay into Rust. The knowledge moves, the
  design does not.
