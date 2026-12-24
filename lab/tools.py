"""Script dispatch."""

from __future__ import annotations

import subprocess

from lab.catalog import resolve_script, script_catalog
from lab.env import app_python, local_env
from lab.paths import ROOT


def run_script(args: list[str]) -> int:
    if not args or args[0] in {"list", "--help", "-h"}:
        print("usage: python ef.py run <script-stem|path> [args]")
        print("catalog: scripts/catalog.json  (by kind under scripts/<kind>/)")
        by_kind: dict[str, list[str]] = {}
        for stem, meta in sorted(script_catalog().items()):
            by_kind.setdefault(str(meta.get("kind", "?")), []).append(stem)
        for kind in sorted(by_kind):
            print(f"  [{kind}]")
            for stem in by_kind[kind]:
                print(f"    {stem}")
        return 0
    script = resolve_script(args[0])
    if script is None:
        print(f"script not found: {args[0]} (try `python ef.py run list`)")
        return 2
    return subprocess.call([app_python(), str(script), *args[1:]], cwd=ROOT, env=local_env())
