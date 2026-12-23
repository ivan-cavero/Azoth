// Everfall dev ledger: the data generator.
//
// Scans the repository (runs, atlas, decompilation landmarks, fixtures,
// status, git) and produces the JSON the page renders. Bun only, no packages.
// Large logs are summarised line by line and cached by size and mtime.
//
//   bun platform/dev-web/build.ts        writes site/data/ for a static server
//
// serve.ts imports Ledger and rebuilds single sections in memory instead.

import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, statSync, unlinkSync, writeFileSync } from "node:fs";
import { join, relative, resolve, sep } from "node:path";

export const HERE = import.meta.dir;
export const ROOT = resolve(HERE, "..", "..");
export const OUT = join(HERE, "site", "data");
const CACHE_FILE = join(OUT, ".cache.json");

export const RUNS_DIR = join(ROOT, ".azoth", "logs", "runs");
export const LOGS_DIR = join(ROOT, ".azoth", "logs");
const ATLAS = join(ROOT, "research", "atlas");
const CONCEPTS = join(ATLAS, "ontology", "concepts");
const DERIVED = join(ROOT, "research", "derived");
const DECOMP_DIR = join(DERIVED, "decomp");
const FIXTURES = join(ROOT, "research", "fixtures", "wire");
const FINDINGS = join(ROOT, "research", "findings");
const UNNAMED = join(ROOT, "research", "UNNAMED.md");
const PROGRESS = join(ROOT, "research", "progress");
const SYSTEMS_DIR = join(PROGRESS, "systems");
const PENDING_DIR = join(ROOT, "research", "pending");
const RUN_DOCS = join(ROOT, "research", "runs");

// Files whose text is searched for citations of a run directory name.
const CITATION_SOURCES = [
  "STATUS.md",
  "research/findings/*.md",
  "research/runs/*.md",
  "research/atlas/builds.json",
  "server/README.md",
  "odd/tasks/*.md",
  "research/docs/*.md",
  "docs/plans/*.md",
];
const DECOMP_DOCS = ["DECOMPILATION.md", "DECOMP-PLAN.md", "INTERACTION-DECOMP-PLAN.md"];
const EVIDENCE_WORDS = ["measured", "partial", "candidate", "inferred", "unknown"];
const NOTE_LIMIT = 600;

export const SECTIONS = ["runs", "atlas", "meanings", "wire", "decomp", "fixtures", "builds", "roadmap", "activity", "progress"] as const;
export type Section = (typeof SECTIONS)[number];

type Json = any; // the inputs are free-form JSON documents written by other tools

// ------------------------------------------------------------------ small helpers

export const rel = (path: string) => relative(ROOT, path).split(sep).join("/");
const isFile = (path: string) => existsSync(path) && statSync(path).isFile();
const isDir = (path: string) => existsSync(path) && statSync(path).isDirectory();

function readText(path: string): string {
  return readFileSync(path, "utf8").replace(/\r\n?/g, "\n");
}

function readJson(path: string): Json {
  try {
    return JSON.parse(readText(path));
  } catch {
    return null;
  }
}

function splitLines(text: string): string[] {
  if (!text) return [];
  return (text.endsWith("\n") ? text.slice(0, -1) : text).split("\n");
}

const isoUtc = (ms: number) => new Date(ms).toISOString().slice(0, 19) + "+00:00";
const isoMtime = (path: string) => isoUtc(statSync(path).mtimeMs);
const get = (object: Json, key: string) => (object && typeof object === "object" ? object[key] ?? null : null);

function clip(text: unknown, limit = NOTE_LIMIT): string {
  if (!text) return "";
  const value = String(text);
  const chars = Array.from(value);
  return chars.length <= limit ? value : chars.slice(0, limit - 1).join("").trimEnd() + "\u2026";
}

