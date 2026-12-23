// Everfall dev ledger: the local server.
//
//   bun platform/dev-web/serve.ts [--port 8091]
//
// Keeps every data file in memory, watches the sources with native file
// events, rebuilds only the sections a change touches, and pushes the result
// to open pages over Server-Sent Events. Binds to 127.0.0.1 only: the data
// comes from ignored local logs.

import { watch, type FSWatcher } from "node:fs";
import { join, relative, resolve, sep } from "node:path";
import { HERE, Ledger, ROOT, type Section, thumbSource } from "./build.ts";

const SITE = join(HERE, "site");
const RAW_LIMIT = 2 * 1024 * 1024;
const DEBOUNCE_MS = 250;
const ACTIVITY_MAX_AGE_MS = 30_000;
const HEARTBEAT_MS = 15_000;

// Repository paths the page may open as raw text. Nothing else is served.
const RAW_ALLOWED = [
  ".azoth/logs/runs/",
  "research/atlas/",
  "research/docs/",
  "research/derived/",
  "research/fixtures/",
  "research/generated/",
  "docs/archive/logs/",
  "docs/plans/",
  "docs/adr/",
  "STATUS.md",
  "server/README.md",
  "services/launcher/README.md",
];
const RAW_REFUSED_SUFFIXES = [".env", ".pem", ".key", ".pfx", ".p12", ".crt"];
const STATIC_FILES: Record<string, string> = {
  "/": "index.html",
  "/index.html": "index.html",
  "/app.js": "app.js",
  "/style.css": "style.css",
};

const port = Number(process.argv[process.argv.indexOf("--port") + 1]) || 8091;

// ------------------------------------------------------------------ data

const started = performance.now();
const ledger = new Ledger({ thumbsDir: null, cacheFile: join(HERE, "site", "data", ".cache.json") });
const first = ledger.build();
let lastActivity = Date.now();
log(`built ${ledger.files.size} data files in ${first.ms} ms`);

const clients = new Set<ReadableStreamDefaultController<string>>();

function broadcast(event: string, payload: unknown) {
  const message = `event: ${event}\ndata: ${JSON.stringify(payload)}\n\n`;
  for (const client of clients) {
    try {
      client.enqueue(message);
    } catch {
      clients.delete(client);
    }
  }
}

function rebuild(sections: Set<Section | "rust">, reason: string) {
  if (Date.now() - lastActivity > ACTIVITY_MAX_AGE_MS) sections.add("activity");
  if (sections.has("activity")) lastActivity = Date.now();
  try {
    const { changed, ms } = ledger.build(sections);
    log(`rebuilt ${[...sections].join(", ") || "overview"} in ${ms} ms (${reason}); changed: ${changed.join(", ") || "nothing"}`);
    if (changed.length) broadcast("update", { generatedAt: ledger.manifest.generatedAt, changed });
  } catch (error) {
    // A half-written source file must not stop the server; the next event retries.
    log(`rebuild failed (${reason}): ${error}`);
  }
}

// ------------------------------------------------------------------ watching

/** Which sections a changed repository path feeds. Empty means ignore it. */
function sectionsFor(path: string, kind: string): (Section | "rust")[] {
  if (path.startsWith(".azoth/logs/")) {
    const rest = path.slice(".azoth/logs/".length);
    if (rest.startsWith("runs/")) return ["runs", "progress"];
    if (rest === "ab-runs.jsonl") return ["runs"];
    // Loose logs grow all the time while a stack runs; the page lists them by name,
    // so only a file appearing or going counts.
    return !rest.includes("/") && kind === "rename" ? ["runs"] : [];
  }
  if (path === "STATUS.md") return ["roadmap", "runs"];
  if (path === "server/README.md") return ["runs"];
  if (path.startsWith("server/")) return path.endsWith(".rs") && !path.split("/").includes("target") ? ["rust"] : [];
  if (path.startsWith("docs/archive/logs/") || path.startsWith("docs/plans/")) return path.endsWith(".md") ? ["roadmap", "runs"] : [];
  if (path.startsWith("docs/adr/")) return path.endsWith(".md") ? ["roadmap"] : [];
  if (path.startsWith("research/atlas/ontology/concepts/")) return ["atlas", "progress"];
  if (path.startsWith("research/findings/")) return path.endsWith(".md") ? ["meanings", "wire", "runs", "activity", "progress"] : [];
  if (path.startsWith("research/runs/")) return path.endsWith(".md") ? ["runs", "progress"] : [];
  if (path.startsWith("research/pending/")) return path.endsWith(".md") ? ["progress"] : [];
  if (path.startsWith("research/progress/")) return /.(json|jsonl)$/.test(path) ? ["progress"] : [];
  if (path === "research/UNNAMED.md") return ["meanings"];
  if (path === "research/atlas/builds.json") return ["builds", "decomp", "runs"];
  if (path === "research/atlas/client-functions.json" || path === "research/atlas/decomp-campaign.json") return ["decomp"];
  if (path === "research/atlas/az-type-registry.json" || path === "research/atlas/javelin-messages.json") return ["wire", "progress"];
  if (path.startsWith("research/derived/decomp/")) return ["decomp"];
  if (path === "research/derived/inbound-requests.json") return ["wire", "decomp"];
  if (/^research\/derived\/[^/]+\.json$/.test(path)) return ["decomp"];
  if (path.startsWith("research/fixtures/wire/")) return ["fixtures", "wire"];
  if (/^research\/docs\/[^/]+\.md$/.test(path)) return ["roadmap", "runs", "decomp"];
  if (path.startsWith(".git/")) {
    const rest = path.slice(5);
    if (rest === "HEAD" || rest === "packed-refs" || rest.startsWith("refs/heads/")) return ["activity", "atlas"];
    if (rest === "index") return ["activity"];
  }
  return [];
}

