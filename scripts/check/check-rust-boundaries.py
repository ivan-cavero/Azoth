#!/usr/bin/env python3
"""Fail when a server crate crosses the boundary its role allows.

  - every crate under server/crates is named everfall-* and inherits the workspace lints
  - everfall-sim has no dependency and no I/O, socket, thread or wire import
  - openssl is a dependency of everfall-net only, and `openssl::` appears nowhere else
  - only everfall-worldd may depend on everfall-net
  - std::env appears only in the world binary configuration
  - Opaque::new call sites outside tests do not grow

Usage:
    python scripts/check/check-rust-boundaries.py
"""

from __future__ import annotations

import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CRATES = ROOT / "server" / "crates"
SIM_FORBIDDEN = re.compile(
    r"\b(std::(net|fs|io|env|process|thread)|tokio|openssl|everfall_(wire|net|world))\b"
)
OPENSSL = re.compile(r"\bopenssl::")
STD_ENV = re.compile(r"\bstd::env\b")
OPAQUE_NEW = re.compile(r"\bOpaque::new\(")
# Measured 2026-12-06: six call sites, each carrying an Atlas id. Lower it when a
# field gets a name; raising it means a new unnamed byte run.
OPAQUE_NEW_MAX = 6
DEPENDENCY_TABLES = ("dependencies", "dev-dependencies", "build-dependencies")


def dependencies(manifest: dict) -> set[str]:
    return {name for table in DEPENDENCY_TABLES for name in manifest.get(table, {})}


def is_binary_config(source: Path, crate: Path) -> bool:
    return crate.name == "everfall-worldd" and source == crate / "src" / "config.rs"


def crate_problems(crate: Path) -> tuple[list[str], int]:
    name = crate.name
    manifest = tomllib.loads((crate / "Cargo.toml").read_text(encoding="utf-8"))
    problems: list[str] = []
    if manifest.get("package", {}).get("name") != name or not name.startswith("everfall-"):
        problems.append(f"{name}: crate and folder must share one everfall-* name")
    if manifest.get("lints", {}).get("workspace") is not True:
        problems.append(f"{name}: Cargo.toml must set [lints] workspace = true")

    deps = dependencies(manifest)
    if name == "everfall-sim" and deps:
        problems.append(f"everfall-sim: depends on {sorted(deps)}; the simulation depends on nothing")
    if name != "everfall-net" and "openssl" in deps:
        problems.append(f"{name}: depends on openssl; OpenSSL stays in everfall-net")
    if name != "everfall-worldd" and "everfall-net" in deps:
        problems.append(f"{name}: depends on everfall-net; only everfall-worldd may")

    opaque_sites = 0
    for source in sorted((crate / "src").rglob("*.rs")):
        rel = source.relative_to(ROOT).as_posix()
        text = source.read_text(encoding="utf-8")
        if name == "everfall-sim" and (hit := SIM_FORBIDDEN.search(text)):
            problems.append(f"{rel}: `{hit.group(0)}` in the simulation crate")
        if name != "everfall-net" and OPENSSL.search(text):
            problems.append(f"{rel}: `openssl::` outside everfall-net")
        if STD_ENV.search(text) and not is_binary_config(source, crate):
            problems.append(f"{rel}: `std::env` outside a binary's config")
        opaque_sites += len(OPAQUE_NEW.findall(text))
    return problems, opaque_sites


def main() -> int:
    if not CRATES.is_dir():
        print("check-rust-boundaries: ok (no server/crates)")
        return 0
    problems: list[str] = []
    opaque_sites = 0
    crates = sorted(p for p in CRATES.iterdir() if (p / "Cargo.toml").is_file())
    for crate in crates:
        found, sites = crate_problems(crate)
        problems.extend(found)
        opaque_sites += sites
    if opaque_sites > OPAQUE_NEW_MAX:
        problems.append(
            f"{opaque_sites} Opaque::new call sites (max {OPAQUE_NEW_MAX}); "
            "name the field in research/atlas/meanings.md instead of adding a run"
        )
    if problems:
        for problem in problems:
            print(f"check-rust-boundaries: FAIL: {problem}", file=sys.stderr)
        return 1
    print(f"check-rust-boundaries: ok ({len(crates)} crates, {opaque_sites}/{OPAQUE_NEW_MAX} opaque sites)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())