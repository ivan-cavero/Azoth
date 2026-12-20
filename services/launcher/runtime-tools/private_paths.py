"""Resolve the selected private runtime and its read-only install source.

The machine-local pointer is .azoth/private-install.json; AZOTH_PRIVATE_ROOT
overrides it when a caller needs an explicit tree. The tracked fallback remains
the repo-local private-client path.
"""

from __future__ import annotations

import json
import os
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
POINTER = REPO / ".azoth" / "private-install.json"


def install_config() -> dict:
    try:
        data = json.loads(POINTER.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return {}
    return data if isinstance(data, dict) else {}


def _absolute(value: object, base: Path) -> Path | None:
    if not isinstance(value, str) or not value.strip():
        return None
    path = Path(value).expanduser()
    return path if path.is_absolute() else base / path


def private_root() -> Path:
    override = os.environ.get("AZOTH_PRIVATE_ROOT")
    if override and override.strip():
        path = Path(override).expanduser()
        return path if path.is_absolute() else REPO / path
    configured = _absolute(install_config().get("root"), REPO)
    return configured if configured is not None else REPO / "private-client"


def private_exe() -> Path:
    return private_root() / "runtime" / "Bin64" / "NewWorld.exe"


def source_root() -> Path:
    override = os.environ.get("AZOTH_GAME_INSTALL")
    if override and override.strip():
        return Path(override).expanduser()
    configured = _absolute(install_config().get("source"), REPO)
    if configured is not None:
        return configured
    return Path(r"C:\Program Files (x86)\Steam\steamapps\common\New World")


def source_exe() -> Path:
    return source_root() / "Bin64" / "NewWorld.exe"
