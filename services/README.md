# services/

The game server is Rust, in [`server/`](../server/). This folder holds what is left around it.

| Path | What it does today |
| --- | --- |
| `world/` | DTLS session. It can replay a capture so the client can be watched |
| `launcher/` | The Steam stub of the private client |
| `docs/` | How the gateway works |

`efm services start` starts Caddy, the gateway and the Rust world. The replay is
allowed to emit a captured body while its concept card
still calls that body unknown. It does not decide position, items, or currency.

Channel and region HTTP stay here until their JSON fields are named the
same way as a world message. The world server that replaces the replay is
Rust, in [`server/`](../server/), one named message at a time. The replay
stays as its control.

Nested notes: [`AGENTS.md`](AGENTS.md).
