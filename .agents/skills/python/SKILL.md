---
name: python
description: >-
  Rules for changing or retiring the Everfall Python lab: ef.py, lab/, services/
  and scripts/. Use when fixing the gateway, the replay world, the launcher or a
  helper script, or when deleting one.
paths:
  - "ef.py"
  - "lab/**/*.py"
  - "scripts/**/*.py"
  - "services/**/*.py"
---

# Python

The lab is being retired (ADR 0012). The real server is Rust, in `server/`; the login and world list still come from the Python gateway. Fix what is in use, and write nothing new in Python: a new tool is Rust or Blood. Before deleting a file, record what it measured (`research/KNOWLEDGE.md`) and check that nothing calls it.

Load `protocols` when a change sends or parses a client message, and `security` when it touches tickets, certs, or the private client.

Detail and the `ef.py` map: [REFERENCE.md](references/REFERENCE.md).

## Shape

- `python ef.py` is the only command of the lab.
- Helpers live in `scripts/<kind>/` and `scripts/catalog.json`. A file under `scripts/` that is not in the catalog fails CI.
- Gateway code stays on the standard library. The world may use pyOpenSSL for DTLS.
- Type hints on new functions. Match the file's quote and import style.

## ef.py

`ef.py` is the console script. The work is in `lab/`. Do not add a command to `ef.py`.

`local_env` does not rewrite PATH for the Rust/MinGW toolchain. The Python world links DTLS through pyOpenSSL.

## Lab behavior

A captured blob may stay only while its concept card or `research/UNNAMED.md` calls it unknown. Say that in the change. Do not add a permanent game rule that exists only in Python.

## Before you finish

- [ ] `python ef.py gateway test` or `python ef.py world test` when that service changed
- [ ] No new machine-specific home path
- [ ] The script catalog check still passes if you added a helper
