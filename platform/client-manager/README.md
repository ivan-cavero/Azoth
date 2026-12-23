# Everfall Client Manager

Runs up to four private New World clients (A to D) for agents and people, on Windows.
Internal tool. It never uses the retail install and never moves the user's mouse or keyboard.

```text
cargo build --release
target/release/efm.exe            # the window
target/release/efm.exe status     # any command; prints one JSON object per line
```

Gateway, world server and Caddy must be running (`python ef.py dev`).

## For agents

1. `efm start A`, then `efm enter A`. It goes through title, menu and queue by itself.
2. Act with `key`, `click`, `look`, `wheel`. Look with `capture` (a PNG path; its pixels are the X Y that `click` takes). Read `status`, `logs A`, `server`.
3. `efm unlock A` when finished, or `efm close A`.

Set `EFM_AGENT` to your name. Commands reserve the client for two minutes.

| Error starts with | Meaning |
| --- | --- |
| `needs_you:` | `enter` met something unexpected, such as a welcome message or first-time setup. Look at the picture it names, answer it, run `enter` again. |
| `disconnected:` | The game lost the server and cannot enter again. Run `efm restart A`: it closes, launches and enters. |
| `busy:` | Another agent has the client. |
| `human_control:` | A person has the client. Wait until `status` says otherwise. |

## For people

Take control shows the client's own desktop. The bar at the top, or Ctrl+F12, brings you back.
Agents can use the client again once you leave, unless you choose to keep it.

## Limits

- The input and frame counter addresses belong to one client build. `efm doctor` checks it.
- All clients share one settings profile in `%APPDATA%/AGS/New World`, also with your own private client.
- Captures older than 7 days are deleted at the next launch. Copy the ones you want to keep.
- The world server drops a client after 30 s without hearing from it.
- Walking and position come from the world server log and need `EVERFALL_INPUT_VERBOSE=1`.

## Tests

`cargo test` includes `tests/e2e.rs`, which presses the window's buttons without showing it and checks the locks.

Build only into `target/debug` and `target/release`. Never add another target folder: each one takes gigabytes. With clients running, build with `-j 8`: a build that takes every core makes the world server drop them.
