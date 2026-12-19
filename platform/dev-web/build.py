#!/usr/bin/env python3
"""Generate the data the Everfall dev ledger renders.

Scans the repository (runs, atlas, decompilation landmarks, fixtures, status,
git history) and writes small JSON files under site/data/. Standard library
only. Large logs are summarised line by line and never copied.

    python platform/dev-web/build.py
"""

from __future__ import annotations

import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
from collections import Counter
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
OUT = HERE / "site" / "data"
CACHE_FILE = OUT / ".cache.json"

RUNS_DIR = ROOT / ".azoth" / "logs" / "runs"
LOGS_DIR = ROOT / ".azoth" / "logs"
ATLAS = ROOT / "research" / "atlas"
CONCEPTS = ATLAS / "ontology" / "concepts"
DECOMP_DIR = ROOT / "research" / "derived" / "decomp"
DERIVED = ROOT / "research" / "derived"
FIXTURES = ROOT / "research" / "fixtures" / "wire"

# Files whose text is searched for citations of a run directory name.
CITATION_SOURCES = [
    "STATUS.md",
    "research/atlas/meanings.md",
    "research/atlas/builds.json",
    "server/README.md",
    "odd/tasks/*.md",
    "research/docs/*.md",
    "docs/plans/*.md",
]

EVIDENCE_WORDS = ("measured", "partial", "candidate", "inferred", "unknown")
NOTE_LIMIT = 600


def rel(path: Path) -> str:
    return path.relative_to(ROOT).as_posix()


def read_text(path: Path) -> str:
    return path.read_text(encoding="utf-8", errors="replace")


def read_json(path: Path):
    try:
        return json.loads(read_text(path))
    except (OSError, ValueError):
        return None


def iso_mtime(path: Path) -> str:
    return datetime.fromtimestamp(path.stat().st_mtime, timezone.utc).isoformat(timespec="seconds")


def clip(text, limit: int = NOTE_LIMIT) -> str:
    if not text:
        return ""
    text = str(text)
    return text if len(text) <= limit else text[: limit - 1].rstrip() + "\u2026"


def git(*args: str) -> str:
    try:
        return subprocess.run(
            ["git", *args],
            cwd=ROOT,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            check=False,
            # git status must not refresh .git/index: serve.py watches that file.
            env={**os.environ, "GIT_OPTIONAL_LOCKS": "0"},
        ).stdout or ""
    except OSError:
        return ""


def first_heading(text: str, fallback: str) -> str:
    return next((l.lstrip("# ").strip() for l in text.splitlines() if l.startswith("# ")), fallback)


# --------------------------------------------------------------------------- cache


class FileCache:
    """Per-file summaries keyed by size and mtime, so a refresh only re-reads
    the logs that changed."""

    def __init__(self) -> None:
        self.entries = read_json(CACHE_FILE) or {}
        self.used: dict = {}

    def get(self, path: Path, kind: str, compute):
        stat = path.stat()
        key = f"{kind}:{rel(path)}"
        stamp = [stat.st_size, stat.st_mtime_ns]
        hit = self.entries.get(key)
        value = hit["value"] if hit and hit.get("stamp") == stamp else compute(path)
        self.used[key] = {"stamp": stamp, "value": value}
        return value

    def save(self) -> None:
        CACHE_FILE.write_text(json.dumps(self.used), encoding="utf-8")


# --------------------------------------------------------------------------- runs

NETD_TS = re.compile(r"^\[(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d)")
NETD_REASON = re.compile(r"-> (answered|ignored): ([^(\[]+)")
NETD_BYTES = re.compile(r"^\[[^\]]+\] (flight sent|ladder sent|rep reply sent): (\d+) bytes")
GAME_STATE = re.compile(r"Update state (\w+) to new state (\w+)")
GAME_TS = re.compile(r"^<(\d{4}-\d\d-\d\d \d\d:\d\d:\d\d)")


def summarize_netd(path: Path) -> dict:
    counts: Counter = Counter()
    reasons: Counter = Counter()
    bytes_out: Counter = Counter()
    first = last = banner = ladder = None
    lines = 0
    with path.open(encoding="utf-8", errors="replace") as handle:
        for line in handle:
            lines += 1
            stamp = NETD_TS.match(line)
            if stamp:
                first = first or stamp.group(1)
                last = stamp.group(1)
            if banner is None and "listening" in line:
                banner = line.split("] ", 1)[-1].strip()
            if ladder is None and "ladder armed" in line:
                ladder = line.split("] ", 1)[-1].strip()
            if "] Connected" in line:
                counts["connected"] += 1
            elif "inbound datagram:" in line:
                counts["inbound_datagrams"] += 1
            elif "datagram received:" in line:
                counts["datagrams_received"] += 1
            elif "no carrier reply" in line:
                counts["no_reply"] += 1
            sent = NETD_BYTES.match(line)
            if sent:
                kind = sent.group(1).replace(" ", "_")
                counts[kind] += 1
                bytes_out[kind] += int(sent.group(2))
            reason = NETD_REASON.search(line)
            if reason:
                reasons[f"{reason.group(1)}: {reason.group(2).strip()}"] += 1
    duration = None
    if first and last:
        duration = (datetime.fromisoformat(last) - datetime.fromisoformat(first)).total_seconds()
    return {
        "lines": lines,
        "first": first,
        "last": last,
        "duration_s": duration,
        "banner": clip(banner, 200),
        "ladder": clip(ladder, 300),
        "counts": dict(counts),
        "bytes_out": dict(bytes_out),
        "reasons": reasons.most_common(8),
    }


