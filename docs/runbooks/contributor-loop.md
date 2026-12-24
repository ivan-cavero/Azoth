# Contributor loop

Day to day on Everfall. The current step is `STATUS.md`. How the server
grows is in the `everfall-server` skill.

## Clone

```powershell
git clone <repo>
cd <repo>
tools\setup.ps1                    # once: Caddy, checked against toolchain.lock.json
efm install check                  # the private client copy and the tools
efm services start                 # gateway, world server, Caddy
efm start A; efm enter A           # private client
```

How to build `efm` and the servers is in the [README](../../README.md#run). Logs are
under `.azoth/logs/`. `tools\setup.ps1 -Re` adds Ghidra and Zword; that download is large.

The server is a Rust workspace in `server/`; run `cargo` from there. The knowledge
tool is written in Blood; run it with `tools\blood.ps1` (see `docs/blood.md`). A
message is encoded only after its concept card names the fields.

## Tests

```text
cd server; cargo test --workspace --locked; cd ..
tools\blood.ps1 checks all
tools\blood.ps1 records check
```

A change to the lab should say what the client did, or what a unit test now
locks. A green test that only compares captured bytes does not close a
meaning row.

## Several agents

One writer per worktree or folder. Changes to the wire, privacy, the economy or login get
a check by someone other than their author.
