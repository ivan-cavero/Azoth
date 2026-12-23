---
id: run-20261223-efm-live
date: 2026-12-23
title: Do the new efm commands work on a live client?
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server: 03c107051b8463383353d091f4ef7bce4b5efd624f8fab521ac1fec31a0cf36c
folder: .azoth/logs/runs/run-20261223-efm-live
findings: []
---

## Question

Do `text`, scan-code `key`, `shrink`, `diff`, `segments`, `snapshot` and `restart` work with
the game running?

## Setup

One private client in slot A, `everfall-worldd` (debug build, `EVERFALL_INPUT_VERBOSE=1`),
Caddy and `everfall-gateway`.

## Result

| Command | Measured |
| --- | --- |
| `start`, `enter` | In the world 52.3 s after launch |
| `restart` | In the world 61.9 s after launch |
| `key A 0x11 1200` (W) | Walked about 6.6 m, seen in the position, the server log and pictures |
| `key A 0x0F 700` (Tab) | Opened the inventory; `0x01` (Esc) closed it |
| `text` as injected keys | Failed: the open chat stayed empty, and outside it the letters acted as game keys |
| `text` as `WM_CHAR` | The chat showed `Hola Efm 123` and its counter went from 200 to 188 |
| `text` with `ñ` and `中` | `ñ` arrived; `中` appeared as `?` |
| `shrink` | 1280x720 PNG of 2.4 MB to a 768x432 JPEG of about 60 KB |
| `segments A walk` | 8 segments in 34 s; the character moved about 22 m |
| `snapshot A` | Kept `Game.log`, gateway rows, `run.json` and 151,394 world log lines |

`efm text` now posts `WM_CHAR`. The text field must be open first.

The `segments` run started with the chat still open and text in it, so it does not show
what each segment does alone.

## Not tested

- Text in the game console.
- The effect of an extended key: `0xE048` was sent and nothing visible changed.
- A person taking over the client while a key is held.
