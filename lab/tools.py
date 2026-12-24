"""Script and probe dispatch."""

from __future__ import annotations

import ast
import subprocess
from pathlib import Path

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


def run_probe(args: list[str]) -> int:
    if not args:
        print("usage: python ef.py probe <probe-name> [args] | python ef.py probe list")
        return 2
    if args[0] == "list":
        probe_dir = ROOT / "reverse" / "probes" / "client"
        for path in sorted(probe_dir.glob("frida-*.py")):
            try:
                description = ast.get_docstring(ast.parse(path.read_text(encoding="utf-8")))
            except (OSError, SyntaxError):
                description = None
            summary = description.splitlines()[0] if description else ""
            print(f"{path.stem:34} {summary}")
        return 0
    name = args[0] if args[0].endswith(".py") else f"{args[0]}.py"
    if Path(name).name != name:
        print("probe name must be a filename under reverse/probes/client")
        return 2
    probe = ROOT / "reverse" / "probes" / "client" / name
    if not probe.is_file():
        print(f"probe not found: {probe}")
        return 2
    source = probe.read_text(encoding="utf-8")
    # Without the shared chooser a probe may silently take the first client it finds.
    if "choose_client(" not in source and _running_clients() > 1:
        print(f"{name} cannot choose between clients. Leave one open, or add choose_client() to it.")
        return 2
    if "require_build(" not in source:
        print(f"WARNING: {name} does not check the client build. Its addresses may belong to 1.400.")
    return subprocess.call([app_python(), str(probe), *args[1:]], cwd=ROOT, env=local_env())


def _running_clients() -> int:
    listing = subprocess.run(
        ["tasklist", "/FI", "IMAGENAME eq NewWorld.exe", "/FO", "CSV", "/NH"],
        capture_output=True, text=True, check=True,
    ).stdout
    return listing.lower().count('"newworld.exe"')
