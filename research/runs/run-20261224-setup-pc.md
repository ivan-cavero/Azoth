---
id: run-20261224-setup-pc
date: 2026-12-24
title: Does this PC build and pass the server, console, intranet and Blood tools?
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: ba2c576bb8bfadd88f331bbd10eb46c653a9705c73cb2fb508eb1d61e49d777e
folder: .azoth/logs/runs/run-20261224-setup-pc
findings: []
---

## Question

After pulling `main` on this Windows PC, are the pinned tools, Blood in WSL, the Rust toolchains
and the private client ready, and do the server, Everfall Console and internal web build and pass
their tests?

## Setup

- WSL `Debian` (Debian 13, glibc 2.41): installed `clang` 19.1.7 and `lld`, extracted the pinned
  Blood 0.0.20 archive (SHA-256 verified against the release), and wrote `~/blood-env.sh`.
- Windows: installed LLVM 23.1.7 with winget for Clang; the pinned tools from
  `toolchain.lock.json` (Ghidra 12.2, JDK 25.0.5.1+2, Caddy 2.11.9, Zword v0.2.4) were present
  and matched their markers; `tools\setup.ps1` re-extracted the Caddy pin (2.11.9: installed).
- Registered Zword MCP, copied its skill and `docs/agents/everfall-internals.md` into the
  OpenCode config, and set `EVERFALL_BLOOD_DISTRO=Debian` for the user.
- Commands: `cargo test --workspace -j 8` in `server/`; `cargo test -j 8` in
  `platform/client-manager/` and `platform/intranet/`; release/debug builds for
  `everfall-gateway`, `everfall-worldd`, `efm` and `everfall-intranet`; Blood `check`, `lint`
  and `test` on both tools packages; `efm install check` against `D:\Games\New World Private`;
  `tools\blood.ps1 records check` and `checks all`.

## Result

- Server: 425 tests passed, 0 failed across the workspace. `everfall-gateway.exe` (release) and
  `everfall-worldd.exe` (debug) built.
- Everfall Console: 85 unit and 15 e2e tests passed, 5 ignored; `efm.exe` (release, 51,328,512
  bytes) built. `efm install check` reported every check `ok` (Build 1.460, 131 assets, Caddy,
  gateway and world server); `efm status` had clients A-D not running.
- Intranet: 67 tests passed, 0 failed; `everfall-intranet.exe` (release) built.
- Blood: both tools packages pass `check` and `test` (19 and 73 tests); `lint` is clean on
  everfall-knowledge and gives advice only (`needless_clone`) on everfall-checks.
- `records check` and `checks all` passed after changing the machine-specific path in
  `docs/handoff-2026-12-24.md` to `%USERPROFILE%\.config\opencode\agents\`. Zword MCP shows
  pending until the running OpenCode app restarts.

## Not tested

- Starting `efm services`, launching a client or entering a world: no live run.
- Stock client and gameplay behavior; only builds, unit/e2e tests and install checks were run.
