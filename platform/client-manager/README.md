# Everfall Client Manager

Runs up to four private New World clients (A to D) for agents and people, on Windows.
Internal tool. It never uses the retail install and never moves the user's mouse or keyboard.

```text
cargo build --release
target/release/efm.exe            # the window
target/release/efm.exe status     # any command; prints one JSON object per line
```

Gateway, world server and Caddy must be running:

```text
efm services status                       # what runs, and host names that do not point here
efm services start [ACTOR [OBJECTIVE...]] # starts what is missing, in order
efm services stop                         # refuses while a client runs
```

Without `ACTOR`, two clients get one actor each and can see each other. With it, every client
shares that actor. `EVERFALL_PEER_ACTORS` replaces the list.

Their logs are `.azoth/logs/{gateway,world,caddy}.log`; each start keeps the one before as
`NAME.previous.log`.

## For agents

1. `efm start A`, then `efm enter A`. It goes through title, menu and queue by itself.
2. Act with `key`, `click`, `look`, `wheel`. Look with `capture` (a PNG path; its pixels are the X Y that `click` takes). Read `status`, `logs A`, `server`.
3. `efm unlock A` when finished, or `efm close A`.
4. To measure for longer than a command, run the measuring program through `efm probe` (below).

Set `EFM_AGENT` to your name. Commands reserve the client for two minutes.

| Error starts with | Meaning |
| --- | --- |
| `needs_you:` | `enter` met something unexpected, such as a welcome message or first-time setup. Look at the picture it names, answer it, run `enter` again. |
| `disconnected:` | The game lost the server and cannot enter again. Run `efm restart A`: it closes, launches and enters. |
| `busy:` | Another agent has the client. |
| `human_control:` | A person has the client. Wait until `status` says otherwise. |
| `probe_running:` | A probe is attached. `unlock`, `close` and `restart` wait until it ends. |

## Probes

```text
efm probe A -- python probe.py --seconds 600
```

It reserves the client, starts the program with `EVERFALL_CLIENT_PID` set to the game's process id and
its input and output connected to yours, waits, and returns its exit code.

- The client stays yours while that exact process runs, also past the two minutes and also if `efm`
  dies. Two minutes after it ends the client is free.
- Your other commands still work. Another agent gets `busy:`. A second probe on the client is refused.
- It refuses to start while an Easy Anti-Cheat process or service is running, or when that cannot be told.
- `efm` never kills the probe: ending a Frida host abruptly can crash the game. A person can still take
  control, and `status`, the window and the bar say that a probe is attached.
- Only the process `efm` starts is followed: a program that leaves a child behind and exits frees the client.

## For people

Take control shows the client's own desktop. The bar at the top, or Ctrl+F12, brings you back.
Agents can use the client again once you leave, unless you choose to keep it.

## Limits

- The input and frame counter addresses belong to one client build. `efm doctor` checks it.
- All clients share one settings profile in `%APPDATA%/AGS/New World`, also with your own private client.
- Captures older than 7 days are deleted at the next launch. Copy the ones you want to keep.
- The world server drops a client after 30 s without hearing from it.
- Walking and position come from the world server log and need `EVERFALL_INPUT_VERBOSE=1`.

## Private client

Its folder is `AZOTH_PRIVATE_ROOT`, else `root` in `.azoth/private-install.json`.

## Tests

`cargo test` includes `tests/e2e.rs`, which presses the window's buttons without showing it and checks the locks.

Build only into `target/debug` and `target/release`. Never add another target folder: each one takes gigabytes. With clients running, build with `-j 8`: a build that takes every core makes the world server drop them.