def summarize_game_log(path: Path) -> dict:
    states: list[str] = []
    slices = disconnects = errors = lines = 0
    first = last = None
    with path.open(encoding="utf-8", errors="replace") as handle:
        for line in handle:
            lines += 1
            stamp = GAME_TS.match(line)
            if stamp:
                first = first or stamp.group(1)
                last = stamp.group(1)
            change = GAME_STATE.search(line)
            if change and (not states or states[-1] != change.group(2)):
                states.append(change.group(2))
            if "[WARNING] Slice:" in line:
                slices += 1
            if "Disconnect" in line:
                disconnects += 1
            if "[Error]" in line:
                errors += 1
    ordered = list(dict.fromkeys(states))
    return {
        "lines": lines,
        "first": first,
        "last": last,
        "states": ordered,
        "final_state": states[-1] if states else None,
        "reached_ingame": "InGame" in ordered,
        "slice_warnings": slices,
        "disconnect_lines": disconnects,
        "error_lines": errors,
    }


def summarize_private_run(path: Path) -> dict:
    return summarize_run_text(read_text(path))


def summarize_run_text(text: str) -> dict:
    verdicts = re.findall(r"\[run\] verdict: (.+)", text)
    build = re.search(r"build sha256=([0-9a-f]{64})", text)
    window = re.search(r"client \((\d+), (\d+)\)", text)
    patches = list(dict.fromkeys(re.findall(r"\[run\] (patch-[\w-]+\.py)", text)))
    applied = len(re.findall(r"patched (?:OK|0x)", text))
    login = re.search(r"login started on attempt (\d+)", text)
    steps = [line.strip()[6:] for line in text.splitlines() if line.startswith("[run] ")]
    return {
        "verdict": verdicts[-1].strip() if verdicts else None,
        "build_sha256": build.group(1) if build else None,
        "window": f"{window.group(1)}x{window.group(2)}" if window else None,
        "patches": patches,
        "patched_sites": applied,
        "login_attempt": int(login.group(1)) if login else None,
        "steps": [clip(step, 160) for step in steps][:24],
    }


def classify_verdict(verdict, game) -> str:
    if verdict:
        if "world streaming" in verdict:
            return "streaming"
        if "NEVER STARTED STREAMING" in verdict:
            return "stalled"
        if "no InGame" in verdict:
            return "no-ingame"
    if game:
        if game["reached_ingame"] and game["slice_warnings"]:
            return "streaming"
        if game["reached_ingame"]:
            return "stalled"
    return "unjudged"


def summarize_preflight(run_dir: Path) -> dict:
    result: dict = {}
    pre = run_dir / "preflight.txt"
    if pre.exists():
        lines = [line.strip() for line in read_text(pre).splitlines() if line.strip()]
        result["headline"] = lines[0] if lines else ""
        result["question"] = next((l[len("Question:"):].strip() for l in lines if l.startswith("Question:")), None)
        result["notes"] = [clip(line, 240) for line in lines[1:] if not line.startswith("Question:")]
    tests = run_dir / "tests.txt"
    if tests.exists():
        passed = failed = 0
        for match in re.finditer(r"test result: \w+\. (\d+) passed; (\d+) failed", read_text(tests)):
            passed += int(match.group(1))
            failed += int(match.group(2))
        result["tests"] = {"passed": passed, "failed": failed}
    install = run_dir / "install.txt"
    if install.exists():
        result["install_checks"] = [
            line.strip() for line in read_text(install).splitlines() if re.match(r"\s*(OK|FAIL|WARN)", line)
        ]
    build = read_json(run_dir / "build.json")
    if isinstance(build, dict):
        result["netd_build"] = {
            "sha256": build.get("sha256"),
            "profile": build.get("profile"),
            "revision": (build.get("revision") or "")[:10],
            "local_state": build.get("local_state"),
            "local_changes": len(build.get("local_changes") or []),
        }
    return result


def load_citation_texts() -> list:
    texts = []
    for pattern in CITATION_SOURCES:
        for path in sorted(ROOT.glob(pattern)):
            if path.is_file():
                texts.append((rel(path), read_text(path).splitlines()))
    return texts


def find_citations(name: str, texts) -> list:
    found = []
    for source, lines in texts:
        for number, line in enumerate(lines, 1):
            if name in line:
                found.append({"file": source, "line": number, "text": clip(line.strip(), 220)})
    return found[:20]


