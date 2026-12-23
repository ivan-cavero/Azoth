# 0013. Start with Blood in one internal tool, and move the rest if it goes well

Date: 2026-12-23
Status: accepted

## Context

The goal is to have everything in Blood, with no Python and no Rust. Blood 0.0.20
is an early pre-alpha. `everfall-knowledge` was ported to compare both on a real program;
the measurements and limits are in [`docs/blood.md`](../blood.md).

The port works: same output, all tests pass, and speed and memory are close to Rust. Clean
builds are faster and small rebuilds in development are slower. What holds it back is not
speed: no DTLS, no Windows package, no compatibility promise, and known gaps in its
ownership checker.

## Decision

1. `tools/everfall-knowledge/` (Blood) is the version in use. The Rust crate is deleted once
   it is saved in git history: two versions that disagree are worse than one.
2. The server and the client manager stay in Rust for now. ADR 0012 still applies to them.
3. The compiler version is pinned, and each update is a deliberate change
   ([how](../blood.md#update-it)).
4. The rest moves in this order, each step only if the previous one went well:
   - the repository checks that are still Python, which need no client and no network;
   - the client manager, when Blood has a Windows package and its native UI passes a trial;
   - the server, last. It needs DTLS through OpenSSL, a load test against the 20 ms tick,
     and an ownership checker without the known gaps.

## Consequences

- The tool needs WSL until Blood has a Windows package.
- A release may break our code. The pin decides when we deal with it.
- Continuous integration does not run this tool yet.

## Alternatives considered

- **Move everything to Blood now.** Any release may break the code, and the server would
  depend on a checker that is known to accept unsafe programs.
- **Keep the Rust version as the reference.** Every change would be made twice.