# Client probes: read this before trusting a capture

These scripts attach Frida to the private `NewWorld.exe` and hook hardcoded virtual
addresses. **A VA only means something for the build it was derived on.**

## The failure mode this warning exists for

`Interceptor.attach` succeeds on **any** address. Hooking a stale VA does not raise,
does not log, and does not fail to attach: the hooks fire, the events arrive, and the
capture file is written. It looks exactly like a successful measurement of the wrong
code.

Measured 2026-10-26 on build `30fe6461` (1.460): the three VAs
`frida-fragment-grammar.py` (now retired) was built against were derived on `8654f01d` (1.400). At
`0x14087b5c0` the 1.460 exe holds `0f 16 da 0f 28 c3 …` — `movhps`/`movaps`/`mulps`
SIMD arithmetic, not the varint branch ladder those hooks assume.

## The rule

A probe that hooks a VA must declare the build it was derived on and attach through the
helper. Copy `client/frida-call-rate.py` to start a new one:

```python
from _paths import attach, limited, probe_capture, safe_shutdown

PROBE_BUILD_SHA256 = "<sha256 of the private NewWorld.exe>"
...
device, session = attach(PROBE_BUILD_SHA256, "my-probe", args.pid)
...
safe_shutdown(session, script, kill=False, device=device)
```

`attach` calls `require_build`, checks that Easy Anti-Cheat is stopped and chooses the
client. What a hook costs, and what freezes the game, is in the `everfall-live` skill.

`require_build` hashes the exe the launcher would actually run — the **private copy**,
not the Steam install, because the copy differs by the DTLS bypass and its hash is the
only one that describes the running code. It fails closed on three states: a different
build, an unreadable exe, and a probe that declares no build at all.

The guard is `reverse/probes/client/_paths.py::require_build`;
`reverse/tools/tests/test_probe_build_guard.py` pins its behaviour.

## Several clients at once

`efm` can run four clients. Attaching by the name `NewWorld.exe` then fails, and a
probe that takes the first process it finds measures a client you did not choose.
Start probes with `efm probe`. `choose_client(running, args.pid)` uses `--pid`, then `EVERFALL_CLIENT_PID`,
then the only client running, and refuses to guess. `ef.py probe` refuses to start a
probe without it while several clients run.

## Status of the existing probes

On 2026-12-23 the 118 probes written for client 1.400 were deleted. What each one asked
and found is in `docs/archive/1.400/PROBES.md`; the source is in git at `f52f29d1`.

24 probes remain. All of them check the build, choose the client, refuse to run with Easy
Anti-Cheat active and end with `safe_shutdown`. Only `frida-call-rate.py` has run against
the game since that change: test another one on a client you can afford to lose.

`bundle-handler-watch`, `bundle-dispatch-args`, `log-write-backtrace`, `selfident-struct`,
`levelinfo-struct` and `bundle-log-string-watch` still do heavy work on each sample, up to
a limit for most of them. Expect slow frames while they collect.

## Builds

| Role | SHA-256 | Version |
| --- | --- | --- |
| Static-analysis target (Steam install) | `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033` | `1.460.6033.6024067` |
| Private copy the launcher runs | `97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c` | same + DTLS bypass at `0x145DCF9F5` |
| Previous build (all pre-2026-10-26 probes) | `8654f01d324636d9f74f1c793b0cc4a417c3c5fa9847d9913c358ca29e0fdc8e` | `1.400.6031.6004151` |

Never decompile the private copy: its VAs belong to whichever build it is. Static
analysis reads the Steam install.

## Shutdown

Use `safe_shutdown` from `_paths`. A bare `session.detach()` after hooking a hot
function was measured to kill the client 20 to 25 s later with an
execute-after-unload fault (`frida-agent.dll_unloaded` at `0x9c7e0`), and that has
been mistaken for a client bug twice. See the module docstring in `_paths.py`.
