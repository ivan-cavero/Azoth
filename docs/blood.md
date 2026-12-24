# Blood in this project

What we know about [Blood](https://blood-lang.org/), measured on this machine on
2026-12-23 with release 0.0.20. The language rules are in the `blood` skill
(`.agents/skills/blood/`). The decision is in [ADR 0013](adr/0013-blood-trial.md).

## Where it is used

In `tools/everfall-knowledge/`, the tool that checks and counts the knowledge records. It was
ported from the Rust crate `tools/crates/everfall-knowledge/`, which is now only in git
history (last in commit `b2f2bf28`).

And in `tools/everfall-checks/`, the seven repository checks that were Python in
`scripts/check/` until 2026-12-23 (docs, paths, client build of each record, cards, Caddy ports,
Rust boundaries, card indexes). All of them take about 0.45 s, against 2.1 s in Python. The server and the client manager stay in Rust for now.

## How to run it

From Windows, in PowerShell, at the repository root:

`records` runs a normal Windows program, `.azoth\bin\records.exe` (0.85 MB, about 50 ms).
The script rebuilds it when the source changes, in about 20 s: Blood in WSL turns the code
into LLVM files and Clang for Windows compiles them. It needs LLVM installed in Windows;
`EVERFALL_CLANG` picks another `clang.exe`. You can also run the program directly.

```powershell
tools\blood.ps1 records check      # also: report, pending, gaps, json, record <date>, search <text>
tools\blood.ps1 checks all         # or one: checks check-docs; checks index-atlas rewrites the indexes
tools\blood.ps1 check              # types and ownership of the tool's code
tools\blood.ps1 test
tools\blood.ps1 lint
```

You edit the files in Windows as usual. The script starts the compiler in WSL
(`Ubuntu-24.04`), because 0.0.20 has no Windows package. In another Blood package's folder,
it works on that package. `EVERFALL_BLOOD_DISTRO` picks another distribution.

Reading `F:` from WSL is slow: a build after a change takes about 7 s there, against 2 s on
the Linux disk. For long sessions, work in a checkout inside WSL.

## What is installed

| What | Where |
| --- | --- |
| Compiler 0.0.20, official Linux archive, checked by SHA-256 | `~/blood-0.0.20` |
| Clang 18 | `~/clang` |
| `PATH`, `LD_LIBRARY_PATH`, `BLOOD_JOBS=4` | `~/blood-env.sh` |
| Official repository and its documentation, ignored by git | `.azoth/vendor/blood` |

## Install it on another machine

1. In WSL, download `blood-<version>-linux-x86_64.tar.gz` and `SHA256SUMS.txt` from the
   [releases](https://github.com/anomalyco/blood/releases).
2. Check it with `sha256sum -c --ignore-missing SHA256SUMS.txt`, and extract it in your home.
3. Install Clang 16 or newer: `sudo apt install clang lld`.
4. Write `~/blood-env.sh`, which `tools/blood.ps1` reads. It adds the compiler's folder to
   `PATH` and sets `BLOOD_JOBS=4`.

The official `install.sh` does steps 1 and 2 and uses `~/.blood/bin`. Read it before running it.

## Update it

The version is pinned in `package.blood` (`toolchain: "0.0.20"`), so an update is a change
someone makes on purpose, never a surprise. Any release may break code before 1.0.

1. `tools\blood.ps1 update --check` says whether there is a newer version.
2. Read `UPGRADE.md` in the release. It lists what changed.
3. Install the new version beside the old one and point `~/blood-env.sh` at it. Our copy was
   extracted by hand, so `blood update` has not been tried on it.
4. Change the pin. Run `check`, `lint`, `test` and `records check`.
5. Update the `blood` skill from the same release, and the version in this file.
6. If something breaks and is not worth fixing, go back: the old folder is still there.

## When Windows has a package

Blood's Windows guide says its CI built and installed it on 2026-12-22, but no release
includes it yet. The sign is a `blood-<version>-windows-x86_64.zip` file in a release. Then:
install it, make `tools/blood.ps1` call it directly, and run the same checks. It needs Clang
and the Visual Studio Build Tools. Tracked in `research/pending/blood-on-windows.md`.

## Keep the disk small

The build store is `.blood/` beside the package, ignored by git. It can be deleted at any time.
`tools\blood.ps1 cache prune --max-gb 1` trims it and the shared cache.

## Things to avoid

Do not run `blood load .` on the compiler's own checkout: it was killed after using
15 GB of memory.

A Windows program is possible through LLVM IR (`--emit-ir --target x86_64-pc-windows-msvc`,
then Windows Clang). Only a hello world was tested that way, not this tool.

## Rust and Blood, same tool

Both in the same WSL, on the Linux disk, 4 jobs, Rust 1.98.0. The two versions print the
same bytes for `check`, `report` and `json` on this repository's records. `pending` and
`gaps` also match the saved output of the Rust version.

| | Rust | Blood |
| --- | --- | --- |
| Clean build, development | 7.9 s | 4.3 s |
| Clean build, release | 8.4 s | 4.0 s |
| Build after a small edit, development | 0.86 s | 1.92 s |
| Build after a small edit, release | 3.4 s | 2.8 s |
| Build with no change | 0.03 s | 0.6 s |
| Tests, first time | 7.4 s | 3.9 s |
| Tests again | 0.24 s | 1.45 s |
| Run `check`, median of 50 | 11.6 ms | 10.6 ms |
| Peak memory | 4.3 MB | 3.9 MB |
| Release program, stripped | 857 KB | 701 KB |
| Build folder, development | 79 MB | 88 MB |
| Build folder, development and release | 120 MB | 94 MB |
| The same, with tests | 162 MB | 122 MB |
| The same, after 30 edits | 179 MB | 153 MB |
| Compiler on disk | 577 MB | 168 MB, plus 394 MB of Clang |
| Lines, without tests | 1,310 | 1,600 |

How to read it:

- The build folder is smaller because Blood stores development, release and tests together and
  shares what is equal. It gained about 1 MB per edit in this test, and Rust's stopped growing
  after the first ones, so prune it from time to time.
- Clean builds of the Rust version include compiling serde and its macros. Blood has JSON
  in its standard library.
- Each clean build was measured once, and each edit three times. Treat differences under
  about 20 % as a tie; the run time is one.
- This is a small program that reads files. It says nothing about the server: no network,
  no 20 ms tick, no threads.

## Limits that matter here

- It is an early pre-alpha and promises no compatibility before 1.0.
- Its documentation says the ownership checker has known gaps and accepts some unsafe
  programs. "Zero unsafe" is a goal, not yet a guarantee.
- It has TLS 1.3 only. The game client needs DTLS, so a Blood server would still call
  OpenSSL. Its own cryptography is not audited.
- Windows support is experimental, and so is its native UI.
- `requires` and `ensures` are checked while the program runs. They are not proofs.

Not tried yet: native UI, concurrency, model checking, metaprogramming. Property tests were
used once, for the front matter parser.

## What surprised us when porting

- `impl` is only for traits. A method is `fn Type.name(...)`.
- The order is `-> R needs { ... } fails { ... }`.
- Locals are mutable; there is no `let mut`.
- Inside `try`, the call still needs `?`: `try { f()? } catch { ... }`.
- A parameter that is only read cannot be moved into a struct. Clone it or take it by `move`.
- `@derive(std.Json)` ignores unknown fields. Use `@std.Json(deny_unknown_fields: true)`.
- Errors in malformed JSON have different wording than the Rust version.