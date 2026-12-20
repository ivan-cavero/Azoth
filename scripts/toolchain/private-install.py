#!/usr/bin/env python3
r"""Check a portable private New World install and this computer's dependencies.

Read-only. Resolves the selected private root from --root, AZOTH_PRIVATE_ROOT,
or .azoth/private-install.json (falling back to private-client) and the source
install from --source, AZOTH_GAME_INSTALL, or the pointer's source. Confirms the
private runtime is a physically independent copy with the DTLS disk patch,
checks the separated config/profile/cache/logs/state directories, and lists the
tools a computer needs to run the lab and everfall-worldd.

  python ef.py run private-install
  python ef.py run private-install --root "D:\Games\New World Private" --source "D:\Games\New World"
"""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
from lab.paths import private_install_config  # noqa: E402

BUILDS = ROOT / "research" / "atlas" / "builds.json"
PATCH_SCRIPT = ROOT / "scripts" / "patch" / "patch-dtls-disk.py"
RUNTIME_CONFIGS = ("bootstrap.cfg", "engine.json", "PaksList.lst", "system_windows_pc.cfg", "typeindex.json")
LAYOUT_DIRS = ("config", "profile", "cache", "logs", "state")


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def is_reparse(path: Path) -> bool:
    if path.is_symlink():
        return True
    is_junction = getattr(path, "is_junction", None)
    return bool(is_junction and is_junction())


def tree_summary(root: Path) -> tuple[int, int] | None:
    if not root.is_dir():
        return None
    count = 0
    total = 0
    for directory, _dirs, files in os.walk(root):
        for name in files:
            try:
                size = (Path(directory) / name).stat().st_size
            except OSError:
                return None
            count += 1
            total += size
    return count, total


