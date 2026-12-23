# services/ agent notes

This is the measuring lab. Root `AGENTS.md` still applies.

## Rules

- The real server is `server/`, in Rust. Do not treat these packages as the
  long-term game. They exist so a client can be observed.
- A captured body may stay if its concept card still calls it
  unknown. Say so in the change.
- Gateway uses the standard library. The world may use pyOpenSSL for DTLS.
- Preserve a measured behaviour when you change the lab. Write the result
  as a finding in `research/findings/`.
