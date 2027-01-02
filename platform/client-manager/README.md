# Everfall Console

Everfall Console is the team's internal operations app for the Everfall project. It runs up to four
private New World clients (A to D) for agents and people on Windows, controls the gateway, world
server and Caddy, shows every connected player on a live map, and keeps each launch and capture.
Its command-line tool is `efm`, the Everfall Console CLI. The CLI keeps the name `efm` from before
the app was called Everfall Console, so existing commands, scripts and repository checks keep working.
With no command, `efm` opens the Everfall Console window. It never uses the retail install and never moves the user's
mouse or keyboard.

```text
cargo build --release
target/release/efm.exe            # the Everfall Console window
target/release/efm.exe status     # any command; prints one JSON object per line
```

## The window

| Page | What it is for |
| --- | --- |
| Clients | Every client's card: live picture, who has it, what it uses, and all that was done and logged. |
| Preview | Every running client side by side: live picture, name, state and stage, position and who holds it. The grid lays out however many are running and scrolls when they do not fit. |
| One client (`Details`) | Its picture, every button, how long each stage took, its character and position, its use over the last ten minutes, its logs and its captures. |
| Map | Where the connected players stand, their paths, and which client each one is. Paths and view sectors can be switched off as layers. |
| Server | Gateway, world server and Caddy: state, start, stop, restart, logs, host names and certificate. |
| Sessions | Every launch, with its pictures and what was logged about it. |

Ctrl+1 to Ctrl+6 open the pages (Clients, Preview, Map, Server, Sessions, Arsenal), and Escape leaves a client.
On the map, drag or use the arrow keys to move, the wheel or `+` and `-` to zoom, and Home to see
everybody. A button that waits says why. The Preview grid takes any number of running clients from the
sample; today Everfall Console launches the four slots A to D.

## The services

Gateway, world server and Caddy must be running. The Server page and these commands do the same:

```text
efm services status                            # what runs, host names that do not point here, certificate
efm services start                             # starts what is missing, in order
efm services restart [gateway|world|caddy...]  # all of them without a name
efm services stop [gateway|world|caddy...]
efm services start ACTOR [OBJECTIVE...]        # the world server plays with this actor
efm services logs gateway|world|caddy [COUNT]  # without tokens
efm players                                    # who is connected, and where they stand
```

- `stop` and `restart` are refused while a client runs, and `start` when another program has the
  port of a service. The answer names who it is.
- A restart keeps the arguments the world server was started with.
- Without `ACTOR`, two clients get one actor each and can see each other. With it, every client
  shares that actor. `EVERFALL_PEER_ACTORS` replaces the list.
- Their logs are `.azoth/logs/{gateway,world,caddy}.log`; each start keeps the one before as
  `NAME.previous.log`.

## What the map knows

It draws what the world server logs, and never guesses.

- A position is where the server puts the character for other players: 3 units ahead of the camera
  the client sends and half a unit to its left (`feet` in `src/server.rs`).
- After 3 s without news the mark becomes a dashed ring and says when it was last heard.
- A path has a gap where nobody walked: a teleport, or time without news.
- The server logs a character's name only when another player comes near. Until then it is unknown.
- While the server rejects a player's moves, a red mark shows where it keeps the character.
- A server started by hand needs `EVERFALL_INPUT_VERBOSE=1`, or it does not write positions.
- Each mark has a kind (today only players) and a selection key, and the chart keeps layers, the
  camera, zoom and stale places apart from the drawing. `research/pending/manager-map-server-world.md`
  lists what the server must log or expose before NPCs, resource nodes, items, mobs and spawn timers
  can appear there.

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
| `login_timeout:` | The launched client did not reach login within 45 s; its turn was cleared and the client closed. Run `efm start X` again. |
| `gateway_down:` | The gateway is not answering on port 8080. Run `efm services start`. |
| `busy:` | Another agent has the client. |
| `human_control:` | A person has the client. Wait until `status` says otherwise. |
| `probe_running:` | A probe is attached. `unlock`, `close` and `restart` wait until it ends. |

## Probes