def dtls_site_bytes(exe: Path, source_hash: str) -> tuple[int, bytes] | None:
    spec = importlib.util.spec_from_file_location("patch_dtls_disk", PATCH_SCRIPT)
    if spec is None or spec.loader is None:
        return None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    site = module.SITES.get(source_hash, module.DEFAULT_VA)
    corpus = ROOT / "reverse" / "tools" / "corpus"
    sys.path.insert(0, str(corpus))
    from catalog import PE  # noqa: PLC0415
    offset = PE(exe).va_to_foff(site)
    with exe.open("rb") as handle:
        handle.seek(offset)
        return site, handle.read(6)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root")
    parser.add_argument("--source")
    args = parser.parse_args()

    pointer = private_install_config()
    root = Path(args.root or os.environ.get("AZOTH_PRIVATE_ROOT") or pointer.get("root") or (ROOT / "private-client")).expanduser()
    source_value = args.source or os.environ.get("AZOTH_GAME_INSTALL") or pointer.get("source")
    source = Path(source_value).expanduser() if source_value else None

    checks: list[tuple[bool, str]] = []

    def ok(message: str) -> None:
        checks.append((True, message))
        print(f"OK   {message}")

    def fail(message: str) -> None:
        checks.append((False, message))
        print(f"FAIL {message}")

    def warn(message: str) -> None:
        print(f"WARN {message}")

    print(f"private root: {root}")
    print(f"install source: {source or '<not configured>'}")
    print()

    print("Portable private install")
    if not root.is_dir():
        fail(f"private root missing: {root}")
    else:
        ok(f"private root exists: {root}")
    if pointer:
        ok(".azoth/private-install.json pointer present")
    else:
        warn(".azoth/private-install.json absent; using fallback/default root")
    runtime = root / "runtime"
    if runtime.is_dir() and not is_reparse(runtime):
        ok(f"runtime directory is a real directory: {runtime}")
    else:
        fail(f"runtime missing or a link: {runtime}")
    for name in LAYOUT_DIRS:
        path = root / name
        if path.is_dir() and not is_reparse(path):
            ok(f"{name}/ is a real directory")
        else:
            fail(f"{name}/ missing or a link: {path}")
    for name in RUNTIME_CONFIGS:
        path = runtime / name
        if path.is_file() and not is_reparse(path):
            ok(f"runtime config present and independent: {name}")
        else:
            fail(f"runtime config missing or a link: {path}")

    run_assets = runtime / "assets"
    run_bin = runtime / "Bin64"
    if run_assets.is_dir() and not is_reparse(run_assets):
        paks = list(run_assets.rglob("*.pak"))
        if paks:
            ok(f"runtime assets present as independent directory ({len(paks)} .pak files)")
        else:
            fail(f"runtime assets contain no .pak files: {run_assets}")
    else:
        fail(f"runtime assets missing or a link: {run_assets}")
    if run_bin.is_dir() and not is_reparse(run_bin):
        ok("runtime Bin64 is a real directory")
    else:
        fail(f"runtime Bin64 missing or a link: {run_bin}")

    if source is None:
        fail("install source not configured; pass --source or set AZOTH_GAME_INSTALL")
    elif not source.is_dir():
        fail(f"install source missing: {source}")
    else:
        try:
            if runtime.resolve() == source.resolve() or runtime.resolve().is_relative_to(source.resolve()) or source.resolve().is_relative_to(runtime.resolve()):
                fail(f"source and private runtime overlap: {source} / {runtime}")
            else:
                ok("source and private runtime are separate trees")
        except OSError as exc:
            fail(f"could not compare source and runtime paths: {exc}")
        source_assets = source / "assets"
        source_exe = source / "Bin64" / "NewWorld.exe"
        run_exe = run_bin / "NewWorld.exe"
        if run_exe.is_file() and source_exe.is_file():
            try:
                if os.path.samefile(source_exe, run_exe):
                    fail("private NewWorld.exe shares physical storage with source")
                else:
                    ok("private NewWorld.exe is physically independent from source")
            except OSError as exc:
                fail(f"could not compare executable identities: {exc}")
        if run_assets.is_dir() and source_assets.is_dir():
            try:
                if os.path.samefile(source_assets, run_assets):
                    fail("private assets directory is the source assets directory")
            except OSError:
                pass
            source_summary = tree_summary(source_assets)
            run_summary = tree_summary(run_assets)
            if source_summary and run_summary and source_summary == run_summary:
                ok(f"private assets match source paths/sizes ({run_summary[0]} files, {run_summary[1]} B)")
            else:
                fail(f"private assets differ from source: source={source_summary} runtime={run_summary}")

        try:
            builds = json.loads(BUILDS.read_text(encoding="utf-8"))
            installed = builds["installed"]["sha256"].lower()
            runtime_copy = builds["runtime_copy"]["sha256"].lower()
        except (OSError, KeyError, json.JSONDecodeError) as exc:
            fail(f"could not read build roles: {exc}")
            installed = runtime_copy = ""
        run_hash = sha256(run_exe) if run_exe.is_file() else ""
        source_hash = sha256(source_exe) if source_exe.is_file() else ""
        if source_hash and source_hash == installed:
            ok(f"source NewWorld.exe matches installed build {source_hash[:16]}")
        elif source_hash:
            fail(f"source NewWorld.exe hash differs from installed build: {source_hash}")
        if run_hash and run_hash == runtime_copy:
            ok(f"private NewWorld.exe matches runtime_copy build {run_hash[:16]} (DTLS patch active)")
        elif run_hash or source_hash:
            site = dtls_site_bytes(run_exe, source_hash) if run_exe.is_file() and source_hash else None
            if site and site[1] == bytes.fromhex("e91a01000090"):
                ok(f"private NewWorld.exe carries DTLS site bytes at {site[0]:#x}")
            else:
                fail(f"private NewWorld.exe is not the known DTLS-patched runtime copy: {run_hash}")
        record_path = root / "state" / "client-source.json"
        try:
            record = json.loads(record_path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as exc:
            fail(f"state/client-source.json missing or unreadable: {exc}")
        else:
            if str(record.get("install", "")).casefold() == str(source).casefold() and str(record.get("mode")) == "preserved":
                ok("state/client-source.json records the private preserved copy")
            else:
                fail(f"state/client-source.json does not describe this portable copy: {record}")
        snapshot_path = root / "state" / "source-snapshot.json"
        try:
            snapshot = json.loads(snapshot_path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError):
            warn("state/source-snapshot.json absent; source count/bytes baseline not checked")
        else:
            source_summary = tree_summary(source) if source.is_dir() else None
            if source_summary and source_summary == (int(snapshot["Files"]), int(snapshot["Bytes"])):
                ok("source tree file count/bytes still match recorded baseline")
            elif source_summary:
                warn(f"source tree metadata changed: now={source_summary} baseline={(snapshot.get('Files'), snapshot.get('Bytes'))}")

    print()
    print("Computer dependencies")
    venv_python = ROOT / ".azoth" / "venv" / "Scripts" / "python.exe"
    if venv_python.is_file():
        version = subprocess.run([str(venv_python), "--version"], capture_output=True, text=True, check=False).stdout.strip()
        ok(f"project venv Python: {version}")
        openssl_check = subprocess.run(
            [str(venv_python), "-c", "import OpenSSL; print(OpenSSL.__version__)"],
            capture_output=True, text=True, check=False,
        )
        if openssl_check.returncode == 0:
            ok(f"pyOpenSSL: {openssl_check.stdout.strip()}")
        else:
            fail(f"pyOpenSSL missing in venv: {openssl_check.stderr.strip()}")
    else:
        fail("project venv Python missing: .azoth/venv/Scripts/python.exe (run python ef.py setup)")
    caddy = ROOT / "deploy" / "bin" / "caddy.exe"
    if caddy.is_file():
        result = subprocess.run([str(caddy), "version"], capture_output=True, text=True, check=False)
        ok(f"Caddy: {result.stdout.strip() or 'present'}")
    else:
        fail("Caddy missing: deploy/bin/caddy.exe (run python ef.py setup)")
    worldd = ROOT / "server" / "target" / "debug" / "everfall-worldd.exe"
    if worldd.is_file():
        ok(f"everfall-worldd binary: {worldd.relative_to(ROOT)}")
    else:
        fail("everfall-worldd binary missing: server/target/debug/everfall-worldd.exe (cargo build -p everfall-worldd)")
    cargo = shutil.which("cargo")
    rustc = shutil.which("rustc")
    if cargo and rustc:
        cargo_v = subprocess.run([cargo, "--version"], capture_output=True, text=True, check=False).stdout.strip()
        rustc_v = subprocess.run([rustc, "-vV"], capture_output=True, text=True, check=False).stdout
        host = next((line.split(":", 1)[1].strip() for line in rustc_v.splitlines() if line.startswith("host:")), "")
        ok(f"Rust toolchain: {cargo_v}; host {host}")
        if "msvc" in host and not shutil.which("link.exe"):
            warn("MSVC link.exe not on PATH; use the existing worldd binary or install VS Build Tools / switch to the GNU toolchain")
    else:
        warn("Rust toolchain not found; existing everfall-worldd binary can still run")
    openssl_dlls = []
    for directory in os.environ.get("PATH", "").split(os.pathsep):
        base = Path(directory) if directory else None
        if not base or not base.is_dir():
            continue
        for pattern in ("libssl-*.dll", "libcrypto-*.dll"):
            for found in base.glob(pattern):
                openssl_dlls.append(found)
    if openssl_dlls:
        names = sorted({p.name for p in openssl_dlls})
        ok(f"OpenSSL runtime DLLs on PATH: {', '.join(names)}")
    else:
        warn("OpenSSL runtime DLLs not found on PATH; everfall-worldd needs the OpenSSL package/runtime DLLs to start")

    failures = [message for passed, message in checks if not passed]
    print()
    print(f"private-install: {len(checks) - len(failures)} passed, {len(failures)} failed")
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
