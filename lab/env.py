"""Process environment for lab children.

Rust's MinGW/OpenSSL PATH rewrite is not applied here. The Python world uses
pyOpenSSL and must not inherit a compiler toolchain PATH.
"""

from __future__ import annotations

import os
import sys
from pathlib import Path

from lab.paths import ROOT, TMP


def app_python() -> str:
    """Repo-local interpreter after setup, otherwise the one running ef.py."""
    candidate = ROOT / ".azoth" / "venv" / "Scripts" / "python.exe"
    return str(candidate) if candidate.is_file() else sys.executable


def local_env(overrides: dict[str, str] | None = None) -> dict[str, str]:
    """Keep subprocess scratch files in the checkout, not the user temp."""
    TMP.mkdir(parents=True, exist_ok=True)
    env = os.environ.copy()
    env["TEMP"] = str(TMP)
    env["TMP"] = str(TMP)
    env["PIP_CACHE_DIR"] = str(ROOT / ".azoth" / "cache" / "pip")
    if overrides:
        env.update(overrides)
    return env
