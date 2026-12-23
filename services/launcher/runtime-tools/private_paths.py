"""Resolve the selected private runtime and its read-only install source.

lab/paths.py owns where the private client is; this adds the exe and the
Steam install it was copied from.
"""

from __future__ import annotations

import os
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.append(str(REPO))
from lab.paths import private_install_config, private_root  # noqa: E402


def private_exe() -> Path:
    return private_root() / "runtime" / "Bin64" / "NewWorld.exe"


def source_root() -> Path:
    override = os.environ.get("AZOTH_GAME_INSTALL")
    if override and override.strip():
        return Path(override).expanduser()
    configured = private_install_config().get("source")
    if configured:
        return REPO / Path(configured).expanduser()
    return Path(r"C:\Program Files (x86)\Steam\steamapps\common\New World")


def source_exe() -> Path:
    return source_root() / "Bin64" / "NewWorld.exe"
