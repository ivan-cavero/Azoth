# Architecture

Everfall is a private New World server. The authoritative server is Rust, in
`server/`. The Python lab still serves the HTTP side and can replay a capture for
comparison. A message is encoded only after its concept card names the fields.

```text
New World client
    |  HTTPS
    v
  Caddy  ----  Python gateway     channel document, login, world list
    |
    |  DTLS
    v
  everfall-worldd (Rust)          the world
  or the Python world             measuring lab, captured ladder allowed
```

| Path | Owns |
| --- | --- |
| `services/gateway` | HTTP the client needs before it opens the world |
| `services/world` | DTLS lab and the current entry ladder |
| `services/launcher` | Private client copy and launch |
| `platform/web` | Public site. GitHub Pages builds this directory |
| `platform/launcher` | Future player launcher. Not the way we start the game today |
| `research/atlas` | Facts: concept cards, builds, client functions |
| `research/findings` | Discoveries, one file each |
| `research/pending` | What is left to do |
| `server/` | The authoritative world server |
| `tools/` | Internal tools in Blood |
| `reverse/` | Decompilation tools, probes, per-build corpora |
| `deploy/` | Caddy, local certificates, host routing |
| `docs/PLAN.md` | How the real server is allowed to grow |
| `docs/archive/` | Older plans, including the Rust workspace design |

The world process owns the simulation and the socket.
It does not own accounts. The gateway does not own positions. Encoders do not
own game rules. A capture transformer, when we need one, is a separate crate
and is the only place an unnamed byte may live.
