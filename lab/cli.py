"""Argument dispatch. ef.py only calls main."""

from __future__ import annotations

import sys

from lab.catalog import resolve_script
from lab.env import local_env
from lab.paths import ROOT
from lab.tools import reverse_tool, run_probe, run_script


def main(usage: str | None = None) -> int:
    argv = sys.argv[1:]
    if not argv:
        print(usage or "usage: python ef.py <command>")
        return 0
    head, *rest = argv
    if head == "setup":
        bootstrap = resolve_script("bootstrap")
        assert bootstrap is not None
        return subprocess_call(bootstrap, rest)
    if head == "doctor":
        doctor = resolve_script("doctor")
        assert doctor is not None
        return subprocess_call(doctor, rest)
    if head == "run":
        return run_script(rest)
    if head == "probe":
        return run_probe(rest)
    if head == "re":
        return reverse_tool(rest)
    print(usage or "usage: python ef.py <command>")
    return 2


def subprocess_call(script, args: list[str]) -> int:
    import subprocess

    return subprocess.call(
        [sys.executable, str(script), *args],
        cwd=ROOT,
        env=local_env(),
    )