def run_date(name: str, newest: float) -> str:
    match = re.search(r"(20\d{6})(?:-(\d{6}))?", name)
    if match:
        day = match.group(1)
        stamp = f"{day[:4]}-{day[4:6]}-{day[6:]}"
        if match.group(2):
            clock = match.group(2)
            stamp += f"T{clock[:2]}:{clock[2:4]}:{clock[4:]}"
        return stamp
    return datetime.fromtimestamp(newest).strftime("%Y-%m-%d")


def build_runs(cache: FileCache, thumbs_dir: Path) -> dict:
    runs = []
    texts = load_citation_texts()
    if RUNS_DIR.is_dir():
        for run_dir in sorted(p for p in RUNS_DIR.iterdir() if p.is_dir()):
            files = sorted(p for p in run_dir.rglob("*") if p.is_file())
            newest = max((p.stat().st_mtime for p in files), default=run_dir.stat().st_mtime)
            run = {
                "id": run_dir.name,
                "kind": "preflight" if run_dir.name.startswith("preflight") else "run",
                "date": run_date(run_dir.name, newest),
                "modified": datetime.fromtimestamp(newest, timezone.utc).isoformat(timespec="seconds"),
                "path": rel(run_dir),
                "files": [{"name": p.relative_to(run_dir).as_posix(), "size": p.stat().st_size} for p in files],
                "total_bytes": sum(p.stat().st_size for p in files),
            }
            private = run_dir / "private-run.log"
            phases = sorted(run_dir.glob("phase*.log"))
            if private.exists():
                run["client"] = cache.get(private, "private-run", summarize_private_run)
            elif phases:
                run["client"] = summarize_run_text("\n".join(read_text(p) for p in phases))
            netd = run_dir / "netd.log"
            if netd.exists() and netd.stat().st_size:
                run["netd"] = cache.get(netd, "netd", summarize_netd)
            game = next((run_dir / n for n in ("Game.log", "Game.log.snapshot") if (run_dir / n).exists()), None)
            if game:
                run["game"] = cache.get(game, "game", summarize_game_log)
            probe = run_dir / "probe.log"
            if probe.exists():
                probe_lines = read_text(probe).splitlines()
                counts = [l for l in probe_lines if "counts" in l]
                last = counts[-1] if counts else (probe_lines[-1] if probe_lines else "")
                run["probe"] = {"lines": len(probe_lines), "last": clip(last, 200)}
            for ocr in sorted(run_dir.glob("*.ocr.txt")):
                run.setdefault("ocr", []).append({"file": ocr.name, "text": clip(read_text(ocr), 500)})
            for thumb in sorted(run_dir.glob("*.small.jpg")):
                target = thumbs_dir / f"{run_dir.name}--{thumb.name}"
                if not target.exists() or target.stat().st_size != thumb.stat().st_size:
                    shutil.copyfile(thumb, target)
                run.setdefault("thumbs", []).append(f"data/thumbs/{target.name}")
            if run["kind"] == "preflight":
                run["preflight"] = summarize_preflight(run_dir)
            client = run.get("client") or {}
            run["outcome"] = (
                "preflight" if run["kind"] == "preflight" else classify_verdict(client.get("verdict"), run.get("game"))
            )
            run["cited_in"] = find_citations(run_dir.name, texts)
            runs.append(run)
    runs.sort(key=lambda r: (r["date"], r["modified"]), reverse=True)
    kept = {Path(src).name for run in runs for src in run.get("thumbs", [])}
    for stale in thumbs_dir.glob("*.jpg"):
        if stale.name not in kept:
            stale.unlink()

    loose = []
    if LOGS_DIR.is_dir():
        for path in sorted(LOGS_DIR.iterdir()):
            if path.is_file():
                stat = path.stat()
                group = re.split(r"[-_.0-9]", path.name, maxsplit=1)[0] or path.name
                loose.append({
                    "name": path.name,
                    "group": group,
                    "size": stat.st_size,
                    "modified": datetime.fromtimestamp(stat.st_mtime, timezone.utc).isoformat(timespec="seconds"),
                })

    experiments = []
    ab_file = LOGS_DIR / "ab-runs.jsonl"
    if ab_file.exists():
        for line in read_text(ab_file).splitlines():
            try:
                entry = json.loads(line)
            except ValueError:
                continue
            client = entry.get("client") or {}
            server = entry.get("server") or {}
            counts = server.get("counts") or {}
            experiments.append({
                "label": entry.get("label"),
                "warnings": client.get("warning_count"),
                "spawn_s": client.get("spawn_s"),
                "markers": client.get("markers"),
                "replay_chunks": server.get("replay_chunks"),
                "window": server.get("replay_window"),
                "heartbeat": counts.get("heartbeat"),
                "resend": counts.get("resend"),
                "reply": counts.get("reply"),
                "activity_stream": counts.get("activity-stream", 0),
            })

    return {"runs": runs, "loose_logs": loose, "experiments": experiments}


# --------------------------------------------------------------------------- atlas


