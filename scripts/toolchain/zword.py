#!/usr/bin/env python3
"""Install pinned Zword and register it with OpenCode for this user.

Downloads the official Windows x86-64 release pinned in toolchain.lock.json,
checks its SHA-256 and both executables against the bundled SHA256SUMS,
extracts it under .azoth/tools/zword/<version>, adds the MCP server to the
global OpenCode config, and copies the bundled zword agent skill.

  python ef.py run zword
  python ef.py run zword --print
  python ef.py run zword --no-client --no-skill
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).resolve().parent))
import bootstrap  # noqa: E402

LOCK = ROOT / "toolchain.lock.json"
BINARIES = ("zword.exe", "zword-mcp.exe")


def zword_data_root() -> Path:
    local = os.environ.get("LOCALAPPDATA") or os.environ.get("XDG_DATA_HOME")
    if local:
        return Path(local).expanduser() / "zword"
    return Path.home() / ".local" / "share" / "zword"


def opencode_config_dir() -> Path:
    configured = os.environ.get("OPENCODE_CONFIG_DIR")
    if configured:
        return Path(configured).expanduser()
    xdg = os.environ.get("XDG_CONFIG_HOME")
    base = Path(xdg).expanduser() if xdg else Path.home() / ".config"
    return base / "opencode"


def verify_binary(target: Path, *, quiet: bool = False) -> bool:
    sums = target / "SHA256SUMS"
    if not sums.is_file():
        if quiet:
            return False
        raise RuntimeError(f"missing {sums}")
    expected: dict[str, str] = {}
    for line in sums.read_text(encoding="utf-8").splitlines():
        parts = line.split()
        if len(parts) == 2:
            expected[parts[1]] = parts[0]
    for name in BINARIES:
        path = target / name
        if not path.is_file():
            if quiet:
                return False
            raise RuntimeError(f"missing {path}")
        actual = bootstrap.sha256(path)
        if expected.get(name, "").lower() != actual.lower():
            if quiet:
                return False
            raise RuntimeError(f"SHA-256 mismatch for {path}: {actual}")
    return True


def ensure_binary(spec: dict[str, str]) -> Path:
    target = bootstrap.TOOLS / "zword" / spec["version"]
    if verify_binary(target, quiet=True):
        return target
    archive = bootstrap.download("zword", spec)
    bootstrap.safe_extract(archive, target)
    verify_binary(target)
    (target / ".azoth-complete.json").write_text(
        json.dumps(spec, indent=2) + "\n", encoding="utf-8"
    )
    return target


def mcp_args(mcp: Path, store: Path, samples: Path) -> list[str]:
    return [
        str(mcp),
        "--store",
        str(store),
        "--import-root",
        str(samples),
        "--tools",
        "compact",
        "--allow-path-open",
        "--call-budget-ms",
        "30000",
    ]


def configure_opencode(mcp: Path, store: Path, samples: Path) -> None:
    command = mcp_args(mcp, store, samples)
    cli = shutil.which("opencode")
    if cli:
        listed = subprocess.run(
            [cli, "mcp", "list"], capture_output=True, text=True, check=False
        )
        if any("zword" in line for line in (listed.stdout + listed.stderr).splitlines()):
            print("OpenCode MCP: zword already configured (left unchanged)")
            return
        result = subprocess.run(
            [cli, "mcp", "add", "zword", "--global", "--", *command], check=False
        )
        if result.returncode == 0:
            print("OpenCode MCP: zword configured globally")
            return
        print(
            "OpenCode CLI registration failed; trying the bundled zword-mcp setup.",
            file=sys.stderr,
        )
    config_dir = opencode_config_dir()
    if config_dir.is_dir():
        result = subprocess.run(
            [
                str(mcp),
                "setup",
                "--client",
                "opencode",
                "--store",
                str(store),
                "--import-root",
                str(samples),
                "--tools",
                "compact",
            ],
            check=False,
        )
        if result.returncode == 0:
            print("OpenCode MCP: zword configured globally")
            return
        print(
            "zword-mcp setup did not complete; add this MCP command manually:",
            file=sys.stderr,
        )
    else:
        print(f"OpenCode config directory not found at {config_dir}; add this MCP command manually:")
    print("  " + subprocess.list2cmdline(command))


def install_skill(target: Path) -> Path:
    source = target / "skills" / "zword"
    if not (source / "SKILL.md").is_file():
        raise RuntimeError(f"Zword archive did not contain {source / 'SKILL.md'}")
    destination = opencode_config_dir() / "skills" / "zword"
    destination.parent.mkdir(parents=True, exist_ok=True)
    shutil.copytree(source, destination, dirs_exist_ok=True)
    print(f"OpenCode skill: {destination}")
    return destination


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--print", dest="dry_run", action="store_true", help="show paths and MCP command only")
    parser.add_argument("--no-client", action="store_true", help="do not change OpenCode MCP config")
    parser.add_argument("--no-skill", action="store_true", help="do not copy the OpenCode skill")
    args = parser.parse_args()

    if sys.platform != "win32":
        print("Zword installer supports Windows x86-64 only.", file=sys.stderr)
        return 2

    try:
        spec = json.loads(LOCK.read_text(encoding="utf-8"))["tools"]["zword"]
        target = bootstrap.TOOLS / "zword" / spec["version"]
        data_root = zword_data_root()
        store, samples = data_root / "store", data_root / "samples"
        if args.dry_run:
            print(f"zword {spec['version']} -> {target}")
            print(f"store: {store}")
            print(f"import root: {samples}")
            print(f"skill: {opencode_config_dir() / 'skills' / 'zword'}")
            print("MCP command: " + subprocess.list2cmdline(mcp_args(target / "zword-mcp.exe", store, samples)))
            return 0
        target = ensure_binary(spec)
        if not args.no_client:
            configure_opencode(target / "zword-mcp.exe", store, samples)
        if not args.no_skill:
            install_skill(target)
    except (OSError, ValueError, RuntimeError) as exc:
        print(f"zword install failed: {exc}", file=sys.stderr)
        return 1
    print("Zword ready. Restart OpenCode, then use the zword MCP tools.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
