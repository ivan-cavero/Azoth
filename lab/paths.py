"""Checkout paths. Import this instead of repeating Path(__file__)."""

from __future__ import annotations

import json
import os
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCRIPTS = ROOT / "scripts"
STATE = ROOT / ".azoth" / "state"
LOGS = ROOT / ".azoth" / "logs"
TMP = ROOT / ".azoth" / "tmp"

# Machine-local pointer created by private install preparation. The tracked
# default stays the repo-local private-client tree; a machine can point it at an
# independent portable copy (for example on another drive) without a code edit.
POINTER = ROOT / ".azoth" / "private-install.json"


def private_install_config() -> dict:
    try:
        data = json.loads(POINTER.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return {}
    return data if isinstance(data, dict) else {}


def _configured_path(value: object) -> Path | None:
    if not isinstance(value, str) or not value.strip():
        return None
    candidate = Path(value).expanduser()
    return candidate if candidate.is_absolute() else (ROOT / candidate)


def private_root() -> Path:
    override = os.environ.get("AZOTH_PRIVATE_ROOT")
    if override and override.strip():
        candidate = Path(override).expanduser()
        return candidate if candidate.is_absolute() else (ROOT / candidate)
    configured = _configured_path(private_install_config().get("root"))
    return configured if configured is not None else ROOT / "private-client"


PRIVATE = private_root()
PRIVATE_RUNTIME = PRIVATE / "runtime"
PRIVATE_CONFIG = PRIVATE / "config"
PRIVATE_PROFILE = PRIVATE / "profile"
PRIVATE_CACHE = PRIVATE / "cache"
PRIVATE_LOGS = PRIVATE / "logs"
PRIVATE_STATE = PRIVATE / "state"