def concept_added_dates() -> dict:
    output = git("log", "--diff-filter=A", "--format=@%cI", "--name-only", "--", "research/atlas/ontology/concepts")
    added: dict = {}
    stamp = None
    for line in output.splitlines():
        if line.startswith("@"):
            stamp = line[1:]
        elif line.strip() and stamp:
            added[Path(line.strip()).stem] = stamp  # log is newest first, so the oldest add wins
    return added


def build_atlas() -> dict:
    added = concept_added_dates()
    cards = []
    for path in sorted(CONCEPTS.glob("*.json")):
        card = read_json(path)
        if not isinstance(card, dict):
            continue
        fields = []
        for field in card.get("fields") or []:
            if isinstance(field, dict):
                fields.append({
                    "name": field.get("name"),
                    "type": field.get("type"),
                    "where": field.get("where"),
                    "meaning": field.get("meaning"),
                    "evidence": field.get("evidence"),
                    "note": clip(field.get("note"), 400),
                })
        wire = card.get("wire") or {}
        cards.append({
            "uid": card.get("uid", path.stem),
            "kind": card.get("kind"),
            "name": card.get("name"),
            "aliases": card.get("aliases") or [],
            "summary": clip(card.get("summary"), 900),
            "purpose": clip(card.get("purpose"), 700),
            "authority": card.get("authority"),
            "wire": {"id": wire.get("id"), "direction": wire.get("direction"), "transport": wire.get("transport")},
            "status": card.get("status"),
            "confidence": card.get("confidence"),
            "fields": fields,
            "relations": [r for r in card.get("relations") or [] if isinstance(r, dict)],
            "evidence": [
                {"type": e.get("type"), "ref": clip(e.get("ref"), 700)}
                for e in card.get("evidence") or [] if isinstance(e, dict)
            ],
            "build": (card.get("build") or "")[:16],
            "owners": card.get("owners"),
            "file": rel(path),
            "modified": iso_mtime(path),
            "added": added.get(path.stem),
        })
    return {
        "cards": cards,
        "stats": {
            "cards": len(cards),
            "fields": sum(len(c["fields"]) for c in cards),
            "relations": sum(len(c["relations"]) for c in cards),
            "by_kind": Counter(c["kind"] for c in cards),
            "by_status": Counter(c["status"] for c in cards),
            "by_confidence": Counter(c["confidence"] for c in cards),
            "field_evidence": Counter(f.get("evidence") or "none" for c in cards for f in c["fields"]),
        },
    }


def parse_markdown_table(lines: list) -> list:
    rows = []
    for line in lines:
        cells = [cell.strip() for cell in re.split(r"(?<!\\)\|", line.strip().strip("|"))]
        if all(re.fullmatch(r":?-{2,}:?", cell) for cell in cells if cell):
            continue
        rows.append(cells)
    return rows


def build_meanings() -> dict:
    path = ATLAS / "meanings.md"
    lines = read_text(path).splitlines()
    sections = []
    current = {"level": 1, "title": "Preamble", "line": 1, "body": []}
    in_code = False
    for number, line in enumerate(lines, 1):
        if line.startswith("```"):
            in_code = not in_code
        heading = None if in_code else re.match(r"^(#{1,4})\s+(.*)", line)
        if heading:
            sections.append(current)
            current = {"level": len(heading.group(1)), "title": heading.group(2).strip(), "line": number, "body": []}
        else:
            current["body"].append(line)
    sections.append(current)

    out_sections = []
    unnamed = []
    totals: Counter = Counter()
    for section in sections:
        body = "\n".join(section["body"]).strip()
        if section["title"] == "Preamble" and not body:
            continue
        lower = body.lower()
        words = {word: len(re.findall(rf"\b{word}\b", lower)) for word in EVIDENCE_WORDS}
        totals.update(words)
        out_sections.append({
            "title": section["title"],
            "level": section["level"],
            "line": section["line"],
            "lines": len(section["body"]),
            "words": words,
            "wires": sorted(set(re.findall(r"`(0x[0-9a-f]{1,5})`", body))),
            "body": body,
        })
        if section["title"].startswith("Unnamed, with ids"):
            table = [l for l in section["body"] if l.strip().startswith("|")]
            for cells in parse_markdown_table(table)[1:]:
                if len(cells) >= 3:
                    unnamed.append({"id": cells[0].strip("`"), "what": cells[1], "evidence": cells[2]})
    return {
        "file": rel(path),
        "lines": len(lines),
        "modified": iso_mtime(path),
        "sections": out_sections,
        "unnamed": unnamed,
        "evidence_totals": dict(totals),
    }


