#!/usr/bin/env python3
"""Serve the Everfall dev ledger on localhost and keep its data fresh.

    python platform/dev-web/serve.py [--port 8091] [--interval 15]

Rebuilds site/data/ when a watched source changes (runs, atlas, status, tasks,
fixtures, git HEAD). The page polls data/manifest.json and redraws itself.
Binds to 127.0.0.1 only: the data comes from ignored local logs.
"""

from __future__ import annotations

import argparse
import mimetypes
import sys
import threading
import time
from http import HTTPStatus
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import unquote, urlparse

sys.path.insert(0, str(Path(__file__).resolve().parent))
import build  # noqa: E402

SITE = build.HERE / "site"
RAW_LIMIT = 2 * 1024 * 1024

# Repository paths the page may open as raw text. Nothing else is served.
RAW_ALLOWED = (
    ".azoth/logs/runs/",
    "research/atlas/",
    "research/docs/",
    "research/derived/",
    "research/fixtures/",
    "research/generated/",
    "odd/tasks/",
    "docs/plans/",
    "docs/adr/",
    "STATUS.md",
    "server/README.md",
    "services/launcher/README.md",
)
RAW_REFUSED_SUFFIXES = (".env", ".pem", ".key", ".pfx", ".p12", ".crt")

# Every input build.py reads. Rust sources are added by build.rust_sources().
WATCHED_GLOBS = (
    ".azoth/logs/runs/**/*",
    ".azoth/logs/ab-runs.jsonl",
    "research/atlas/*.json",
    "research/atlas/*.md",
    "research/atlas/ontology/concepts/*.json",
    "research/derived/*.json",
    "research/derived/decomp/**/*",
    "research/fixtures/wire/*",
    "research/docs/*.md",
    "odd/tasks/*.md",
    "docs/plans/*.md",
    "docs/adr/*.md",
    "STATUS.md",
    "server/README.md",
    ".git/HEAD",
    ".git/index",
    ".git/packed-refs",
    ".git/refs/heads/**/*",
)

build_lock = threading.Lock()


def fingerprint() -> tuple:
    stamps = []
    paths = [path for pattern in WATCHED_GLOBS for path in build.ROOT.glob(pattern)]
    for path in [*paths, *build.rust_sources()]:
        try:
            stat = path.stat()
        except OSError:
            continue
        if path.is_file():
            stamps.append((str(path), stat.st_size, stat.st_mtime_ns))
    # Loose logs change constantly while a stack runs; the page lists them by
    # name, so they count only when a file appears or goes.
    if build.LOGS_DIR.is_dir():
        stamps.append(tuple(sorted(p.name for p in build.LOGS_DIR.iterdir())))
    return tuple(sorted(stamps, key=str))


def rebuild(reason: str) -> None:
    with build_lock:
        started = time.strftime("%H:%M:%S")
        try:
            build.main()
            print(f"[{started}] rebuilt ({reason})", flush=True)
        except Exception as error:  # a broken source file must not stop the server
            print(f"[{started}] rebuild failed ({reason}): {error!r}", flush=True)


def watch(interval: float) -> None:
    last = fingerprint()
    while True:
        time.sleep(interval)
        current = fingerprint()
        if current != last:
            last = current
            rebuild("sources changed")


class LedgerHandler(SimpleHTTPRequestHandler):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=str(SITE), **kwargs)

    def log_message(self, format, *args):  # quiet: the watcher prints what matters
        pass

    def end_headers(self):
        if self.path.startswith("/data/"):
            self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def list_directory(self, path):  # no directory listings: only known files are served
        self.send_error(HTTPStatus.NOT_FOUND)
        return None

    def do_POST(self):
        if urlparse(self.path).path != "/__regenerate":
            self.send_error(HTTPStatus.NOT_FOUND)
            return
        rebuild("requested from the page")
        self.send_response(HTTPStatus.NO_CONTENT)
        self.end_headers()

    def do_GET(self):
        path = urlparse(self.path).path
        if path == "/__ping":
            self.send_response(HTTPStatus.NO_CONTENT)
            self.end_headers()
            return
        if path.startswith("/data/") and path.rsplit("/", 1)[-1].startswith("."):
            self.send_error(HTTPStatus.NOT_FOUND)  # the build cache is not page data
            return
        if path.startswith("/raw/"):
            self.send_raw(unquote(path[len("/raw/"):]))
            return
        super().do_GET()

    def send_raw(self, relative: str) -> None:
        # The page resolves links before asking, so a raw path is plain segments.
        # Refuse anything Windows could reinterpret: "..", drive or stream
        # colons (STATUS.md::$DATA), backslashes, trailing dots or spaces.
        segments = relative.split("/")
        if "\\" in relative or ":" in relative or any(
            s in ("", ".", "..") or s.endswith((".", " ")) for s in segments
        ):
            self.send_error(HTTPStatus.FORBIDDEN)
            return
        target = (build.ROOT / relative).resolve()
        try:
            inside = target.relative_to(build.ROOT).as_posix()
        except ValueError:
            self.send_error(HTTPStatus.FORBIDDEN)
            return
        allowed = any(inside == p or inside.startswith(p) for p in RAW_ALLOWED)
        if not allowed or inside != relative or inside.lower().endswith(RAW_REFUSED_SUFFIXES) or not target.is_file():
            self.send_error(HTTPStatus.NOT_FOUND)
            return
        size = target.stat().st_size
        kind, _ = mimetypes.guess_type(target.name)
        is_image = bool(kind and kind.startswith("image/"))
        with target.open("rb") as handle:
            if size > RAW_LIMIT and not is_image:
                handle.seek(size - RAW_LIMIT)
                body = f"[dev-web: {size:,} bytes, showing the last {RAW_LIMIT:,}]\n".encode() + handle.read()
            else:
                body = handle.read()
        self.send_response(HTTPStatus.OK)
        self.send_header("Content-Type", kind if is_image else "text/plain; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--port", type=int, default=8091)
    parser.add_argument("--interval", type=float, default=15.0, help="seconds between source checks")
    args = parser.parse_args()

    rebuild("startup")
    threading.Thread(target=watch, args=(args.interval,), daemon=True).start()
    server = ThreadingHTTPServer(("127.0.0.1", args.port), LedgerHandler)
    print(f"Everfall dev ledger on http://127.0.0.1:{args.port}/  (Ctrl+C to stop)", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()
    return 0


if __name__ == "__main__":
    sys.exit(main())