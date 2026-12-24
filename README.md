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

The lab exists so we can watch the client. `python ef.py dev` starts three
local programs:

- Caddy terminates local HTTPS.
- The gateway answers the HTTP the client uses before a world: the channel
  document, login, and the world list.
- The world speaks DTLS and can replay a captured session.

That replay can put a client on a loading screen. It does not decide the
game. When a meaning is written down, the real server grows by one message:
the simulation decides, the encoder writes the named fields, and the socket
sends the result. Crypto stays off the 20 ms tick. The stock client remains
the test. A patched client, later, would be a second protocol beside this
one, not a way around an unnamed field.

The current step is [`STATUS.md`](STATUS.md).

## Run

`python ef.py` is the only command. On Windows, any Python 3.11 or newer
can run the first setup. Setup installs the pinned interpreter, the
virtualenv, and Caddy under `.azoth/`.

```text
python ef.py setup
python ef.py doctor
python ef.py dev
efm start A
efm enter A
python ef.py status
python ef.py stop
```

`python ef.py dev` starts the Python lab's world on UDP 9000. To run the Rust
server instead, follow
[the private client runbook](research/docs/PRIVATE-CLIENT-RUNBOOK.md).

The Steam install stays read-only. The folder of the private client copy is
set in `.azoth/private-install.json` (`AZOTH_PRIVATE_ROOT` overrides it; without
either, commands that need the client stop and say how to set it). Logs are `.azoth/logs/`. `python ef.py setup --re` adds
Ghidra and Zword; `tools\setup.ps1 -Re -Register` downloads/verifies Zword and wires
its MCP server and skill into OpenCode. `python ef.py mode private` switches
host routing and needs an elevated shell.

## Where things live

| Path | What it is |
| --- | --- |
| `ef.py`, `lab/` | The command. It starts and stops processes. It is not the game. |
| `server/crates/everfall-gateway` | The HTTP the client needs before it opens a world |
| `services/world` | The DTLS measuring lab, including capture replay |
| `services/launcher` | How the private client is started |
| `platform/` | Client manager (`efm`) |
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
The Python package `azoth_world` keeps that import name
for the same reason. None of those words is the server we are building.
