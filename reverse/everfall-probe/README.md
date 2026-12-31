# everfall-probe

Attaches Frida to the private 1.460 client and measures it while it runs.

## Commands

```powershell
efm probe B -- reverse/everfall-probe/target/release/everfall-probe.exe call-rate 0x145ee3b90
efm probe B -- reverse/everfall-probe/target/release/everfall-probe.exe unmarshal --timeout 600
efm probe B -- reverse/everfall-probe/target/release/everfall-probe.exe remote-render-shim --dry-run
efm probe A -- reverse/everfall-probe/target/release/everfall-probe.exe watch-write --target local --offset 0x240
```

Each accepts `--pid PID`, then uses `EVERFALL_CLIENT_PID`, then the only client running. With
several clients and no choice it refuses to guess. It also refuses to attach unless Easy
Anti-Cheat is stopped, the executable is the private copy, and its SHA-256 is the build the
probe's addresses belong to.

`remote-render-shim` without `--dry-run` writes client memory. It shows what the client can
do, not what the server makes it do.

`actor-slots [--seconds 30] [--every 200] [--stop-file FILE] [--out FILE]` is read-only: it hooks the state bundle
handler, the ReplicationControl stop handler, the GDE removal and the record dispatcher, checks
the live bytes against the file, and every interval records the hook counts and which interest
slots (local 1, remote 90..127) hold a record pointer, actor id and GDE id. It writes samples to
`<out>.jsonl` as it goes and the hook counts and last events to the JSON output. It ends
orderly when `--stop-file` appears, so a long live session can be stopped without killing it. A frame hook
(`0x14486e6f0`) is the control count.

`call-values` groups the calls of each function by its first argument, or by another
one with `VA@1`, and reports what they returned. `--fields` reads that object too: `1cd3:1` is one byte at +0x1cd3, `8>20` follows the
pointer at +8. `--every 60` reads those fields every 60 ms, for a timeline. Use it to compare the local body with a remote one.

`input-timeline --seconds 60 [--stop-file FILE] [--out FILE]` notes, for each input frame the client builds, the
actions, the camera, the player's real place, the animation layers, and the place of the other
bodies. Run it on two clients at once to compare what one does with what the other shows. It stops
orderly when `--stop-file` appears and writes the frames taken so far.

`watch-write` sets a Frida hardware write watchpoint on every client thread (and on new
threads every 400 ms) for one word: `--target local|remote` resolves the CCCharInstance helper
through the render gate, or `--address 0xRUNTIME` watches an absolute address. It reports each
distinct writer by its next-instruction address/RVA, count and short FUZZY stack, stops after
`--hits` (default 8) or `--seconds` (default 8), unsets the watchpoints and then tears down.
`--offset` is hexadecimal (default `0x240`, or 0 with `--address`); `--size` is 1, 2, 4 or 8. It does not write
client memory.

## An address belongs to one build

`Interceptor.attach` succeeds on any address. A hook on an address from another build does not
fail: events arrive and the capture looks like a good measurement of the wrong code. On
2026-10-26 three addresses taken from 1.400 were found to point at unrelated arithmetic on
1.460. So a probe checks the build, and compares the live bytes with the file before each hook.

| Role | SHA-256 | Version |
| --- | --- | --- |
| Steam install, for static analysis | `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033` | `1.460.6033.6024067` |
| Private copy, the one that runs | `97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c` | the same, with the DTLS patch at `0x145DCF9F5` |
| Previous build | `8654f01d324636d9f74f1c793b0cc4a417c3c5fa9847d9913c358ca29e0fdc8e` | `1.400.6031.6004151` |

## Shutdown

A probe removes its hooks, unloads the script and then detaches. A bare detach after hooking a
hot function was measured to kill the client 20 to 25 s later (`frida-agent.dll_unloaded` at
`0x9c7e0`), and was twice mistaken for a client fault. Unload and detach have no time limit.

## Adding a probe

Copy `src/call_rate.rs` and `js/call-rate.js`, and add the command to `src/main.rs`. The agents
are embedded in the program; `js/prelude.js` has the shared helpers. What a hook costs, and
what freezes the game, is in the `everfall-live` skill.

## Frida

The build reads C headers with libclang. If it stops in `time.h` or `stdlib.h` of LLVM-MinGW, set
`LIBCLANG_PATH` to `C:\Program Files\LLVM\bin` and take the MinGW folder out of `PATH`.

The crate `frida 0.17.2` pins Frida core 17.9.5 and downloads its development kit from Frida's
GitHub releases (`frida-core-devkit-17.9.5-windows-x86_64.tar.xz`, SHA-256
`21316e63575ca8af3d9baacebc849f8127929645f4522395c947bd52951ca903`). A copy is kept in
`.azoth/frida/`.

The older Python probes are described in `docs/archive/1.400/PROBES.md` and
`docs/archive/1.460/PROBES.md`.
