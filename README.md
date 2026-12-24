# Everfall

Everfall is a private server for New World. The stock client is the contract:
it should enter a world because our server decided what that world is, not
because we copied a packet we cannot explain.

This is unofficial. It is not affiliated with Amazon Games.

## The idea

A server tells the client what happened. It does not let the client invent
its position, its items, or its currency. To do that we have to know what
each message means. A captured blob is evidence of a shape. It is not a
model of the game.

So the rule is: name the fields, then send the message. Until a
[concept card](research/atlas/ontology/concepts/) names those
fields, the only thing allowed to emit the old bytes is the measuring lab.
Rust does not encode an unnamed field.

To watch the client, `efm services start` runs three local programs:

- Caddy terminates local HTTPS.
- The gateway answers the HTTP the client uses before a world: the channel
  document, login, and the world list.
- The world server speaks DTLS. It is in `server/`, in Rust.

The older Python world in `services/world` replays a captured session and stays
only as a control. That replay can put a client on a loading screen. It does not decide the
game. When a meaning is written down, the real server grows by one message:
the simulation decides, the encoder writes the named fields, and the socket
sends the result. Crypto stays off the 20 ms tick. The stock client remains
the test. A patched client, later, would be a second protocol beside this
one, not a way around an unnamed field.

The current step is [`STATUS.md`](STATUS.md).

## Run

You need PowerShell 7 and Rust. Once per computer:

```powershell
tools\setup.ps1                                           # Caddy
cd server; cargo build --release -p everfall-gateway; cargo build -p everfall-worldd; cd ..
cd platform\client-manager; cargo build --release; cd ..\..
```

`efm` is `platform/client-manager/target/release/efm.exe`. Then:

```powershell
efm install check                          # the private client copy and the tools
efm services start <32-hex actor GUID>     # gateway, world server and Caddy
efm start A
efm enter A
efm close A
efm services stop
```

The details are in
[the private client runbook](research/docs/PRIVATE-CLIENT-RUNBOOK.md).

The Steam install stays read-only. The folder of the private client copy is
set in `.azoth/private-install.json` (`AZOTH_PRIVATE_ROOT` overrides it; without
either, commands that need the client stop and say how to set it). Logs are
`.azoth/logs/`. `tools\setup.ps1 -Re -Register` adds Ghidra and Zword and connects
Zword to OpenCode. `deploy\switch-mode.ps1 private` switches host routing and needs
an elevated shell.

What is left of the Python lab (`python ef.py`) is being retired. Only its remaining
analysis tools and probes need `python ef.py setup`.

## Where things live

| Path | What it is |
| --- | --- |
| `ef.py`, `lab/` | What is left of the Python lab. It is being retired |
| `server/crates/everfall-gateway` | The HTTP the client needs before it opens a world |
| `services/world` | The old Python world, kept as a control |
| `services/launcher` | The Steam stub of the private client |
| `platform/` | Client manager (`efm`): starts the services and the private clients |
| `research/atlas` | Facts: concept cards, builds, client functions |
| `research/findings` | What was discovered, one file each, with its evidence |
| `research/runs` | What was tried and what happened |
| `research/pending` | What is left to do |
| `server/` | The authoritative server, in Rust |
| `tools/` | Internal tools, in Blood (`docs/blood.md`) |
| `reverse/` | Decompilation and live probes |
| `deploy/` | Caddy and local certificates |
| `scripts/` | Helpers behind `python ef.py run` |

## Names

Everfall is this project. New World is the game. Azoth is a resource in the
game, and it is also the previous name of this project. The local tool
folder stays `.azoth/` so checkouts that already use it keep working. The
Python package `azoth_world` keeps that import name
for the same reason. None of those words is the server we are building.