let pending = new Set<Section | "rust">();
let pendingPaths = new Set<string>();
let timer: ReturnType<typeof setTimeout> | null = null;

function onChange(path: string, kind: string) {
  const sections = sectionsFor(path, kind);
  if (!sections.length) return;
  for (const section of sections) pending.add(section);
  pendingPaths.add(path);
  if (timer) clearTimeout(timer);
  timer = setTimeout(() => {
    const sectionsNow = pending;
    const paths = [...pendingPaths];
    pending = new Set();
    pendingPaths = new Set();
    timer = null;
    rebuild(sectionsNow, paths.length > 3 ? `${paths.length} files` : paths.join(", "));
  }, DEBOUNCE_MS);
}

const watchers: FSWatcher[] = [];

function watchTree(dir: string, recursive: boolean, filter: (name: string) => boolean = () => true) {
  try {
    const watcher = watch(join(ROOT, dir), { recursive }, (kind, name) => {
      if (!name) return;
      const local = String(name).split(sep).join("/");
      if (!filter(local)) return;
      onChange(dir ? `${dir}/${local}` : local, kind);
    });
    watcher.on("error", (error) => log(`watch ${dir || "."}: ${error}`));
    watchers.push(watcher);
  } catch (error) {
    log(`cannot watch ${dir || "."}: ${error}`);
  }
}

// Native, event-driven watches on the folders build.ts reads. Nothing is polled.
watchTree(".azoth/logs", true);
watchTree("research/atlas", true);
watchTree("research/derived", true);
watchTree("research/fixtures/wire", true);
watchTree("research/findings", false);
watchTree("research/runs", false);
watchTree("research/pending", false);
watchTree("research/progress", true);
watchTree("research/docs", false);
watchTree("docs/archive/logs", false);
watchTree("docs/adr", false);
watchTree("docs/plans", false);
watchTree("server", true, (name) => !name.startsWith("target/"));
watchTree("", false, (name) => name === "STATUS.md");
watchTree(".git", false, (name) => name === "HEAD" || name === "index" || name === "packed-refs");
watchTree(".git/refs/heads", true);

// The page itself: a saved edit reloads open tabs.
const siteWatcher = watch(SITE, (_kind, name) => {
  if (name && Object.values(STATIC_FILES).includes(String(name))) {
    setTimeout(() => broadcast("reload", { file: String(name) }), DEBOUNCE_MS);
  }
});
watchers.push(siteWatcher);

// ------------------------------------------------------------------ http

const NO_STORE = { "Cache-Control": "no-store" };

