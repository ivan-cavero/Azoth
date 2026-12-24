# Live session reference

`SKILL.md` is the procedure; this is the detail.

## Before an attempt

- Read `STATUS.md`, `research/docs/WORLD-DEBUGGING.md` and the relevant entries in
  `research/atlas/levers.md`.
- Identify one question and one variable. Prefer static analysis, a captured log or a
  fixture if they can answer it without the game.
- Do not start the game, send input or change Windows routing for a task that is only
  static analysis or cleanup.
- `efm doctor` checks the build. `efm services status` shows the gateway, the world server
  and Caddy, and lists the game's host names that do not point to this computer.
- Keep official routing and the private client separate.

## Measure one clean attempt

- Each world A/B variant needs a fresh client (`efm restart A`): a failed client does not
  recreate its `ClientContext`.
- Treat counters as meaningful only after the log shows
  `ProcessPendingReliableMsgQueue processing 26 messages`.
- `efm snapshot A` keeps the client log, its part of the world log and the gateway rows of
  the run. Do not truncate a log while its service is running.

## Decide with state, observe with pixels

A state signal is cheap and exact. Before taking a picture, check whether the answer is in:

- `efm status A`: stage and position.
- `efm logs A`: client state machine, RMIs and warnings.
- `efm server` and `.azoth/gateway/traffic.jsonl`: what the client sent and received.
- Probe counters (`reverse/everfall-probe/README.md`).

Never decide "the game ignored input" from a picture when a log line or counter can settle it.

## Input and pictures

`efm` sends input to a client on its own desktop, so it never takes the user's focus, mouse
or keyboard. Coordinates expire: capture again after any action that changes the screen.

- `efm key A CODE MS` takes a scan code: W `0x11`, Tab `0x0F`, Esc `0x01`, Enter `0x1C`.
  Tab held for 700 ms opened the inventory.
- `efm text A TEXT` writes only in a text field that is already open, such as the chat.
- `efm shrink PICTURE` makes a picture small enough to read cheaply.
- `efm diff BEFORE AFTER` measures how much the screen changed. A picture difference does
  not prove that the character moved: compare the position in `efm status`.

Do one action per measurement, with a new capture on each side, and record the exact input.

## Known in-game surfaces

- `change_camera` = O, `toggle_camera` = Insert, `teleport_player` = T,
  `camera_free_look` = LAlt. `debug_camera` exists but ships disabled (`enable="0"`, needs a
  PAK edit: `research/atlas/levers.md`).
- The game console was recorded as opening with `~`. On 2026-12-23 `efm key A 0x29 100` did
  not open it on 1.460. Retail ignores `autoexec.cfg`.

## Close the loop

State which layer the evidence reaches: UDP, DTLS, Carrier ACK, application reader, bundle,
entity or component creation, or local-player behavior. If the predicted signal did not
occur, check that the attempt and the instrument were live before rejecting the hypothesis,
and explain it before starting another variant.
