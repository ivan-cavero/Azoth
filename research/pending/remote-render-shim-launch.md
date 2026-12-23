---
id: pending-remote-render-shim-launch
title: Start the temporary remote-render shim with the client
area: client-tools
priority: next
state: open
blocked_by:
system:
sources: [docs/archive/logs/status.md:63]
---

Finished when one command opens a client with the shim attached to that client, and the run says that the shim is not the real route.

## Notes

- Apply writes A+E per remote (renderNode+0x40 |= 0x10; CCCharInstance+0xcf0 &= ~0x2000), optionally moving bodies via rn+0x480 for a demo. Not the real route. State when collected: Next (d); only the standalone probe frida-remote-render-shim.py is committed (f3a7db84). (`docs/archive/logs/status.md:63`)
