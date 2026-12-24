# Architecture

Everfall is a private New World server. The authoritative server is Rust, in
`server/`, and so is the HTTP gateway. The old Python world can still replay a capture
for comparison. A message is encoded only after its concept card names the fields.

```text
New World client
    |  HTTPS
    v
  Caddy  ----  everfall-gateway (Rust)     channel document, login, world list
    |
    |  DTLS
    v
  everfall-worldd (Rust)          the world
  or the Python world             measuring lab, captured ladder allowed
```

| Path | Owns |
| --- | --- |
| `server/crates/everfall-gateway` | HTTP the client needs before it opens the world |
| `services/world` | The old Python world, kept as a control |
| `services/launcher` | Private client copy and launch |
| `platform/client-manager` | `efm`: starts and drives the private clients. Developer tool |
| `research/atlas` | Facts: concept cards, builds, client functions |
| `research/findings` | Discoveries, one file each |
| `research/runs` | Tests, also the failed ones |
| `research/pending` | What is left to do |
| `server/` | The authoritative world server |
| `tools/` | Internal tools in Blood |
| `reverse/` | Analysis tools and probes in Rust, per-build corpora |
| `deploy/` | Caddy, local certificates, host routing |
| `docs/archive/` | Older plans, including the Rust workspace design |

There is no player launcher in the tree. The prototype, `platform/launcher`, was removed; it is
in git history, last present in `f52f29d1`.

The world process owns the simulation and the socket.
It does not own accounts. The gateway does not own positions. Encoders do not
own game rules. A capture transformer, when we need one, is a separate crate
and is the only place an unnamed byte may live.