def build_wire(atlas: dict) -> dict:
    by_wire: dict = {}

    def entry(wire_id: int) -> dict:
        return by_wire.setdefault(wire_id, {"id": wire_id, "sources": []})

    registry = read_json(ATLAS / "az-type-registry.json") or {}
    for item in registry.get("types") or []:
        if isinstance(item.get("wire_type"), int):
            row = entry(item["wire_type"])
            row.setdefault("name", item.get("name"))
            row["in_type_table"] = bool(item.get("in_type_table")) or row.get("in_type_table", False)
            row["sources"].append("registry")
    javelin = read_json(ATLAS / "javelin-messages.json") or {}
    for item in javelin.get("messages") or []:
        if isinstance(item.get("wire_type"), int):
            row = entry(item["wire_type"])
            row["name"] = item.get("name") or row.get("name")
            row["family"] = item.get("family")
            row["sources"].append("javelin")
    for card in atlas["cards"]:
        raw = str(card["wire"].get("id") or "")
        if not raw:
            continue
        try:
            wire_id = int(raw, 16) if raw.lower().startswith("0x") else int(raw)
        except ValueError:
            continue
        row = entry(wire_id)
        row.setdefault("cards", []).append({"uid": card["uid"], "status": card["status"], "confidence": card["confidence"]})
        row["name"] = row.get("name") or card["name"]
        row["direction"] = card["wire"].get("direction") or row.get("direction")
        row["sources"].append("card")
    bodies = read_json(FIXTURES / "wire-bodies.json") or {}
    for record in bodies.get("records") or []:
        if isinstance(record.get("wire_id"), int):
            row = entry(record["wire_id"])
            row["fixtures"] = row.get("fixtures", 0) + 1
            row["name"] = row.get("name") or record.get("name")
            row["sources"].append("fixture")
    inbound = read_json(DERIVED / "inbound-requests.json") or {}
    for item in inbound.get("types") or []:
        if isinstance(item.get("wire_type"), int):
            row = entry(item["wire_type"])
            row["inbound_count"] = item.get("count")
            row["direction"] = row.get("direction") or "C2S"
            row["sources"].append("inbound")
    meanings_text = read_text(ATLAS / "meanings.md")
    for match in set(re.findall(r"`0x([0-9a-f]{1,5})`", meanings_text)):
        row = by_wire.get(int(match, 16))
        if row is not None:
            row["sources"].append("meanings")
    rows = []
    for wire_id in sorted(by_wire):
        row = by_wire[wire_id]
        row["sources"] = sorted(set(row["sources"]))
        rows.append(row)
    return {
        "rows": rows,
        "stats": {
            "registry_names": registry.get("names") or len(registry.get("types") or []),
            "wire_ids": len(rows),
            "in_type_table": sum(1 for r in rows if r.get("in_type_table")),
            "javelin_named": len(javelin.get("messages") or []),
            "with_cards": sum(1 for r in rows if r.get("cards")),
            "with_fixtures": sum(1 for r in rows if r.get("fixtures")),
            "in_meanings": sum(1 for r in rows if "meanings" in r["sources"]),
            "inbound_seen": sum(1 for r in rows if "inbound" in r["sources"]),
        },
    }


# --------------------------------------------------------------------------- decompilation


def build_decomp() -> dict:
    functions = read_json(ATLAS / "client-functions.json") or {}
    builds = read_json(ATLAS / "builds.json") or {}
    installed = (builds.get("installed") or {}).get("sha256") or ""
    landmarks = []
    for key, value in functions.items():
        if key.startswith("_") or not isinstance(value, dict):
            continue
        date = re.search(r"_(20\d{6})$", key)
        found_by = str(value.get("found_by") or "")
        head = found_by.split(":", 1)[0].strip().lower()
        method = head if ":" in found_by and len(head) <= 24 else "unstated"
        landmarks.append({
            "symbol": key,
            "va": value.get("va"),
            "build": (value.get("build_sha256") or "")[:8],
            "current": bool(installed) and value.get("build_sha256") == installed,
            "what": clip(value.get("what"), 1200),
            "found_by": clip(found_by, 300),
            "method": method,
            "date": f"{date.group(1)[:4]}-{date.group(1)[4:6]}-{date.group(1)[6:]}" if date else None,
        })
    symbols = {l["symbol"] for l in landmarks}

    campaign = read_json(ATLAS / "decomp-campaign.json") or {}
    phases = []
    for phase in campaign.get("phases") or []:
        targets = []
        for target in phase.get("targets") or []:
            symbol = target.get("symbol")
            targets.append({
                "symbol": symbol,
                "va": target.get("va"),
                "note": target.get("note"),
                "resolved": bool(target.get("va")) or bool(symbol and symbol in symbols),
            })
        phases.append({"name": phase.get("name"), "title": phase.get("title"), "targets": targets})

    listings = []
    if DECOMP_DIR.is_dir():
        for path in sorted(DECOMP_DIR.rglob("*")):
            if path.is_file():
                span = re.search(r"([0-9a-f]{9})-([0-9a-f]{9})", path.name)
                listings.append({
                    "name": path.relative_to(DECOMP_DIR).as_posix(),
                    "ext": path.suffix.lstrip("."),
                    "size": path.stat().st_size,
                    "span": int(span.group(2), 16) - int(span.group(1), 16) if span else None,
                    "modified": iso_mtime(path),
                })

    corpora = []
    for path in sorted(DERIVED.glob("*.json")):
        payload = read_json(path)
        biggest, label = 0, ""
        if isinstance(payload, dict):
            for key, value in payload.items():
                if isinstance(value, (list, dict)) and len(value) > biggest:
                    biggest, label = len(value), key
        elif isinstance(payload, list):
            biggest, label = len(payload), "(root)"
        corpora.append({"file": rel(path), "size": path.stat().st_size, "entries": biggest, "key": label})

    docs = []
    for name in ("DECOMPILATION.md", "DECOMP-PLAN.md", "INTERACTION-DECOMP-PLAN.md"):
        path = ROOT / "research" / "docs" / name
        if path.exists():
            text = read_text(path)
            docs.append({
                "file": rel(path),
                "title": first_heading(text, name),
                "headings": [l.lstrip("# ").strip() for l in text.splitlines() if re.match(r"^#{2,3} ", l)][:30],
            })

    return {
        "landmarks": landmarks,
        "phases": phases,
        "listings": listings,
        "corpora": corpora,
        "docs": docs,
        "installed_build": installed[:16],
        "installed_version": (builds.get("installed") or {}).get("file_version"),
        "previous_version": (builds.get("previous") or {}).get("file_version"),
        "stats": {
            "landmarks": len(landmarks),
            "current_build": sum(1 for l in landmarks if l["current"]),
            "historical": sum(1 for l in landmarks if not l["current"]),
            "listings": len(listings),
            "listing_bytes": sum(l["size"] for l in listings),
            "phases": len(phases),
            "targets": sum(len(p["targets"]) for p in phases),
        },
    }


