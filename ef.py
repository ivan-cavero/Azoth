#!/usr/bin/env python3
"""What is left of the Python lab. `efm` starts and stops the game and its services.

  python ef.py setup [--core|--re|--all|--purge]  # Python and its packages (core = default)
  python ef.py doctor             # checklist: Python and Caddy
  python ef.py re list            # list maintained RE workflows
  python ef.py re decompile ...   # focused native analysis
  python ef.py re corpus ...      # full build-specific pseudocode pass
  python ef.py re campaign ...    # incremental phase-scoped decompilation
  python ef.py probe <name>       # run a client reverse-engineering probe
  python ef.py run list|<stem> …  # helpers under scripts/<kind>/ (catalog.json)

Runtime files and logs live under .azoth/ (gitignored). See
docs/runbooks/contributor-loop.md and scripts/README.md.
"""

from __future__ import annotations

import sys

from lab.cli import main

if __name__ == "__main__":
    raise SystemExit(main(__doc__))