function firstHeading(text: string, fallback: string): string {
  const line = splitLines(text).find((l) => l.startsWith("# "));
  return line ? line.replace(/^[# ]+/, "").trim() : fallback;
}

// Path order the way the previous generator sorted: by segments, case-insensitive.
function comparePaths(a: string, b: string): number {
  const left = a.toLowerCase().split(/[\\/]/);
  const right = b.toLowerCase().split(/[\\/]/);
  for (let i = 0; i < Math.min(left.length, right.length); i += 1) {
    if (left[i] !== right[i]) return left[i] < right[i] ? -1 : 1;
  }
  return left.length - right.length;
}

function list(dir: string, match: (name: string) => boolean = () => true): string[] {
  if (!isDir(dir)) return [];
  return readdirSync(dir)
    .filter(match)
    .map((name) => join(dir, name))
    .sort(comparePaths);
}

function walkFiles(dir: string, skip: (name: string) => boolean = () => false): string[] {
  const found: string[] = [];
  if (!isDir(dir)) return found;
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (skip(entry.name)) continue;
    const path = join(dir, entry.name);
    if (entry.isDirectory()) found.push(...walkFiles(path, skip));
    else if (entry.isFile()) found.push(path);
  }
  return found.sort(comparePaths);
}

// "dir/*.md" style patterns relative to the repository root.
function glob(pattern: string): string[] {
  const parts = pattern.split("/");
  const last = parts.pop()!;
  const dir = join(ROOT, ...parts);
  if (!last.includes("*")) return isFile(join(dir, last)) ? [join(dir, last)] : [];
  const regex = new RegExp("^" + last.replace(/[.+^${}()|[\]\\]/g, "\\$&").replace(/\*/g, ".*") + "$");
  return list(dir, (name) => regex.test(name)).filter(isFile);
}

export function git(...args: string[]): string {
  const result = Bun.spawnSync({
    cmd: ["git", ...args],
    cwd: ROOT,
    // git status must not refresh .git/index: the server watches that file.
    env: { ...process.env, GIT_OPTIONAL_LOCKS: "0" },
    stdout: "pipe",
    stderr: "ignore",
  });
  return result.stdout ? result.stdout.toString() : "";
}

class Counter<K> extends Map<K, number> {
  add(key: K, amount = 1) {
    this.set(key, (this.get(key) ?? 0) + amount);
  }
  mostCommon(limit?: number): [K, number][] {
    const sorted = [...this.entries()].sort((a, b) => b[1] - a[1]);
    return limit == null ? sorted : sorted.slice(0, limit);
  }
  toObject(): Record<string, number> {
    return Object.fromEntries([...this.entries()].map(([k, v]) => [String(k), v]));
  }
}

const countBy = <T, K>(items: T[], key: (item: T) => K) => {
  const counter = new Counter<K>();
  for (const item of items) counter.add(key(item));
  return counter;
};

// ------------------------------------------------------------------ per-file cache

type CacheEntry = { stamp: string; value: Json };

class FileCache {
  private entries: Record<string, CacheEntry>;
  private used: Record<string, CacheEntry> = {};

  constructor(private file: string | null) {
    this.entries = (file && readJson(file)) || {};
  }

  get(path: string, kind: string, compute: (path: string) => Json): Json {
    const stat = statSync(path, { bigint: true });
    const key = `${kind}:${rel(path)}`;
    const stamp = `${stat.size}:${stat.mtimeNs}`;
    const hit = this.used[key] ?? this.entries[key];
    const value = hit && hit.stamp === stamp ? hit.value : compute(path);
    this.used[key] = { stamp, value };
    return value;
  }

  save() {
    if (this.file) writeFileSync(this.file, JSON.stringify(this.used));
  }
}

// ------------------------------------------------------------------ runs

const NETD_TS = /^\[(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d)/;
const NETD_REASON = /-> (answered|ignored): ([^(\[]+)/;
const NETD_BYTES = /^\[[^\]]+\] (flight sent|ladder sent|rep reply sent): (\d+) bytes/;
const GAME_STATE = /Update state (\w+) to new state (\w+)/;
const GAME_TS = /^<(\d{4}-\d\d-\d\d \d\d:\d\d:\d\d)/;

function summarizeNetd(path: string) {
  const counts = new Counter<string>();
  const reasons = new Counter<string>();
  const bytesOut = new Counter<string>();
  let first: string | null = null;
  let last: string | null = null;
  let banner: string | null = null;
  let ladder: string | null = null;
  const lines = splitLines(readText(path));
  for (const line of lines) {
    const stamp = NETD_TS.exec(line);
    if (stamp) {
      first ??= stamp[1];
      last = stamp[1];
    }
    if (banner === null && line.includes("listening")) banner = line.split("] ").slice(1).join("] ").trim() || line.trim();
    if (ladder === null && line.includes("ladder armed")) ladder = line.split("] ").slice(1).join("] ").trim() || line.trim();
    if (line.includes("] Connected")) counts.add("connected");
    else if (line.includes("inbound datagram:")) counts.add("inbound_datagrams");
    else if (line.includes("datagram received:")) counts.add("datagrams_received");
    else if (line.includes("no carrier reply")) counts.add("no_reply");
    const sent = NETD_BYTES.exec(line);
    if (sent) {
      const kind = sent[1].replace(/ /g, "_");
      counts.add(kind);
      bytesOut.add(kind, Number(sent[2]));
    }
    const reason = NETD_REASON.exec(line);
    if (reason) reasons.add(`${reason[1]}: ${reason[2].trim()}`);
  }
  const duration = first && last ? (Date.parse(last + "Z") - Date.parse(first + "Z")) / 1000 : null;
  return {
    lines: lines.length,
    first,
    last,
    duration_s: duration,
    banner: clip(banner, 200),
    ladder: clip(ladder, 300),
    counts: counts.toObject(),
    bytes_out: bytesOut.toObject(),
    reasons: reasons.mostCommon(8),
  };
}

function summarizeGameLog(path: string) {
  const states: string[] = [];
  let slices = 0;
  let disconnects = 0;
  let errors = 0;
  let first: string | null = null;
  let last: string | null = null;
  const lines = splitLines(readText(path));
  for (const line of lines) {
    const stamp = GAME_TS.exec(line);
    if (stamp) {
      first ??= stamp[1];
      last = stamp[1];
    }
    const change = GAME_STATE.exec(line);
    if (change && states[states.length - 1] !== change[2]) states.push(change[2]);
    if (line.includes("[WARNING] Slice:")) slices += 1;
    if (line.includes("Disconnect")) disconnects += 1;
    if (line.includes("[Error]")) errors += 1;
  }
  const ordered = [...new Set(states)];
  return {
    lines: lines.length,
    first,
    last,
    states: ordered,
    final_state: states.length ? states[states.length - 1] : null,
    reached_ingame: ordered.includes("InGame"),
    slice_warnings: slices,
    disconnect_lines: disconnects,
    error_lines: errors,
  };
}

function summarizeRunText(text: string) {
  const verdicts = [...text.matchAll(/\[run\] verdict: (.+)/g)].map((m) => m[1]);
  const build = /build sha256=([0-9a-f]{64})/.exec(text);
  const window = /client \((\d+), (\d+)\)/.exec(text);
  const patches = [...new Set([...text.matchAll(/\[run\] (patch-[\w-]+\.py)/g)].map((m) => m[1]))];
  const login = /login started on attempt (\d+)/.exec(text);
  const steps = splitLines(text)
    .filter((line) => line.startsWith("[run] "))
    .map((line) => line.trim().slice(6));
  return {
    verdict: verdicts.length ? verdicts[verdicts.length - 1].trim() : null,
    build_sha256: build ? build[1] : null,
    window: window ? `${window[1]}x${window[2]}` : null,
    patches,
    patched_sites: [...text.matchAll(/patched (?:OK|0x)/g)].length,
    login_attempt: login ? Number(login[1]) : null,
    steps: steps.map((step) => clip(step, 160)).slice(0, 24),
  };
}

function classifyVerdict(verdict: string | null, game: Json): string {
  if (verdict) {
    if (verdict.includes("world streaming")) return "streaming";
    if (verdict.includes("NEVER STARTED STREAMING")) return "stalled";
    if (verdict.includes("no InGame")) return "no-ingame";
  }
  if (game?.reached_ingame) return game.slice_warnings ? "streaming" : "stalled";
  return "unjudged";
}

function summarizePreflight(runDir: string) {
  const result: Json = {};
  const pre = join(runDir, "preflight.txt");
  if (isFile(pre)) {
    const lines = splitLines(readText(pre))
      .map((l) => l.trim())
      .filter(Boolean);
    result.headline = lines[0] ?? "";
    const question = lines.find((l) => l.startsWith("Question:"));
    result.question = question ? question.slice("Question:".length).trim() : null;
    result.notes = lines.slice(1).filter((l) => !l.startsWith("Question:")).map((l) => clip(l, 240));
  }
  const tests = join(runDir, "tests.txt");
  if (isFile(tests)) {
    let passed = 0;
    let failed = 0;
    for (const match of readText(tests).matchAll(/test result: \w+\. (\d+) passed; (\d+) failed/g)) {
      passed += Number(match[1]);
      failed += Number(match[2]);
    }
    result.tests = { passed, failed };
  }
  const install = join(runDir, "install.txt");
  if (isFile(install)) {
    result.install_checks = splitLines(readText(install))
      .filter((l) => /^\s*(OK|FAIL|WARN)/.test(l))
      .map((l) => l.trim());
  }
  const build = readJson(join(runDir, "build.json"));
  if (build && typeof build === "object" && !Array.isArray(build)) {
    result.netd_build = {
      sha256: get(build, "sha256"),
      profile: get(build, "profile"),
      revision: String(build.revision || "").slice(0, 10),
      local_state: get(build, "local_state"),
      local_changes: (build.local_changes || []).length,
    };
  }
  return result;
}

function findCitations(name: string, texts: [string, string[]][]) {
  const found: Json[] = [];
  for (const [source, lines] of texts) {
    lines.forEach((line, index) => {
      if (line.includes(name)) found.push({ file: source, line: index + 1, text: clip(line.trim(), 220) });
    });
  }
  return found.slice(0, 20);
}

function runDate(name: string, newestMs: number): string {
  const match = /(20\d{6})(?:-(\d{6}))?/.exec(name);
  if (match) {
    const day = match[1];
    let stamp = `${day.slice(0, 4)}-${day.slice(4, 6)}-${day.slice(6)}`;
    if (match[2]) stamp += `T${match[2].slice(0, 2)}:${match[2].slice(2, 4)}:${match[2].slice(4)}`;
    return stamp;
  }
  const date = new Date(newestMs);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

// A thumbnail URL names its run and file: data/thumbs/<run>--<file>.small.jpg
export function thumbSource(name: string): string | null {
  const split = name.indexOf("--");
  if (split < 1 || !name.endsWith(".small.jpg")) return null;
  const run = name.slice(0, split);
  const file = name.slice(split + 2);
  if (/[\\/:]|\.\./.test(run + file)) return null;
  const path = join(RUNS_DIR, run, file);
  return isFile(path) ? path : null;
}

function buildRuns(cache: FileCache, thumbsDir: string | null) {
  const texts: [string, string[]][] = CITATION_SOURCES.flatMap((pattern) => glob(pattern)).map((p) => [rel(p), splitLines(readText(p))]);
  const runs: Json[] = [];
  for (const runDir of list(RUNS_DIR).filter(isDir)) {
    const name = runDir.split(sep).pop()!;
    const files = walkFiles(runDir).map((path) => ({ path, stat: statSync(path) }));
    const newest = files.length ? Math.max(...files.map((f) => f.stat.mtimeMs)) : statSync(runDir).mtimeMs;
    const run: Json = {
      id: name,
      kind: name.startsWith("preflight") ? "preflight" : "run",
      date: runDate(name, newest),
      modified: isoUtc(newest),
      path: rel(runDir),
      files: files.map((f) => ({ name: relative(runDir, f.path).split(sep).join("/"), size: f.stat.size })),
      total_bytes: files.reduce((sum, f) => sum + f.stat.size, 0),
    };
    const privateLog = join(runDir, "private-run.log");
    const phases = list(runDir, (n) => /^phase.*\.log$/.test(n));
    if (isFile(privateLog)) run.client = cache.get(privateLog, "private-run", (p) => summarizeRunText(readText(p)));
    else if (phases.length) run.client = summarizeRunText(phases.map(readText).join("\n"));
    const netd = join(runDir, "netd.log");
    if (isFile(netd) && statSync(netd).size) run.netd = cache.get(netd, "netd", summarizeNetd);
    const game = ["Game.log", "Game.log.snapshot"].map((n) => join(runDir, n)).find(isFile);
    if (game) run.game = cache.get(game, "game", summarizeGameLog);
    const probe = join(runDir, "probe.log");
    if (isFile(probe)) {
      const probeLines = splitLines(readText(probe));
      const counts = probeLines.filter((l) => l.includes("counts"));
      const last = counts.length ? counts[counts.length - 1] : probeLines[probeLines.length - 1] ?? "";
      run.probe = { lines: probeLines.length, last: clip(last, 200) };
    }
    for (const ocr of list(runDir, (n) => n.endsWith(".ocr.txt"))) {
      (run.ocr ??= []).push({ file: ocr.split(sep).pop(), text: clip(readText(ocr), 500) });
    }
    for (const thumb of list(runDir, (n) => n.endsWith(".small.jpg"))) {
      const target = `${name}--${thumb.split(sep).pop()}`;
      if (thumbsDir) {
        const copy = join(thumbsDir, target);
        if (!isFile(copy) || statSync(copy).size !== statSync(thumb).size) copyFileSync(thumb, copy);
      }
      (run.thumbs ??= []).push(`data/thumbs/${target}`);
    }
    if (run.kind === "preflight") run.preflight = summarizePreflight(runDir);
    run.outcome = run.kind === "preflight" ? "preflight" : classifyVerdict(run.client?.verdict ?? null, run.game);
    run.cited_in = findCitations(name, texts);
    runs.push(run);
  }
  runs.sort((a, b) => (a.date === b.date ? (a.modified < b.modified ? 1 : -1) : a.date < b.date ? 1 : -1));
  if (thumbsDir) {
    const kept = new Set(runs.flatMap((r) => (r.thumbs ?? []).map((t: string) => t.split("/").pop())));
    for (const stale of list(thumbsDir, (n) => n.endsWith(".jpg"))) {
      if (!kept.has(stale.split(sep).pop())) unlinkSync(stale);
    }
  }

  const loose = list(LOGS_DIR)
    .filter(isFile)
    .map((path) => {
      const fileName = path.split(sep).pop()!;
      const stat = statSync(path);
      return { name: fileName, group: fileName.split(/[-_.0-9]/)[0] || fileName, size: stat.size, modified: isoUtc(stat.mtimeMs) };
    });

  const experiments: Json[] = [];
  const abFile = join(LOGS_DIR, "ab-runs.jsonl");
  if (isFile(abFile)) {
    for (const line of splitLines(readText(abFile))) {
      let entry: Json;
      try {
        entry = JSON.parse(line);
      } catch {
        continue;
      }
      const client = entry.client || {};
      const server = entry.server || {};
      const counts = server.counts || {};
      experiments.push({
        label: get(entry, "label"),
        warnings: get(client, "warning_count"),
        spawn_s: get(client, "spawn_s"),
        markers: get(client, "markers"),
        replay_chunks: get(server, "replay_chunks"),
        window: get(server, "replay_window"),
        heartbeat: get(counts, "heartbeat"),
        resend: get(counts, "resend"),
        reply: get(counts, "reply"),
        activity_stream: counts["activity-stream"] ?? 0,
      });
    }
  }
  return { runs, loose_logs: loose, experiments };
}

// ------------------------------------------------------------------ atlas, meanings, wire

function conceptAddedDates(): Record<string, string> {
  const added: Record<string, string> = {};
  let stamp: string | null = null;
  for (const line of splitLines(git("log", "--diff-filter=A", "--format=@%cI", "--name-only", "--", "research/atlas/ontology/concepts"))) {
    if (line.startsWith("@")) stamp = line.slice(1);
    else if (line.trim() && stamp) added[line.trim().split("/").pop()!.replace(/\.json$/, "")] = stamp; // newest first: the oldest add wins
  }
  return added;
}

function buildAtlas() {
  const added = conceptAddedDates();
  const cards: Json[] = [];
  for (const path of list(CONCEPTS, (n) => n.endsWith(".json"))) {
    const card = readJson(path);
    if (!card || typeof card !== "object" || Array.isArray(card)) continue;
    const stem = path.split(sep).pop()!.replace(/\.json$/, "");
    const wire = card.wire || {};
    cards.push({
      uid: card.uid ?? stem,
      kind: get(card, "kind"),
      name: get(card, "name"),
      aliases: card.aliases || [],
      summary: clip(card.summary, 900),
      purpose: clip(card.purpose, 700),
      authority: get(card, "authority"),
      wire: { id: get(wire, "id"), direction: get(wire, "direction"), transport: get(wire, "transport") },
      status: get(card, "status"),
      confidence: get(card, "confidence"),
      fields: (card.fields || [])
        .filter((f: Json) => f && typeof f === "object")
        .map((f: Json) => ({
          name: get(f, "name"),
          type: get(f, "type"),
          where: get(f, "where"),
          meaning: get(f, "meaning"),
          evidence: get(f, "evidence"),
          note: clip(f.note, 400),
        })),
      relations: (card.relations || []).filter((r: Json) => r && typeof r === "object" && !Array.isArray(r)),
      evidence: (card.evidence || [])
        .filter((e: Json) => e && typeof e === "object")
        .map((e: Json) => ({ type: get(e, "type"), ref: clip(e.ref, 700) })),
      build: String(card.build || "").slice(0, 16),
      owners: get(card, "owners"),
      file: rel(path),
      modified: isoMtime(path),
      added: added[stem] ?? null,
    });
  }
  const fields = cards.flatMap((c) => c.fields);
  return {
    cards,
    stats: {
      cards: cards.length,
      fields: fields.length,
      relations: cards.reduce((sum, c) => sum + c.relations.length, 0),
      by_kind: countBy(cards, (c) => c.kind).toObject(),
      by_status: countBy(cards, (c) => c.status).toObject(),
      by_confidence: countBy(cards, (c) => c.confidence).toObject(),
      field_evidence: countBy(fields, (f: Json) => f.evidence || "none").toObject(),
    },
  };
}

function parseMarkdownTable(lines: string[]): string[][] {
  const rows: string[][] = [];
  for (const line of lines) {
    const cells = line
      .trim()
      .replace(/^\|+|\|+$/g, "")
      .split(/(?<!\\)\|/)
      .map((cell) => cell.trim());
    if (cells.filter(Boolean).every((cell) => /^:?-{2,}:?$/.test(cell))) continue;
    rows.push(cells);
  }
  return rows;
}

function buildMeanings() {
  const sections = readFindings();

  const out: Json[] = [];
  const unnamed: Json[] = [];
  const totals = new Counter<string>();
  for (const section of sections) {
    const body = section.body;
    const lower = body.toLowerCase();
    const words: Record<string, number> = {};
    for (const word of EVIDENCE_WORDS) {
      words[word] = (lower.match(new RegExp(`\\b${word}\\b`, "g")) || []).length;
      totals.add(word, words[word]);
    }
    out.push({
      title: section.title,
      level: 2,
      file: section.file,
      date: section.date,
      status: section.status,
      lines: splitLines(body).length,
      words,
      wires: [...new Set([...body.matchAll(/`(0x[0-9a-f]{1,5})`/g)].map((m) => m[1]))].sort(),
      body,
    });
  }
  const table = splitLines(readText(UNNAMED)).filter((l) => l.trim().startsWith("|"));
  for (const cells of parseMarkdownTable(table).slice(1)) {
    if (cells.length >= 3) unnamed.push({ id: cells[0].replace(/^`+|`+$/g, ""), what: cells[1], evidence: cells[2] });
  }
  return { file: rel(UNNAMED), sections: out, unnamed, evidence_totals: totals.toObject() };
}

type Finding = { file: string; title: string; date: string; status: string; body: string };

/** Findings, newest first. The Rust tool in tools/ validates their front matter. */
function readFindings(): Finding[] {
  return [...new Bun.Glob("*.md").scanSync(FINDINGS)]
    .map((name) => {
      const path = join(FINDINGS, name);
      const [, head = "", body = ""] = /^---\r?\n([\s\S]*?)\r?\n---\r?\n([\s\S]*)$/.exec(readText(path)) || [];
      const field = (key: string) => (new RegExp(`^${key}:[ \\t]*(.*)$`, "m").exec(head)?.[1] || "").trim();
      return { file: rel(path), title: field("title") || name, date: field("date"), status: field("status"), body: body.trim() };
    })
    .sort((a, b) => b.file.localeCompare(a.file));
}

function buildWire(atlas: Json) {
  const byWire = new Map<number, Json>();
  const entry = (id: number) => {
    if (!byWire.has(id)) byWire.set(id, { id, sources: [] });
    return byWire.get(id);
  };
  const isInt = (v: unknown): v is number => typeof v === "number" && Number.isInteger(v);

  const registry = readJson(join(ATLAS, "az-type-registry.json")) || {};
  for (const item of registry.types || []) {
    if (!isInt(item.wire_type)) continue;
    const row = entry(item.wire_type);
    if (!("name" in row)) row.name = get(item, "name");
    row.in_type_table = Boolean(item.in_type_table) || (row.in_type_table ?? false);
    row.sources.push("registry");
  }
  const javelin = readJson(join(ATLAS, "javelin-messages.json")) || {};
  for (const item of javelin.messages || []) {
    if (!isInt(item.wire_type)) continue;
    const row = entry(item.wire_type);
    row.name = item.name || (row.name ?? null);
    row.family = get(item, "family");
    row.sources.push("javelin");
  }
  for (const card of atlas.cards) {
    const raw = String(card.wire.id ?? "");
    if (!raw) continue;
    let id: number;
    if (raw.toLowerCase().startsWith("0x") && /^0x[0-9a-f]+$/i.test(raw)) id = parseInt(raw, 16);
    else if (/^[+-]?\d+$/.test(raw.trim())) id = parseInt(raw, 10);
    else continue;
    const row = entry(id);
    (row.cards ??= []).push({ uid: card.uid, status: card.status, confidence: card.confidence });
    row.name = row.name || card.name;
    row.direction = card.wire.direction || (row.direction ?? null);
    row.sources.push("card");
  }
  const bodies = readJson(join(FIXTURES, "wire-bodies.json")) || {};
  for (const record of bodies.records || []) {
    if (!isInt(record.wire_id)) continue;
    const row = entry(record.wire_id);
    row.fixtures = (row.fixtures ?? 0) + 1;
    row.name = row.name || (record.name ?? null);
    row.sources.push("fixture");
  }
  const inbound = readJson(join(DERIVED, "inbound-requests.json")) || {};
  for (const item of inbound.types || []) {
    if (!isInt(item.wire_type)) continue;
    const row = entry(item.wire_type);
    row.inbound_count = get(item, "count");
    row.direction = row.direction || "C2S";
    row.sources.push("inbound");
  }
  for (const match of new Set([...readFindings().map((f) => f.body).join("\n").matchAll(/`0x([0-9a-f]{1,5})`/g)].map((m) => m[1]))) {
    byWire.get(parseInt(match, 16))?.sources.push("meanings");
  }
  const rows = [...byWire.keys()].sort((a, b) => a - b).map((id) => {
    const row = byWire.get(id);
    row.sources = [...new Set(row.sources)].sort();
    return row;
  });
  return {
    rows,
    stats: {
      registry_names: registry.names || (registry.types || []).length,
      wire_ids: rows.length,
      in_type_table: rows.filter((r) => r.in_type_table).length,
      javelin_named: (javelin.messages || []).length,
      with_cards: rows.filter((r) => r.cards).length,
      with_fixtures: rows.filter((r) => r.fixtures).length,
      in_meanings: rows.filter((r) => r.sources.includes("meanings")).length,
      inbound_seen: rows.filter((r) => r.sources.includes("inbound")).length,
    },
  };
}

// ------------------------------------------------------------------ decompilation

function corpusSize(path: string) {
  const payload = readJson(path);
  let biggest = 0;
  let label = "";
  if (Array.isArray(payload)) {
    biggest = payload.length;
    label = "(root)";
  } else if (payload && typeof payload === "object") {
    for (const [key, value] of Object.entries(payload)) {
      if (value && typeof value === "object") {
        const size = Array.isArray(value) ? value.length : Object.keys(value).length;
        if (size > biggest) {
          biggest = size;
          label = key;
        }
      }
    }
  }
  return { entries: biggest, key: label };
}

function buildDecomp(cache: FileCache) {
  const functions = readJson(join(ATLAS, "client-functions.json")) || {};
  const builds = readJson(join(ATLAS, "builds.json")) || {};
  const installed: string = builds.installed?.sha256 || "";
  const landmarks: Json[] = [];
  for (const [key, value] of Object.entries<Json>(functions)) {
    if (key.startsWith("_") || !value || typeof value !== "object" || Array.isArray(value)) continue;
    const date = /_(20\d{6})$/.exec(key);
    const foundBy = String(value.found_by || "");
    const head = foundBy.split(":")[0].trim().toLowerCase();
    landmarks.push({
      symbol: key,
      va: get(value, "va"),
      build: String(value.build_sha256 || "").slice(0, 8),
      current: Boolean(installed) && value.build_sha256 === installed,
      what: clip(value.what, 1200),
      found_by: clip(foundBy, 300),
      method: foundBy.includes(":") && head.length <= 24 ? head : "unstated",
      date: date ? `${date[1].slice(0, 4)}-${date[1].slice(4, 6)}-${date[1].slice(6)}` : null,
    });
  }
  const symbols = new Set(landmarks.map((l) => l.symbol));
  const campaign = readJson(join(ATLAS, "decomp-campaign.json")) || {};
  const phases = (campaign.phases || []).map((phase: Json) => ({
    name: get(phase, "name"),
    title: get(phase, "title"),
    targets: (phase.targets || []).map((t: Json) => ({
      symbol: get(t, "symbol"),
      va: get(t, "va"),
      note: get(t, "note"),
      resolved: Boolean(t.va) || Boolean(t.symbol && symbols.has(t.symbol)),
    })),
  }));
  const listings = walkFiles(DECOMP_DIR).map((path) => {
    const stat = statSync(path);
    const fileName = relative(DECOMP_DIR, path).split(sep).join("/");
    const span = /([0-9a-f]{9})-([0-9a-f]{9})/.exec(fileName.split("/").pop()!);
    return {
      name: fileName,
      ext: fileName.includes(".") ? fileName.split(".").pop() : "",
      size: stat.size,
      span: span ? parseInt(span[2], 16) - parseInt(span[1], 16) : null,
      modified: isoUtc(stat.mtimeMs),
    };
  });
  const corpora = list(DERIVED, (n) => n.endsWith(".json"))
    .filter(isFile)
    .map((path) => ({ file: rel(path), size: statSync(path).size, ...cache.get(path, "corpus", corpusSize) }));
  const docs = DECOMP_DOCS.map((name) => join(ROOT, "research", "docs", name))
    .filter(isFile)
    .map((path) => {
      const text = readText(path);
      return {
        file: rel(path),
        title: firstHeading(text, path.split(sep).pop()!),
        headings: splitLines(text)
          .filter((l) => /^#{2,3} /.test(l))
          .map((l) => l.replace(/^[# ]+/, "").trim())
          .slice(0, 30),
      };
    });
  return {
    landmarks,
    phases,
    listings,
    corpora,
    docs,
    installed_build: installed.slice(0, 16),
    installed_version: builds.installed?.file_version ?? null,
    previous_version: builds.previous?.file_version ?? null,
    stats: {
      landmarks: landmarks.length,
      current_build: landmarks.filter((l) => l.current).length,
      historical: landmarks.filter((l) => !l.current).length,
      listings: listings.length,
      listing_bytes: listings.reduce((sum, l) => sum + l.size, 0),
      phases: phases.length,
      targets: phases.reduce((sum: number, p: Json) => sum + p.targets.length, 0),
    },
  };
}

// ------------------------------------------------------------------ fixtures, builds

function buildFixtures() {
  const fixtures = readJson(join(FIXTURES, "wire-fixtures.json")) || {};
  const bodies = readJson(join(FIXTURES, "wire-bodies.json")) || {};
  const datagrams: Json[] = fixtures.datagrams || [];
  const bundles: Json[] = fixtures.state_bundles || [];
  const channel1: Json[] = fixtures.channel1 || [];
  // A datagram shape reads "channel:length|channel:length".
  const channelRecords = new Counter<number>();
  const recordLengths: number[] = [];
  for (const datagram of datagrams) {
    for (const token of String(datagram.shape || "").split("|")) {
      const [channel, length] = [token.split(":")[0], token.split(":").slice(1).join(":")];
      if (/^\d+$/.test(channel) && /^\d+$/.test(length)) {
        channelRecords.add(Number(channel));
        recordLengths.push(Number(length));
      }
    }
  }
  const isNumber = (v: unknown) => typeof v === "number";
  return {
    build: String(fixtures.build_sha256 || "").slice(0, 16),
    source: clip(fixtures.source, 300),
    comment: clip(fixtures.$comment, 600),
    datagrams: datagrams.length,
    records_by_channel: [...channelRecords.entries()].sort((a, b) => a[0] - b[0]),
    record_lengths: recordLengths,
    records_per_datagram: [...countBy(datagrams, (d) => (d.records || []).length).entries()].sort((a, b) => a[0] - b[0]),
    channel1: {
      count: channel1.length,
      body_lengths: countBy(channel1, (c) => c.body_length ?? null).mostCommon(),
      track: channel1.filter((c) => isNumber(c.x) && isNumber(c.y)).map((c) => [c.x, c.y, c.yaw ?? null]),
    },
    state_bundles: {
      count: bundles.length,
      lengths: bundles.map((b) => b.length ?? null),
      distinct_sources: new Set(bundles.map((b) => String(b.source ?? null))).size,
    },
    bodies: (bodies.records || []).map((r: Json) => ({
      wire_id: get(r, "wire_id"),
      name: get(r, "name"),
      channel: get(r, "channel"),
      payload_len: get(r, "payload_len"),
      header_len: get(r, "header_len"),
      source: clip(r.source, 160),
      head: String(r.body || "").slice(0, 48),
    })),
    hex_files: list(FIXTURES, (n) => n.endsWith(".hex")).map((path) => ({
      name: path.split(sep).pop(),
      size: statSync(path).size,
      bytes: Math.floor(readText(path).replace(/[^0-9a-fA-F]/g, "").length / 2),
    })),
  };
}

// json.dumps with Python's default separators and ASCII escaping, so long
// nested values read the same as they do in builds.json reviews.
function compactJson(value: Json): string {
  return JSON.stringify(value, null, 1)
    .replace(/\n\s*/g, " ")
    .replace(/\[ /g, "[")
    .replace(/ \]/g, "]")
    .replace(/\{ /g, "{")
    .replace(/ \}/g, "}")
    .replace(/[\u007f-\uffff]/g, (c) => "\\u" + c.charCodeAt(0).toString(16).padStart(4, "0"));
}

function buildBuilds() {
  const builds = readJson(join(ATLAS, "builds.json")) || {};
  const flatten = (value: Json, depth = 0): Json => {
    if (value && typeof value === "object" && !Array.isArray(value) && depth < 2) {
      return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, flatten(v, depth + 1)]));
    }
    if (value && typeof value === "object") return clip(compactJson(value), 400);
    return typeof value === "string" ? clip(value, 500) : value;
  };
  const roleKeys = ["installed", "runtime_copy", "previous"].filter((k) => k in builds);
  return {
    comment: clip(builds.$comment, 500),
    roles: Object.fromEntries(roleKeys.map((k) => [k, flatten(builds[k])])),
    sessions: (builds.sessions || []).map((s: Json) => flatten(s)),
    notes: Object.fromEntries(
      Object.entries(builds)
        .filter(([k]) => !roleKeys.includes(k) && !k.startsWith("$") && k !== "sessions")
        .map(([k, v]) => [k, flatten(v)]),
    ),
  };
}

// ------------------------------------------------------------------ roadmap, activity

function parseTaskFile(path: string) {
  const text = readText(path);
  const table: string[] = [];
  let inTasks = false;
  for (const line of splitLines(text)) {
    if (line.startsWith("## ")) {
      inTasks = line.trim() === "## Tasks";
      continue;
    }
    if (inTasks && line.trim().startsWith("|")) table.push(line);
  }
  const parsed = parseMarkdownTable(table);
  const tasks: Json[] = [];
  if (parsed.length) {
    const header = parsed[0].map((h) => h.toLowerCase());
    for (const cells of parsed.slice(1)) {
      const row: Record<string, string> = {};
      header.forEach((h, i) => {
        if (i < cells.length) row[h] = cells[i];
      });
      tasks.push({ id: row.id ?? null, what: clip(row.what, 240), evidence: row.evidence ?? "" });
    }
  }
  const logs = [...text.matchAll(/^- \*\*(L\d+)\*\*\s*[-\u2013\u2014:]\s*(.+)$/gm)];
  return {
    file: rel(path),
    title: firstHeading(text, path.split(sep).pop()!.replace(/\.md$/, "")),
    modified: isoMtime(path),
    specs: [...text.matchAll(/^- \*\*(S\d+)\*\*/gm)].length,
    tasks,
    log_entries: logs.length,
    recent_log: logs.slice(-4).reverse().map((m) => ({ id: m[1], text: clip(m[2], 360) })),
  };
}

function buildRoadmap() {
  const status = join(ROOT, "STATUS.md");
  const adrs = glob("docs/adr/*.md")
    .filter((p) => /^\d/.test(p.split(sep).pop()!))
    .map((path) => {
      const text = readText(path);
      return {
        file: rel(path),
        title: firstHeading(text, path.split(sep).pop()!.replace(/\.md$/, "")),
        status: /^Status:\s*(.+)$/m.exec(text)?.[1].trim() ?? null,
        date: /^Date:\s*(.+)$/m.exec(text)?.[1].trim() ?? null,
      };
    });
  const plans = glob("docs/plans/*.md").map((path) => {
    const text = readText(path);
    return {
      file: rel(path),
      title: firstHeading(text, path.split(sep).pop()!.replace(/\.md$/, "")),
      headings: splitLines(text)
        .filter((l) => l.startsWith("## "))
        .map((l) => l.replace(/^[# ]+/, "").trim())
        .slice(0, 12),
      modified: isoMtime(path),
    };
  });
  const researchDocs = glob("research/docs/*.md").map((path) => ({
    file: rel(path),
    title: firstHeading(readText(path), path.split(sep).pop()!.replace(/\.md$/, "")),
    size: statSync(path).size,
    modified: isoMtime(path),
  }));
  return {
    status: {
      file: "STATUS.md",
      markdown: isFile(status) ? readText(status) : "",
      modified: isFile(status) ? isoMtime(status) : null,
    },
    tasks: glob("odd/tasks/*.md").map(parseTaskFile),
    adrs,
    plans,
    research_docs: researchDocs,
  };
}

const CONVENTIONAL = /^(\w+)(?:\(([^)]*)\))?!?:\s*(.*)$/;

function buildActivity() {
  const commits = splitLines(git("log", "--format=%h\x1f%cI\x1f%s"))
    .map((line) => line.split("\x1f"))
    .filter((parts) => parts.length === 3)
    .map(([hash, date, subject]) => {
      const match = CONVENTIONAL.exec(subject);
      return {
        hash,
        date,
        type: match ? match[1] : "other",
        scopes: match ? (match[2] || "").split(",").map((s) => s.trim()).filter(Boolean) : [],
        subject: match ? match[3] : subject,
      };
    });
  const growth: [string, number][] = [];
  let total = 0;
  for (const { date } of readFindings().reverse()) {
    total += 1;
    if (growth.at(-1)?.[0] === date) growth[growth.length - 1][1] = total;
    else growth.push([date, total]);
  }
  const status = splitLines(git("status", "--porcelain")).filter((l) => l.trim());
  return {
    head: git("rev-parse", "--short", "HEAD").trim(),
    branch: git("rev-parse", "--abbrev-ref", "HEAD").trim(),
    dirty: { modified: status.filter((l) => !l.startsWith("??")).length, untracked: status.filter((l) => l.startsWith("??")).length },
    commits,
    meanings_growth: growth,
  };
}

// ------------------------------------------------------------------ progress

const KNOWLEDGE_STATES = ["none", "identified", "decoded", "understood"];
const SERVER_STATES = ["none", "partial", "implemented", "verified"];
const PENDING_STATES = ["open", "blocked", "done", "dropped"];

type Markdown = { head: string; body: string; field: (key: string) => string };

function readMarkdown(path: string): Markdown {
  const text = readText(path);
  const match = /^---\n([\s\S]*?)\n---\n([\s\S]*)$/.exec(text);
  const head = match ? match[1] : "";
  return {
    head,
    body: match ? match[2] : text,
    field: (key) => (new RegExp(`^${key}:[ \\t]*(.*)$`, "m").exec(head)?.[1] || "").trim(),
  };
}

function markdownSection(body: string, name: string): string[] {
  const found: string[] = [];
  let inside = false;
  for (const line of splitLines(body)) {
    if (line.startsWith("## ")) {
      if (inside) break;
      inside = line.trim() === `## ${name}`;
      continue;
    }
    if (inside) found.push(line);
  }
  return found;
}

function registryComponents(): Set<string> {
  const registry = readJson(join(ATLAS, "az-type-registry.json")) || {};
  const names = new Set<string>();
  for (const item of registry.types || []) {
    const name = String(item?.name || "");
    const cut = ["ComponentServerFacet", "ComponentClientFacet"]
      .map((facet) => name.indexOf(facet))
      .filter((index) => index >= 0)
      .reduce((a, b) => Math.min(a, b), Infinity);
    if (!Number.isFinite(cut)) continue;
    // Same rule as tools/crates/everfall-knowledge/src/record.rs RegisteredType::component.
    const component = name.slice(0, cut).split("::").pop() || "";
    if (component) names.add(component);
  }
  return names;
}

function buildProgress() {
  const classified: Record<string, string> = readJson(join(PROGRESS, "components.json")) || {};
  const components = registryComponents();
  const findings = readFindings();
  const findingIndex = new Map<string, number>();
  const findingTimeline: Json[] = [];
  findings.forEach((finding, index) => {
    const doc = readMarkdown(join(ROOT, finding.file));
    const id = doc.field("id") || "finding-" + finding.file.split("/").pop()!.replace(/\.md$/, "");
    findingIndex.set(id, index);
    findingTimeline.push({
      kind: "finding",
      id,
      date: finding.date,
      title: finding.title,
      status: finding.status,
      file: finding.file,
      target: `#/meanings/${index}`,
    });
  });

  const runs: Json[] = list(RUN_DOCS, (name) => name.endsWith(".md")).map((path) => {
    const doc = readMarkdown(path);
    const stem = path.split(sep).pop()!.replace(/\.md$/, "");
    const folder = doc.field("folder") || `.azoth/logs/runs/${stem}`;
    const photos: Json[] = [];
    for (const line of markdownSection(doc.body, "Photos")) {
      const photo = /^\s*-\s+([^:]+?):\s*(.*)$/.exec(line);
      if (!photo) continue;
      const file = photo[1].trim();
      const full = join(ROOT, folder, file);
      const exists = isFile(full);
      photos.push({
        file,
        caption: photo[2].trim(),
        path: `${folder.replace(/\/+$/, "")}/${file}`,
        exists,
      });
    }
    const id = doc.field("id") || stem;
    return {
      kind: "run",
      id,
      date: doc.field("date"),
      title: doc.field("title"),
      result: doc.field("result"),
      folder,
      file: rel(path),
      target: isDir(join(RUNS_DIR, id)) ? `#/runs/${encodeURIComponent(id)}` : `raw/research/runs/${encodeURIComponent(id)}.md`,
      photos,
    };
  });

  const pending: Json[] = list(PENDING_DIR, (name) => name.endsWith(".md")).map((path) => {
    const doc = readMarkdown(path);
    const stem = path.split(sep).pop()!.replace(/\.md$/, "");
    return {
      id: doc.field("id") || `pending-${stem}`,
      title: doc.field("title"),
      area: doc.field("area"),
      priority: doc.field("priority"),
      state: doc.field("state"),
      system: doc.field("system") || null,
      file: rel(path),
    };
  });

  const evidence = (ref: string) => {
    if (ref.startsWith("card:")) {
      const uid = ref.slice("card:".length);
      return { kind: "card", ref: uid, label: uid, target: `#/atlas/${encodeURIComponent(uid)}` };
    }
    if (ref.startsWith("finding:")) {
      const id = ref.slice("finding:".length);
      const index = findingIndex.get(id);
      const stem = id.replace(/^finding-/, "");
      return {
        kind: "finding",
        ref: id,
        label: id,
        target: index == null ? `raw/research/findings/${encodeURIComponent(stem)}.md` : `#/meanings/${index}`,
      };
    }
    if (ref.startsWith("run:")) {
      const id = ref.slice("run:".length);
      const target = isDir(join(RUNS_DIR, id)) ? `#/runs/${encodeURIComponent(id)}` : `raw/research/runs/${encodeURIComponent(id)}.md`;
      return { kind: "run", ref: id, label: id, target };
    }
    return { kind: "file", ref, label: ref, target: "raw/" + ref.split("/").map(encodeURIComponent).join("/") };
  };

  const systems: Json[] = list(SYSTEMS_DIR, (name) => name.endsWith(".json")).map((path) => {
    const raw = readJson(path) || {};
    const id = String(raw.id || path.split(sep).pop()!.replace(/\.json$/, ""));
    const capabilities = (raw.capabilities || []).map((cap: Json) => ({
      id: String(cap.id || ""),
      title: String(cap.title || ""),
      knowledge: String(cap.knowledge || "none"),
      server: String(cap.server || "none"),
      evidence: (cap.evidence || []).map(evidence),
      missing: String(cap.missing || ""),
      lab: Boolean(cap.lab),
      reviewed: Boolean(cap.reviewed),
    }));
    return {
      id,
      title: String(raw.title || id),
      why: String(raw.why || ""),
      capabilities,
      pending: pending.filter((item) => item.system === id),
    };
  });

  const allCaps = systems.flatMap((system) => system.capabilities.map((cap: Json) => ({ ...cap, system: system.id })));
  const knowledge = KNOWLEDGE_STATES.map((state) => ({ state, count: allCaps.filter((cap: Json) => cap.knowledge === state).length }));
  const server = SERVER_STATES.map((state) => ({ state, count: allCaps.filter((cap: Json) => cap.server === state).length }));
  const pendingByState: Record<string, number> = {};
  for (const state of PENDING_STATES) pendingByState[state] = pending.filter((item) => item.state === state).length;

  const systemsById = new Map(systems.map((system) => [system.id, system]));
  const places = new Set(Object.values(classified));
  const citedCards = new Set(allCaps.flatMap((cap: Json) => cap.evidence.filter((e: Json) => e.kind === "card").map((e: Json) => e.ref)));
  const cards = list(CONCEPTS, (name) => name.endsWith(".json")).map((path) => path.split(sep).pop()!.replace(/\.json$/, ""));
  const drafts: string[] = [];
  for (const system of systems) {
    for (const cap of system.capabilities) {
      if (!cap.reviewed) drafts.push(`${system.id}/${cap.id}`);
    }
  }

  const history: Json[] = [];
  const historyFile = join(PROGRESS, "history.jsonl");
  if (isFile(historyFile)) {
    for (const line of splitLines(readText(historyFile))) {
      if (!line.trim()) continue;
      try {
        history.push(JSON.parse(line));
      } catch {
        // A half-written line is skipped until the next build.
      }
    }
  }

  const timeline = [...findingTimeline, ...runs].sort((a, b) => {
    if (a.date !== b.date) return a.date < b.date ? 1 : -1;
    if (a.kind !== b.kind) return a.kind === "run" ? -1 : 1;
    return String(a.id).localeCompare(String(b.id));
  });

  return {
    totals: {
      systems: systems.length,
      capabilities: allCaps.length,
      reviewed: allCaps.filter((cap: Json) => cap.reviewed).length,
      components: components.size,
      components_classified: Object.keys(classified).length,
      lab_only: allCaps.filter((cap: Json) => cap.lab).length,
      knowledge,
      server,
      findings: findings.length,
      runs: runs.length,
      pending: pendingByState,
    },
    systems: systems.map((system) => ({ ...system })),
    classify: {
      components: [...components].filter((name) => !(name in classified)).sort(),
      systems: [...systemsById.keys()].filter((id) => !places.has(id)).sort(),
      cards: cards.filter((uid) => !citedCards.has(uid)).sort(),
      drafts,
    },
    history,
    timeline,
  };
}

/** Every .rs file under server/, without walking cargo's target dir. */
export function rustSources(): string[] {
  return walkFiles(join(ROOT, "server"), (name) => name === "target").filter((p) => p.endsWith(".rs"));
}

function countRustTests() {
  let declared = 0;
  let files = 0;
  for (const path of rustSources()) {
    const hits = (readText(path).match(/#\[(?:tokio::)?test\]/g) || []).length;
    if (hits) {
      files += 1;
      declared += hits;
    }
  }
  return { declared, files };
}

// ------------------------------------------------------------------ overview

function cumulative(dates: string[]): [string, number][] {
  let total = 0;
  return [...countBy(dates, (d) => d).entries()]
    .sort((a, b) => (a[0] < b[0] ? -1 : 1))
    .map(([day, count]) => [day, (total += count)]);
}

function buildOverview(r: Record<Section, Json>, rustTests: Json) {
  const statusText: string = r.roadmap.status.markdown;
  const cargo = /`cargo test`:\s*(\d+) passed \(([^)]+)\),\s*(\d+) failed/.exec(statusText);
  const next = /^## (Next[^\n]*)\n([\s\S]*?)(?=^## |(?![\s\S]))/m.exec(statusText);
  const milestone = /^## (Milestone[^\n]*)/m.exec(statusText);
  const taskRows = r.roadmap.tasks.flatMap((t: Json) => t.tasks);
  return {
    client_version: r.decomp.installed_version,
    headline: { milestone: milestone?.[1] ?? null, next_title: next?.[1] ?? null, next: next ? next[2].trim() : "" },
    tests: {
      cargo_passed: cargo ? Number(cargo[1]) : null,
      cargo_date: cargo?.[2] ?? null,
      cargo_failed: cargo ? Number(cargo[3]) : null,
      rust_declared: rustTests,
    },
    runs: {
      total: r.runs.runs.length,
      outcomes: countBy(r.runs.runs, (run: Json) => run.outcome).toObject(),
      latest: r.runs.runs.slice(0, 6).map((run: Json) => ({
        id: run.id,
        date: run.date,
        outcome: run.outcome,
        verdict: run.client?.verdict || run.preflight?.headline || null,
      })),
    },
    atlas: r.atlas.stats,
    meanings: {
      sections: r.meanings.sections.length,
      unnamed: r.meanings.unnamed.length,
      evidence: r.meanings.evidence_totals,
    },
    wire: r.wire.stats,
    decomp: r.decomp.stats,
    fixtures: {
      datagrams: r.fixtures.datagrams,
      bodies: r.fixtures.bodies.length,
      state_bundles: r.fixtures.state_bundles.count,
      channel1: r.fixtures.channel1.count,
    },
    tasks: {
      files: r.roadmap.tasks.length,
      rows: taskRows.length,
      pending: taskRows.filter((row: Json) => /pending/.test(String(row.evidence || "").toLowerCase())).length,
    },
    curves: {
      cards: cumulative(r.atlas.cards.filter((c: Json) => c.added).map((c: Json) => c.added.slice(0, 10))),
      landmarks: cumulative(r.decomp.landmarks.filter((l: Json) => l.date).map((l: Json) => l.date)),
      meanings: r.activity.meanings_growth,
    },
    commits_by_day: [...countBy(r.activity.commits, (c: Json) => c.date.slice(0, 10)).entries()].sort((a, b) => (a[0] < b[0] ? -1 : 1)),
  };
}

// ------------------------------------------------------------------ the ledger

export type DataFile = { text: string; bytes: number; hash: string; gzip: Uint8Array };

/** Holds every section in memory and rebuilds only the ones asked for. */
export class Ledger {
  readonly results = {} as Record<Section, Json>;
  readonly files = new Map<string, DataFile>();
  manifest: Json = null;
  private cache: FileCache;
  private rustTests: Json = null;

  constructor(private options: { thumbsDir: string | null; cacheFile: string | null }) {
    this.cache = new FileCache(options.cacheFile);
  }

  /** Rebuilds the given sections (dependants included) and the overview; returns the data files that changed. */
  build(requested: Iterable<Section | "rust"> = [...SECTIONS, "rust"]): { changed: string[]; ms: number } {
    const started = performance.now();
    const wanted = new Set(requested);
    if (wanted.has("atlas")) wanted.add("wire");
    if (wanted.has("rust") || this.rustTests === null) this.rustTests = countRustTests();
    const builders: Record<Section, () => Json> = {
      runs: () => buildRuns(this.cache, this.options.thumbsDir),
      atlas: buildAtlas,
      meanings: buildMeanings,
      wire: () => buildWire(this.results.atlas),
      decomp: () => buildDecomp(this.cache),
      fixtures: buildFixtures,
      builds: buildBuilds,
      roadmap: buildRoadmap,
      activity: buildActivity,
      progress: buildProgress,
    };
    for (const section of SECTIONS) {
      if (wanted.has(section) || !(section in this.results)) this.results[section] = builders[section]();
    }
    this.cache.save();
    const changed: string[] = [];
    const payloads: [string, Json][] = [...SECTIONS.map((s) => [`${s}.json`, this.results[s]] as [string, Json]), ["overview.json", buildOverview(this.results, this.rustTests)]];
    for (const [name, payload] of payloads) {
      const text = JSON.stringify(payload);
      const hash = new Bun.CryptoHasher("sha1").update(text).digest("hex").slice(0, 12);
      if (this.files.get(name)?.hash === hash) continue;
      this.files.set(name, { text, bytes: Buffer.byteLength(text), hash, gzip: Bun.gzipSync(text) });
      changed.push(name);
    }
    const ms = Math.round(performance.now() - started);
    this.manifest = {
      generatedAt: isoUtc(Date.now()),
      durationMs: ms,
      head: this.results.activity.head,
      branch: this.results.activity.branch,
      dirty: this.results.activity.dirty,
      changed,
      files: Object.fromEntries([...this.files].map(([name, file]) => [name, { bytes: file.bytes, hash: file.hash }])),
    };
    return { changed, ms };
  }
}

if (import.meta.main) {
  mkdirSync(join(OUT, "thumbs"), { recursive: true });
  const ledger = new Ledger({ thumbsDir: join(OUT, "thumbs"), cacheFile: CACHE_FILE });
  const { ms } = ledger.build();
  for (const [name, file] of ledger.files) writeFileSync(join(OUT, name), file.text);
  writeFileSync(join(OUT, "manifest.json"), JSON.stringify(ledger.manifest));
  const total = [...ledger.files.values()].reduce((sum, f) => sum + f.bytes, 0);
  console.log(`dev-web: ${ledger.files.size} data files, ${Math.round(total / 1024)} KiB in ${ms} ms -> ${rel(OUT)}`);
}