function sendData(name: string, request: Request): Response {
  const file = ledger.files.get(name);
  if (!file) return new Response("Not found", { status: 404 });
  const etag = `"${file.hash}"`;
  if (request.headers.get("if-none-match") === etag) return new Response(null, { status: 304, headers: { ETag: etag } });
  const headers: Record<string, string> = { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-cache", ETag: etag, Vary: "Accept-Encoding" };
  if ((request.headers.get("accept-encoding") || "").includes("gzip")) {
    return new Response(file.gzip, { headers: { ...headers, "Content-Encoding": "gzip" } });
  }
  return new Response(file.text, { headers });
}

async function sendRaw(relativePath: string): Promise<Response> {
  // The page resolves links before asking, so a raw path is plain segments.
  // Refuse anything Windows could reinterpret: "..", drive or stream colons
  // (STATUS.md::$DATA), backslashes, trailing dots or spaces.
  const segments = relativePath.split("/");
  if (relativePath.includes("\\") || relativePath.includes(":") || segments.some((s) => s === "" || s === "." || s === ".." || /[. ]$/.test(s))) {
    return new Response("Forbidden", { status: 403 });
  }
  const target = resolve(ROOT, relativePath);
  const inside = relative(ROOT, target).split(sep).join("/");
  const allowed = RAW_ALLOWED.some((prefix) => inside === prefix || inside.startsWith(prefix));
  if (inside.startsWith("..") || inside !== relativePath) return new Response("Forbidden", { status: 403 });
  if (!allowed || RAW_REFUSED_SUFFIXES.some((s) => inside.toLowerCase().endsWith(s))) return new Response("Not found", { status: 404 });
  const file = Bun.file(target);
  if (!(await file.exists())) return new Response("Not found", { status: 404 });
  const isImage = /\.(png|jpe?g|gif|webp)$/i.test(inside);
  if (isImage) return new Response(file, { headers: { "Content-Type": file.type } });
  if (file.size > RAW_LIMIT) {
    const tail = await file.slice(file.size - RAW_LIMIT).arrayBuffer();
    const note = `[dev-web: ${file.size.toLocaleString("en-US")} bytes, showing the last ${RAW_LIMIT.toLocaleString("en-US")}]\n`;
    return new Response(new Blob([note, tail]), { headers: { "Content-Type": "text/plain; charset=utf-8" } });
  }
  return new Response(file, { headers: { "Content-Type": "text/plain; charset=utf-8" } });
}

function events(): Response {
  let self: ReadableStreamDefaultController<string>;
  let beat: ReturnType<typeof setInterval>;
  const stream = new ReadableStream<string>({
    start(controller) {
      self = controller;
      clients.add(controller);
      controller.enqueue(`retry: 3000\nevent: hello\ndata: ${JSON.stringify({ generatedAt: ledger.manifest.generatedAt })}\n\n`);
      beat = setInterval(() => {
        try {
          controller.enqueue(": beat\n\n");
        } catch {
          clearInterval(beat);
        }
      }, HEARTBEAT_MS);
    },
    cancel() {
      clients.delete(self);
      clearInterval(beat);
    },
  });
  return new Response(stream, { headers: { "Content-Type": "text/event-stream", "Cache-Control": "no-store", Connection: "keep-alive" } });
}

const server = Bun.serve({
  hostname: "127.0.0.1",
  port,
  idleTimeout: 60, // above the heartbeat, so an open event stream is never cut
  async fetch(request) {
    const url = new URL(request.url);
    const path = decodeURIComponent(url.pathname);
    if (request.method === "POST" && path === "/api/regenerate") {
      rebuild(new Set(["runs", "atlas", "meanings", "wire", "decomp", "fixtures", "builds", "roadmap", "activity", "progress", "rust"]), "requested from the page");
      return Response.json({ generatedAt: ledger.manifest.generatedAt }, { headers: NO_STORE });
    }
    if (request.method !== "GET" && request.method !== "HEAD") return new Response("Method not allowed", { status: 405 });
    if (path === "/api/events") return events();
    if (path === "/api/health") return Response.json({ ok: true, clients: clients.size, generatedAt: ledger.manifest.generatedAt }, { headers: NO_STORE });
    if (path === "/data/manifest.json") return Response.json(ledger.manifest, { headers: NO_STORE });
    if (path.startsWith("/data/thumbs/")) {
      const source = thumbSource(path.slice("/data/thumbs/".length));
      return source ? new Response(Bun.file(source), { headers: { "Content-Type": "image/jpeg" } }) : new Response("Not found", { status: 404 });
    }
    if (/^\/data\/[a-z]+\.json$/.test(path)) return sendData(path.slice("/data/".length), request);
    if (path.startsWith("/raw/")) return sendRaw(path.slice("/raw/".length));
    const asset = STATIC_FILES[path];
    if (asset) return new Response(Bun.file(join(SITE, asset)), { headers: { "Cache-Control": "no-cache" } });
    return new Response("Not found", { status: 404 });
  },
});

log(`Everfall dev ledger on http://127.0.0.1:${server.port}/  ready in ${Math.round(performance.now() - started)} ms (Ctrl+C to stop)`);

function log(message: string) {
  const clock = new Date().toLocaleTimeString("en-GB");
  console.log(`[${clock}] ${message}`);
}

process.on("SIGINT", () => {
  for (const watcher of watchers) watcher.close();
  server.stop(true);
  process.exit(0);
});