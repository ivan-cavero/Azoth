# Scripts

Operator and research helpers. **Do not add new tools as a flat pile** — put
them under a kind folder and register them in `catalog.json`.

## Run

```text
python ef.py run list                 # catalog by kind
python ef.py run <stem> [args]        # e.g. build-audit
python ef.py setup                    # Python and its packages
```

Stems resolve via `scripts/catalog.json`. Prefer `ef.py run` over hard-coded
paths in docs and agents.

## Layout

| Folder | Owns |
| --- | --- |
| `toolchain/` | `bootstrap`: Python and its packages |
| `export/` | Capture → fixture exporters for `research/fixtures/` |
| `measure/` | Logs, ACK, walk, inventory grammar, parity checks |
| `gui/` | `send-input.py`, used only by `patch-exit-to-menu.py` |
| `wire/` | Decode / inject REP helpers |
| `re/` | Descriptor/codec helpers (heavy RE stays in `reverse/tools/`) |
| `ops/` | `build-audit`: checks the records against the client build |

## No new scripts here

Python is being retired ([ADR 0012](../docs/adr/0012-rust-only.md)). The repository
checks are Blood, in `tools/everfall-checks/`: `tools\blood.ps1 checks all`. When a
script is deleted, remove it from `catalog.json` too.

## Retention

Keep a helper only while it has a caller, a measured operator use, or unique
reproduction value. Frida probes live in `reverse/everfall-probe`; launcher patches
under `services/launcher/runtime-tools/`.
