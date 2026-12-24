# Contributor loop

Day to day on Everfall. The current step is `STATUS.md`. How the server
grows is in the `everfall-server` skill.

## Clone

```text
git clone <repo>
cd <repo>
python ef.py setup          # Windows, once: pinned Python and Caddy
python ef.py doctor
python ef.py dev        # gateway, world, Caddy
efm start A; efm enter A   # private client
```

Logs are under `.azoth/logs/`. `python ef.py setup --re` adds Ghidra. That
download is large. `python ef.py setup --purge` removes the local tools.

The server is a Rust workspace in `server/`; run `cargo` from there. The knowledge
tool is written in Blood; run it with `tools\blood.ps1` (see `docs/blood.md`). A
message is encoded only after its concept card names the fields.

## Tests

```text
python ef.py gateway test
python ef.py world test
python ef.py doctor
cd server; cargo test --workspace --locked
tools\blood.ps1 records check
```

A change to the lab should say what the client did, or what a unit test now
locks. A green test that only compares captured bytes does not close a
meaning row.

## Several agents

One writer per worktree or folder. Changes to the wire, privacy, the economy or login get
a check by someone other than their author.
