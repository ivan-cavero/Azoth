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

# Machine-local pointer to the private client, which lives outside git.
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


LOCATION_HELP = (
    "the private client's location is not set: write "
    '{"root": "<folder>", "source": "<Steam New World folder>"} to '
    ".azoth/private-install.json, or set AZOTH_PRIVATE_ROOT"
)


def configured_private_root() -> Path | None:
    """The private client's folder, or None on a machine that has not set one."""
    override = _configured_path(os.environ.get("AZOTH_PRIVATE_ROOT"))
    return override or _configured_path(private_install_config().get("root"))


def private_root() -> Path:
    root = configured_private_root()
    if root is None:
        raise SystemExit(LOCATION_HELP)
    return root


# For constants built at import, which must not fail on a checkout with no
# client (CI): the path never exists and its name says why.
ROOT_OR_UNSET = configured_private_root() or ROOT / "private-client-location-not-set"