# --------------------------------------------------------------------------- fixtures & builds


def build_fixtures() -> dict:
    fixtures = read_json(FIXTURES / "wire-fixtures.json") or {}
    bodies = read_json(FIXTURES / "wire-bodies.json") or {}
    datagrams = fixtures.get("datagrams") or []
    bundles = fixtures.get("state_bundles") or []
    channel1 = fixtures.get("channel1") or []
    # A datagram shape reads "channel:length|channel:length".
    channel_records: Counter = Counter()
    record_lengths = []
    for datagram in datagrams:
        for token in str(datagram.get("shape") or "").split("|"):
            channel, _, length = token.partition(":")
            if channel.isdigit() and length.isdigit():
                channel_records[int(channel)] += 1
                record_lengths.append(int(length))
    hex_files = [
        {"name": p.name, "size": p.stat().st_size, "bytes": len(re.sub(r"[^0-9a-fA-F]", "", read_text(p))) // 2}
        for p in sorted(FIXTURES.glob("*.hex"))
    ]
    return {
        "build": (fixtures.get("build_sha256") or "")[:16],
        "source": clip(fixtures.get("source"), 300),
        "comment": clip(fixtures.get("$comment"), 600),
        "datagrams": len(datagrams),
        "records_by_channel": sorted(channel_records.items()),
        "record_lengths": record_lengths,
        "records_per_datagram": sorted(Counter(len(d.get("records") or []) for d in datagrams).items()),
        "channel1": {
            "count": len(channel1),
            "body_lengths": Counter(c.get("body_length") for c in channel1).most_common(),
            "track": [
                [c.get("x"), c.get("y"), c.get("yaw")]
                for c in channel1 if isinstance(c.get("x"), (int, float)) and isinstance(c.get("y"), (int, float))
            ],
        },
        "state_bundles": {
            "count": len(bundles),
            "lengths": [b.get("length") for b in bundles],
            "distinct_sources": len({str(b.get("source")) for b in bundles}),
        },
        "bodies": [
            {
                "wire_id": r.get("wire_id"),
                "name": r.get("name"),
                "channel": r.get("channel"),
                "payload_len": r.get("payload_len"),
                "header_len": r.get("header_len"),
                "source": clip(r.get("source"), 160),
                "head": (r.get("body") or "")[:48],
            }
            for r in bodies.get("records") or []
        ],
        "hex_files": hex_files,
    }


def build_builds() -> dict:
    builds = read_json(ATLAS / "builds.json") or {}

    def flatten(value, depth=0):
        if isinstance(value, dict) and depth < 2:
            return {k: flatten(v, depth + 1) for k, v in value.items()}
        if isinstance(value, (dict, list)):
            return clip(json.dumps(value), 400)
        return clip(value, 500) if isinstance(value, str) else value

    roles = {key: flatten(builds.get(key)) for key in ("installed", "runtime_copy", "previous") if key in builds}
    notes = {
        key: flatten(value)
        for key, value in builds.items()
        if key not in roles and not key.startswith("$") and key != "sessions"
    }
    return {
        "comment": clip(builds.get("$comment"), 500),
        "roles": roles,
        "sessions": [flatten(s) for s in builds.get("sessions") or []],
        "notes": notes,
    }


# --------------------------------------------------------------------------- roadmap & activity


def parse_task_file(path: Path) -> dict:
    text = read_text(path)
    lines = text.splitlines()
    table: list = []
    in_tasks = False
    for line in lines:
        if line.startswith("## "):
            in_tasks = line.strip() == "## Tasks"
            continue
        if in_tasks and line.strip().startswith("|"):
            table.append(line)
    tasks = []
    parsed = parse_markdown_table(table)
    if parsed:
        header = [h.lower() for h in parsed[0]]
        for cells in parsed[1:]:
            row = dict(zip(header, cells))
            tasks.append({"id": row.get("id"), "what": clip(row.get("what"), 240), "evidence": row.get("evidence", "")})
    logs = re.findall(r"^- \*\*(L\d+)\*\*\s*[-\u2013\u2014:]\s*(.+)$", text, flags=re.M)
    return {
        "file": rel(path),
        "title": first_heading(text, path.stem),
        "modified": iso_mtime(path),
        "specs": len(re.findall(r"^- \*\*(S\d+)\*\*", text, flags=re.M)),
        "tasks": tasks,
        "log_entries": len(logs),
        "recent_log": [{"id": lid, "text": clip(body, 360)} for lid, body in logs[-4:]][::-1],
    }


def build_roadmap() -> dict:
    status = ROOT / "STATUS.md"
    adrs = []
    for path in sorted((ROOT / "docs" / "adr").glob("[0-9]*.md")):
        text = read_text(path)
        status_line = re.search(r"^Status:\s*(.+)$", text, flags=re.M)
        date_line = re.search(r"^Date:\s*(.+)$", text, flags=re.M)
        adrs.append({
            "file": rel(path),
            "title": first_heading(text, path.stem),
            "status": status_line.group(1).strip() if status_line else None,
            "date": date_line.group(1).strip() if date_line else None,
        })
    plans = []
    for path in sorted((ROOT / "docs" / "plans").glob("*.md")):
        text = read_text(path)
        plans.append({
            "file": rel(path),
            "title": first_heading(text, path.stem),
            "headings": [l.lstrip("# ").strip() for l in text.splitlines() if l.startswith("## ")][:12],
            "modified": iso_mtime(path),
        })
    research_docs = []
    for path in sorted((ROOT / "research" / "docs").glob("*.md")):
        research_docs.append({
            "file": rel(path),
            "title": first_heading(read_text(path), path.stem),
            "size": path.stat().st_size,
            "modified": iso_mtime(path),
        })
    return {
        "status": {
            "file": "STATUS.md",
            "markdown": read_text(status) if status.exists() else "",
            "modified": iso_mtime(status) if status.exists() else None,
        },
        "tasks": [parse_task_file(p) for p in sorted((ROOT / "odd" / "tasks").glob("*.md"))],
        "adrs": adrs,
        "plans": plans,
        "research_docs": research_docs,
    }


CONVENTIONAL = re.compile(r"^(\w+)(?:\(([^)]*)\))?!?:\s*(.*)$")


def build_activity() -> dict:
    commits = []
    for line in git("log", "--format=%h\x1f%cI\x1f%s").splitlines():
        parts = line.split("\x1f")
        if len(parts) != 3:
            continue
        short, date, subject = parts
        match = CONVENTIONAL.match(subject)
        commits.append({
            "hash": short,
            "date": date,
            "type": match.group(1) if match else "other",
            "scopes": [s.strip() for s in (match.group(2) or "").split(",") if s.strip()] if match else [],
            "subject": match.group(3) if match else subject,
        })

    growth = []
    total = 0
    log = git("log", "--format=@%cI", "--numstat", "--", "research/atlas/meanings.md")
    for block in reversed(log.split("@")):
        lines = [l for l in block.strip().splitlines() if l.strip()]
        if not lines:
            continue
        added = removed = 0
        for stat in lines[1:]:
            cols = stat.split("\t")
            if len(cols) == 3 and cols[0].isdigit():
                added, removed = int(cols[0]), int(cols[1])
        total += added - removed
        growth.append([lines[0][:10], total])

    status_lines = [l for l in git("status", "--porcelain").splitlines() if l.strip()]
    return {
        "head": git("rev-parse", "--short", "HEAD").strip(),
        "branch": git("rev-parse", "--abbrev-ref", "HEAD").strip(),
        "dirty": {
            "modified": sum(1 for l in status_lines if not l.startswith("??")),
            "untracked": sum(1 for l in status_lines if l.startswith("??")),
        },
        "commits": commits,
        "meanings_growth": growth,
    }


def rust_sources() -> list:
    """Every .rs file under server/, without walking the cargo target dir."""
    found = []
    for folder, subfolders, names in os.walk(ROOT / "server"):
        subfolders[:] = [name for name in subfolders if name != "target"]
        found.extend(Path(folder) / name for name in names if name.endswith(".rs"))
    return found


def count_rust_tests() -> dict:
    total = files = 0
    for path in rust_sources():
        hits = len(re.findall(r"#\[(?:tokio::)?test\]", read_text(path)))
        if hits:
            files += 1
            total += hits
    return {"declared": total, "files": files}


# --------------------------------------------------------------------------- overview


def cumulative(dates: list) -> list:
    series = []
    total = 0
    for day, count in sorted(Counter(dates).items()):
        total += count
        series.append([day, total])
    return series


def build_overview(runs, atlas, meanings, wire, decomp, fixtures, roadmap, activity) -> dict:
    status_text = roadmap["status"]["markdown"]
    cargo = re.search(r"`cargo test`:\s*(\d+) passed \(([^)]+)\),\s*(\d+) failed", status_text)
    next_block = re.search(r"^## (Next[^\n]*)\n(.*?)(?=^## |\Z)", status_text, flags=re.S | re.M)
    milestone = re.search(r"^## (Milestone[^\n]*)", status_text, flags=re.M)
    card_dates = [c["added"][:10] for c in atlas["cards"] if c.get("added")]
    landmark_dates = [l["date"] for l in decomp["landmarks"] if l.get("date")]
    task_rows = [row for t in roadmap["tasks"] for row in t["tasks"]]
    return {
        "client_version": decomp["installed_version"],
        "headline": {
            "milestone": milestone.group(1) if milestone else None,
            "next_title": next_block.group(1) if next_block else None,
            "next": next_block.group(2).strip() if next_block else "",
        },
        "tests": {
            "cargo_passed": int(cargo.group(1)) if cargo else None,
            "cargo_date": cargo.group(2) if cargo else None,
            "cargo_failed": int(cargo.group(3)) if cargo else None,
            "rust_declared": count_rust_tests(),
        },
        "runs": {
            "total": len(runs["runs"]),
            "outcomes": dict(Counter(r["outcome"] for r in runs["runs"])),
            "latest": [
                {
                    "id": r["id"],
                    "date": r["date"],
                    "outcome": r["outcome"],
                    "verdict": (r.get("client") or {}).get("verdict") or (r.get("preflight") or {}).get("headline"),
                }
                for r in runs["runs"][:6]
            ],
        },
        "atlas": atlas["stats"],
        "meanings": {
            "lines": meanings["lines"],
            "sections": len(meanings["sections"]),
            "unnamed": len(meanings["unnamed"]),
            "evidence": meanings["evidence_totals"],
        },
        "wire": wire["stats"],
        "decomp": decomp["stats"],
        "fixtures": {
            "datagrams": fixtures["datagrams"],
            "bodies": len(fixtures["bodies"]),
            "state_bundles": fixtures["state_bundles"]["count"],
            "channel1": fixtures["channel1"]["count"],
        },
        "tasks": {
            "files": len(roadmap["tasks"]),
            "rows": len(task_rows),
            "pending": sum(1 for row in task_rows if "pending" in (row["evidence"] or "").lower()),
        },
        "curves": {
            "cards": cumulative(card_dates),
            "landmarks": cumulative(landmark_dates),
            "meanings": activity["meanings_growth"],
        },
        "commits_by_day": sorted(Counter(c["date"][:10] for c in activity["commits"]).items()),
    }


# --------------------------------------------------------------------------- main


def write_json(name: str, payload) -> dict:
    text = json.dumps(payload, ensure_ascii=False, separators=(",", ":"), default=list)
    encoded = text.encode("utf-8")
    (OUT / name).write_bytes(encoded)
    return {"bytes": len(encoded), "hash": hashlib.sha1(encoded).hexdigest()[:12]}


def main() -> int:
    started = time.perf_counter()
    OUT.mkdir(parents=True, exist_ok=True)
    thumbs = OUT / "thumbs"
    thumbs.mkdir(exist_ok=True)
    cache = FileCache()

    runs = build_runs(cache, thumbs)
    atlas = build_atlas()
    meanings = build_meanings()
    wire = build_wire(atlas)
    decomp = build_decomp()
    fixtures = build_fixtures()
    builds = build_builds()
    roadmap = build_roadmap()
    activity = build_activity()
    overview = build_overview(runs, atlas, meanings, wire, decomp, fixtures, roadmap, activity)
    cache.save()

    payloads = {
        "overview.json": overview,
        "runs.json": runs,
        "atlas.json": atlas,
        "meanings.json": meanings,
        "wire.json": wire,
        "decomp.json": decomp,
        "fixtures.json": fixtures,
        "builds.json": builds,
        "roadmap.json": roadmap,
        "activity.json": activity,
    }
    written = {name: write_json(name, payload) for name, payload in payloads.items()}
    manifest = {
        "generatedAt": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "durationMs": round((time.perf_counter() - started) * 1000),
        "head": activity["head"],
        "branch": activity["branch"],
        "dirty": activity["dirty"],
        "files": written,
    }
    write_json("manifest.json", manifest)
    total = sum(f["bytes"] for f in written.values())
    print(f"dev-web: {len(written)} data files, {total / 1024:.0f} KiB in {manifest['durationMs']} ms -> {rel(OUT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())