```text
efm probe A -- reverse/everfall-probe/target/release/everfall-probe.exe unmarshal --timeout 600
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

## Comparing what two clients show

`efm compare` builds a labelled side-by-side picture sheet from pictures already on disk, so
the owner can judge synchronisation by eye instead of running an ad-hoc script:

```text
efm compare OUT.png [--crop X,Y,W,H] [--left TITLE] [--right TITLE] ROW...
efm compare-now OUT.png LABEL
```

Each `ROW` is `LABEL|LEFT.png|RIGHT.png`, or `LABEL|LEFT.png|RIGHT.png|X,Y,W,H|X,Y,W,H` to
crop the left and the right picture separately. `--crop` sets the default crop for any row
that names none of its own. `--left` and `--right` name the two columns; they default to
"Owner's screen" and "Seen by the other".

The sheet draws both pictures of a row at the same size, each one letterboxed to keep its own
aspect ratio rather than stretched. A bar above each row shows the label, both pictures' capture
times (read from their file name in milliseconds, when it is one), and the time between them;
a gap over 250 ms is drawn in a warning colour. The sheet is capped at about 1600 px wide and
splits into `OUT-2.png`, `OUT-3.png` and so on rather than growing past about 2400 px tall.

`efm compare-now OUT.png LABEL` captures clients A and B at the same moment (in parallel) and
writes a one-row sheet of the result, with no reservation beyond what `capture` already uses.


## Offline recording checks

`efm verdict DIR [--actor A|B]` compares `actor.json` and `watcher.json` of a scene folder (plus `steps.csv` and `identity.json`); it decides the other body, reports the delay, and checks animations, direction, place, height and weapon state. `efm show DIR FROM_MS TO_MS` prints the state changes in a window. Use these instead of writing comparison scripts.

## Live arsenal

```text
efm places                                     named places from places.json
efm ensure A [B...]                            start/enter and reuse clients already in the world
efm go A 9345 2786 [--tol 0.45] [--timeout 20] closed-loop walk with screen hints, jump/detour/backtrack
efm face A B | efm face A 9345 2786            turn towards the other client or a point
efm meet A B --at ramp --distance 3            bring both around a place, facing each other
efm place A 9345 2787                          move the server actor through local world control
efm creature reset                            put the server-owned test creature back at its origin, alive with full health
efm creature damage N                         lower the server-owned test creature's health by N
efm creature pose STATE SEQUENCE              put the test creature's full-body pose at a state and sequence
efm scenarios                                  list scenario JSON files
efm run wall [--out DIR] [--both-ways]        run a scenario; records and writes result.json/verdict.txt
efm go A spawn --route wall-return             walk through a named route from places.json
```

Scenarios live in `platform/client-manager/scenarios/*.json`. Steps can be `wait`, `key`, `look`,
`face`, `go`, `button`, `click`, `move`, `wheel`, `dodge`, `wear` or `picture`. With `record` true the runner
spawns `everfall-probe input-timeline` for actor and watcher, writes `result.json`, `steps.csv` and
`verdict.txt`, and calibrates identity with a jump unless `verify_identity` is off.

`go` reads the server's `movement-place` body line and a small screen summary from `capture::preview`;
it turns with measured mouse counts, walks in short steps, and records blocked, jump, detour and backtrack
counts. `place` moves the server actor only for now: the owner client's next camera frame can take it back.

## For people

Take control shows the client's own desktop. The bar at the top, or Ctrl+F12, brings you back.
Agents can use the client again once you leave, unless you choose to keep it.

## Limits

- The input and frame counter addresses belong to one client build. `efm doctor` checks it.
- All clients share one settings profile in `%APPDATA%/AGS/New World`, also with your own private client.
- Captures older than 7 days are deleted at the next launch. Copy the ones you want to keep.
- The world server drops a client after 30 s without hearing from it.

## Private client

Its folder is `AZOTH_PRIVATE_ROOT`, else `root` in `.azoth/private-install.json`.

## Tests

`cargo test` includes `tests/e2e.rs`, which presses the window's buttons without showing it and checks the locks.
No test starts, stops or restarts a real service or client.

To look at a page without opening the window:

```text
efm --scene demo --size 1120x720 --scale 1 --at 0.5 --snap page.png
```

`src/demo.rs` has the scenes with fixed data: `demo`, `asking`, `idle`, `quiet` and `loading`. `monitor` has
the real clients and services. `--script` presses buttons first, as the tests do.

Build only into `target/debug` and `target/release`. Never add another target folder: each one takes gigabytes. With clients running, build with `-j 8`: a build that takes every core makes the world server drop them.
