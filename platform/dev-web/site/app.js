// Everfall dev ledger. Reads site/data/*.json written by build.ts and redraws
// itself when the manifest changes. No framework, no dependencies.

const $ = (selector, root = document) => root.querySelector(selector);
const $$ = (selector, root = document) => [...root.querySelectorAll(selector)];

const ESCAPES = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" };
const esc = (value) => String(value ?? "").replace(/[&<>"']/g, (c) => ESCAPES[c]);
const num = (value) => (value == null ? "\u2014" : Number(value).toLocaleString("en-US"));
const hex = (value) => "0x" + Number(value).toString(16);
const pct = (part, whole) => (whole ? (100 * part) / whole : 0);

function bytes(value) {
  if (value == null) return "\u2014";
  const units = ["B", "KiB", "MiB", "GiB"];
  let size = value;
  let unit = 0;
  while (size >= 1024 && unit < units.length - 1) {
    size /= 1024;
    unit += 1;
  }
  return `${size >= 10 || unit === 0 ? Math.round(size) : size.toFixed(1)} ${units[unit]}`;
}

function ago(iso) {
  if (!iso) return "\u2014";
  const seconds = (Date.now() - new Date(iso).getTime()) / 1000;
  if (seconds < 60) return "just now";
  if (seconds < 3600) return `${Math.round(seconds / 60)} min ago`;
  if (seconds < 86400) return `${Math.round(seconds / 3600)} h ago`;
  return `${Math.round(seconds / 86400)} d ago`;
}

function shortDate(iso) {
  if (!iso) return "\u2014";
  const date = new Date(iso.length === 10 ? iso + "T12:00:00" : iso);
  return date.toLocaleDateString("en-GB", { day: "2-digit", month: "short", year: "numeric" });
}

function clock(iso) {
  return new Date(iso).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit", second: "2-digit" });
}

function duration(seconds) {
  if (seconds == null) return "\u2014";
  if (seconds < 90) return `${Math.round(seconds)} s`;
  if (seconds < 5400) return `${Math.round(seconds / 60)} min`;
  return `${(seconds / 3600).toFixed(1)} h`;
}

const rawHref = (path) => "raw/" + path.split("/").map(encodeURIComponent).join("/");

// ------------------------------------------------------------------ data

const store = { manifest: null, data: {}, hashes: {}, server: false };

async function fetchManifest() {
  const response = await fetch(`data/manifest.json?t=${Date.now()}`, { cache: "no-store" });
  if (!response.ok) throw new Error(`manifest.json: HTTP ${response.status}`);
  return response.json();
}

async function load(name) {
  const entry = store.manifest.files[`${name}.json`];
  if (!entry) throw new Error(`${name}.json is not in the manifest`);
  if (store.data[name] && store.hashes[name] === entry.hash) return store.data[name];
  const response = await fetch(`data/${name}.json?h=${entry.hash}`);
  if (!response.ok) throw new Error(`${name}.json: HTTP ${response.status}`);
  store.data[name] = await response.json();
  store.hashes[name] = entry.hash;
  return store.data[name];
}

// ------------------------------------------------------------------ small renderers

const OUTCOME_LABEL = {
  streaming: "World streaming",
  stalled: "InGame, no stream",
  "no-ingame": "Never InGame",
  unjudged: "No verdict",
  preflight: "Preflight",
};

const outcome = (key) => `<span class="ev o-${esc(key)}"><i class="mark-dot"></i>${esc(OUTCOME_LABEL[key] || key)}</span>`;
const evidence = (word) => (word ? `<span class="ev ev-${esc(word)}"><i class="mark-dot"></i>${esc(word)}</span>` : `<span class="faint">\u2014</span>`);
const kindTag = (kind) => `<span class="tag k-${esc(kind)}">${esc(kind)}</span>`;

function stackedBar(parts) {
  const total = parts.reduce((sum, part) => sum + part.value, 0);
  const spans = parts
    .filter((part) => part.value > 0)
    .map((part) => `<span class="c-${part.color}" style="width:${pct(part.value, total)}%" title="${esc(part.label)}: ${part.value}"></span>`)
    .join("");
  const legend = parts
    .map((part) => `<span><i class="c-${part.color}"></i>${esc(part.label)} <span class="mono">${num(part.value)}</span></span>`)
    .join("");
  return `<div class="bar">${spans}</div><div class="legend">${legend}</div>`;
}

function stepChart(series, { width = 360, height = 120, label = "" } = {}) {
  if (!series || series.length === 0) return `<p class="empty">No history yet.</p>`;
  const points = series.map(([day, value]) => [new Date(day + "T12:00:00").getTime(), value]);
  const xs = points.map((p) => p[0]);
  const ys = points.map((p) => p[1]);
  const [x0, x1] = [Math.min(...xs), Math.max(...xs)];
  const yMax = Math.max(...ys, 1);
  const pad = { l: 4, r: 4, t: 26, b: 18 };
  const sx = (x) => pad.l + (x1 === x0 ? 0.5 : (x - x0) / (x1 - x0)) * (width - pad.l - pad.r);
  const sy = (y) => height - pad.b - (y / yMax) * (height - pad.t - pad.b);
  let path = `M${sx(points[0][0])},${sy(0)} L${sx(points[0][0])},${sy(points[0][1])}`;
  for (let index = 1; index < points.length; index += 1) {
    path += ` H${sx(points[index][0])} V${sy(points[index][1])}`;
  }
  const last = points[points.length - 1];
  const area = `${path} V${sy(0)} Z`;
  return `<svg class="chart" viewBox="0 0 ${width} ${height}" role="img" aria-label="${esc(label)}">
    <line class="axis" x1="${pad.l}" x2="${width - pad.r}" y1="${sy(0)}" y2="${sy(0)}"/>
    <path class="area" d="${area}"/><path class="line" d="${path}"/>
    <circle class="end" cx="${sx(last[0])}" cy="${sy(last[1])}" r="3"/>
    <text class="value" x="${width - pad.r}" y="16" text-anchor="end">${num(last[1])}</text>
    <text x="${pad.l}" y="${height - 4}">${esc(series[0][0])}</text>
    <text x="${width - pad.r}" y="${height - 4}" text-anchor="end">${esc(series[series.length - 1][0])}</text>
  </svg>`;
}

function calendar(commitsByDay, endIso) {
  const counts = new Map(commitsByDay);
  if (counts.size === 0) return `<p class="empty">No commits.</p>`;
  const first = new Date([...counts.keys()].sort()[0] + "T12:00:00");
  const end = new Date(endIso);
  const start = new Date(first);
  start.setDate(start.getDate() - ((start.getDay() + 6) % 7));
  const max = Math.max(...counts.values());
  const cells = [];
  for (const day = new Date(start); day <= end; day.setDate(day.getDate() + 1)) {
    const key = day.toISOString().slice(0, 10);
    const count = counts.get(key) || 0;
    const level = count === 0 ? 0 : Math.min(4, Math.ceil((4 * count) / max));
    const outside = day < first;
    cells.push(`<i class="${outside ? "out" : `l${level}`}" title="${key}: ${count} commit${count === 1 ? "" : "s"}"></i>`);
  }
  return `<div class="calendar">${cells.join("")}</div>`;
}

// Contour lines drawn from a seeded radial noise: an original masthead mark.
function contours(seedText) {
  let seed = [...seedText].reduce((hash, c) => (hash * 31 + c.charCodeAt(0)) >>> 0, 7);
  const random = () => ((seed = (seed * 1664525 + 1013904223) >>> 0) / 4294967296);
  const phases = Array.from({ length: 4 }, () => random() * Math.PI * 2);
  const rings = [];
  for (let ring = 1; ring <= 9; ring += 1) {
    const base = ring * 15;
    const points = [];
    for (let step = 0; step <= 72; step += 1) {
      const angle = (step / 72) * Math.PI * 2;
      const wobble =
        Math.sin(angle * 2 + phases[0]) * 6 + Math.sin(angle * 3 + phases[1]) * 4 + Math.sin(angle * 5 + phases[2] + ring * 0.3) * 2.2;
      const radius = base + wobble * (0.5 + ring / 12);
      points.push(`${(250 + Math.cos(angle) * radius * 1.4).toFixed(1)},${(80 + Math.sin(angle) * radius * 0.8).toFixed(1)}`);
    }
    rings.push(`<polyline points="${points.join(" ")}" fill="none" stroke="currentColor" stroke-width="${ring % 3 === 0 ? 1.1 : 0.6}"/>`);
  }
  return `<svg class="contours" viewBox="0 0 360 150" aria-hidden="true">${rings.join("")}</svg>`;
}

function pageHead(eyebrow, title, lede) {
  return `<header class="page-head">${contours(title)}<div class="eyebrow">${esc(eyebrow)}</div><h1>${esc(title)}</h1>${lede ? `<p>${lede}</p>` : ""}</header>`;
}

// ------------------------------------------------------------------ markdown (the subset the repo uses)

function inline(text, base = "") {
  let html = esc(text);
  html = html.replace(/`([^`]+)`/g, (_, code) => `<code>${code}</code>`);
  html = html.replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>");
  html = html.replace(/(^|[\s(])\*([^*\s][^*]*)\*/g, "$1<em>$2</em>");
  html = html.replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, (_, label, href) => {
    const target = linkTarget(href, base);
    return target ? `<a href="${esc(target)}">${label}</a>` : label;
  });
  return html;
}

// Joins a relative link to the folder of the document it appears in.
// Returns null for a link that climbs above the repository root.
function resolvePath(base, target) {
  const parts = base.split("/").slice(0, -1);
  for (const part of target.split("/")) {
    if (part === "" || part === ".") continue;
    if (part !== "..") parts.push(part);
    else if (parts.length) parts.pop();
    else return null;
  }
  return parts.join("/");
}

// href arrives HTML-escaped from inline(); base is the repository path of the document.
function linkTarget(href, base) {
  const plain = href.replace(/&amp;/g, "&").split("#")[0];
  if (/^https?:/.test(plain)) return plain;
  if (!plain) return null;
  const path = resolvePath(base, plain);
  if (path === null) return null;
  if (path === "research/UNNAMED.md") return "#/meanings";
  if (path === "STATUS.md") return "#/roadmap";
  return rawHref(path);
}

function markdown(source, base = "") {
  const lines = source.replace(/\r/g, "").split("\n");
  const out = [];
  let index = 0;
  while (index < lines.length) {
    const line = lines[index];
    if (line.startsWith("```")) {
      const code = [];
      index += 1;
      while (index < lines.length && !lines[index].startsWith("```")) code.push(lines[index++]);
      index += 1;
      out.push(`<pre><code>${esc(code.join("\n"))}</code></pre>`);
      continue;
    }
    if (/^ {4}\S/.test(line)) {
      const code = [];
      while (index < lines.length && (/^ {4}/.test(lines[index]) || lines[index] === "")) code.push(lines[index++].slice(4));
      out.push(`<pre><code>${esc(code.join("\n").trimEnd())}</code></pre>`);
      continue;
    }
    const heading = line.match(/^(#{1,6})\s+(.*)/);
    if (heading) {
      const level = Math.min(4, heading[1].length);
      out.push(`<h${level}>${inline(heading[2], base)}</h${level}>`);
      index += 1;
      continue;
    }
    if (line.trim().startsWith("|")) {
      const rows = [];
      while (index < lines.length && lines[index].trim().startsWith("|")) rows.push(lines[index++]);
      const cells = rows
        .map((row) => row.trim().replace(/^\||\|$/g, "").split(/(?<!\\)\|/).map((cell) => cell.trim()))
        .filter((row) => !row.every((cell) => /^:?-{2,}:?$/.test(cell) || cell === ""));
      const [head, ...body] = cells;
      out.push(
        `<div class="table-wrap"><table><thead><tr>${head.map((c) => `<th>${inline(c, base)}</th>`).join("")}</tr></thead><tbody>${body
          .map((row) => `<tr>${row.map((c) => `<td>${inline(c, base)}</td>`).join("")}</tr>`)
          .join("")}</tbody></table></div>`,
      );
      continue;
    }
    if (/^\s*([-*]|\d+\.)\s+/.test(line)) {
      const ordered = /^\s*\d+\./.test(line);
      const items = [];
      while (index < lines.length && lines[index].trim() !== "" && !/^#{1,6}\s/.test(lines[index])) {
        const item = lines[index].match(/^\s*([-*]|\d+\.)\s+(.*)/);
        if (item) items.push(item[2]);
        else if (items.length) items[items.length - 1] += " " + lines[index].trim();
        index += 1;
      }
      const tag = ordered ? "ol" : "ul";
      out.push(`<${tag}>${items.map((item) => `<li>${inline(item, base)}</li>`).join("")}</${tag}>`);
      continue;
    }
    if (line.trim() === "") {
      index += 1;
      continue;
    }
    const paragraph = [];
    while (
      index < lines.length &&
      lines[index].trim() !== "" &&
      !/^(#{1,6}\s|```|\s*\||\s*([-*]|\d+\.)\s+)/.test(lines[index])
    ) {
      paragraph.push(lines[index++].trim());
    }
    if (paragraph.length === 0) {
      out.push(`<p>${inline(lines[index++].trim(), base)}</p>`);
      continue;
    }
    out.push(`<p>${inline(paragraph.join(" "), base)}</p>`);
  }
  return out.join("\n");
}

// ------------------------------------------------------------------ ui state shared across redraws

// Filters live here and in the URL (#/runs?q=netd&outcome=stalled), so every
// view state is a deep link and survives a live redraw.
const UI_DEFAULTS = {
  runs: { query: "", outcome: "all" },
  atlas: { query: "", kind: "all", status: "all", confidence: "all" },
  meanings: { query: "" },
  wire: { query: "", only: "known" },
  decomp: { query: "", current: false },
  activity: { query: "", type: "all" },
  progress: { query: "", knowledge: "all", server: "all" },
};
const ui = structuredClone(UI_DEFAULTS);
const PAGE = { wire: 200, decomp: 120, activity: 100 };
const limits = {};
const paramName = (key) => (key === "query" ? "q" : key);

function readParams(key, params) {
  Object.assign(ui[key], UI_DEFAULTS[key]);
  for (const field of Object.keys(ui[key])) {
    const value = params.get(paramName(field));
    if (value == null) continue;
    ui[key][field] = typeof UI_DEFAULTS[key][field] === "boolean" ? value === "true" : value;
  }
}

function writeParams(key) {
  const { route, arg } = currentRoute();
  const params = new URLSearchParams();
  for (const [field, value] of Object.entries(ui[key])) {
    if (value !== UI_DEFAULTS[key][field]) params.set(paramName(field), String(value));
  }
  const query = params.toString();
  history.replaceState(null, "", `#/${route.path}${arg ? "/" + encodeURIComponent(arg) : ""}${query ? "?" + query : ""}`);
}

function changed(key, redraw) {
  limits[key] = PAGE[key];
  writeParams(key);
  redraw();
}

function bindSearch(key, redraw) {
  const input = document.getElementById(`${key}-q`);
  if (!input) return;
  input.value = ui[key].query;
  input.addEventListener("input", () => {
    ui[key].query = input.value;
    changed(key, redraw);
  });
}

function chipRow(group, options, label) {
  return `<div class="chips" data-group="${group}" role="group" aria-label="${esc(label || group)}">${options
    .map(([value, text, count]) => `<button class="chip" type="button" data-value="${esc(value)}">${text}${count != null ? ` <span class="n">${num(count)}</span>` : ""}</button>`)
    .join("")}</div>`;
}

function searchBox(key, placeholder) {
  return `<label class="search-wrap"><span class="sr-only">Search</span>
    <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="7" cy="7" r="4.5"/><path d="M10.5 10.5 14 14"/></svg>
    <input class="search" id="${key}-q" type="search" placeholder="${esc(placeholder)}" autocomplete="off" spellcheck="false" />
    <kbd>/</kbd></label>`;
}

// "Show more" for long lists: rows are drawn a page at a time.
function moreButton(key, shown, total) {
  if (shown >= total) return "";
  return `<div class="more-row"><button class="btn" type="button" data-more="${key}">Show ${num(Math.min(PAGE[key], total - shown))} more</button><span class="faint small">${num(shown)} of ${num(total)} shown</span></div>`;
}

function emptyState(text, key) {
  return `<div class="empty-state"><p>${text}</p>${key ? `<button class="btn" type="button" data-clear="${key}">Clear filters</button>` : ""}</div>`;
}

const matches = (query, ...fields) => {
  const needle = query.trim().toLowerCase();
  if (!needle) return true;
  return needle.split(/\s+/).every((word) => fields.some((field) => String(field ?? "").toLowerCase().includes(word)));
};
// ------------------------------------------------------------------ views

async function viewLedger() {
  const overview = await load("overview");
  const { atlas, wire, decomp, runs, tests, meanings, fixtures, tasks } = overview;
  const status = atlas.by_status;
  const confidence = atlas.by_confidence;
  const fieldEvidence = atlas.field_evidence;
  const nextText = overview.headline.next.split(/\n\s*\n/).slice(0, 2).join("\n\n");
  const latest = runs.latest
    .map(
      (run) => `<tr class="link" data-href="#/runs/${encodeURIComponent(run.id)}">
        <td><div class="id">${esc(run.id)}</div><div class="small muted clip">${esc(run.verdict || "No verdict line in the run log.")}</div></td>
        <td style="white-space:nowrap">${outcome(run.outcome)}</td></tr>`,
    )
    .join("");
  return `<div class="page">
    ${pageHead("i. Ledger", "What we know, and how", `A living register of the private ${esc(overview.client_version || "installed")} client: runs against our server, the meanings we have earned, and the decompilation behind them. Every number below is counted from the repository at generation time.`)}
    <section class="section front">
      <div>
        <div class="milestone">${esc(overview.headline.milestone || "")}</div>
        <h2>${esc(overview.headline.next_title || "Next")}</h2>
        <div class="prose">${markdown(nextText, "STATUS.md")}</div>
        <p class="small"><a href="#/roadmap">Read STATUS.md in full</a></p>
      </div>
      <div class="panel">
        <h3>Evidence ladder of the concept cards</h3>
        <p class="small muted">From bytes the client accepts, to layouts measured, to semantics known. Authoritative is the goal: the server originates the value.</p>
        ${stackedBar([
          { label: "bytes", value: confidence.bytes || 0, color: "slate" },
          { label: "layout", value: confidence.layout || 0, color: "brass" },
          { label: "semantics", value: confidence.semantics || 0, color: "verdigris" },
          { label: "authoritative", value: confidence.authoritative || 0, color: "moss" },
        ])}
        <h3 style="margin-top:20px">Card status</h3>
        ${stackedBar([
          { label: "candidate", value: status.candidate || 0, color: "brass" },
          { label: "verified", value: status.verified || 0, color: "verdigris" },
          { label: "implemented", value: status.implemented || 0, color: "moss" },
          { label: "unknown", value: status.unknown || 0, color: "faint" },
          { label: "retired", value: status.retired || 0, color: "rust" },
        ])}
        <h3 style="margin-top:20px">Fields by evidence</h3>
        ${stackedBar([
          { label: "measured", value: fieldEvidence.measured || 0, color: "verdigris" },
          { label: "partial", value: fieldEvidence.partial || 0, color: "brass" },
          { label: "unknown", value: fieldEvidence.unknown || 0, color: "slate" },
        ])}
      </div>
    </section>
    <section class="section">
      <div class="figures">
        <a class="figure" href="#/atlas"><div class="label">Concept cards</div><div class="value">${num(atlas.cards)}</div>
          <div class="detail">${num(status.verified)} verified, ${num(status.implemented)} implemented, ${num(status.candidate)} candidate</div></a>
        <a class="figure" href="#/atlas"><div class="label">Fields laid out</div><div class="value">${num(atlas.fields)}</div>
          <div class="detail">${num(fieldEvidence.measured)} measured, ${num(fieldEvidence.partial || 0)} partial, ${num(atlas.relations)} relations</div></a>
        <a class="figure" href="#/wire"><div class="label">Wire ids known</div><div class="value">${num(wire.wire_ids)}</div>
          <div class="detail">${num(wire.with_cards)} carded, ${num(wire.in_meanings)} discussed in findings, ${num(wire.inbound_seen)} seen inbound</div></a>
        <a class="figure" href="#/wire"><div class="label">Type names recovered</div><div class="value">${num(wire.registry_names)}</div>
          <div class="detail">${num(wire.in_type_table)} sit in the wire type table, ${num(wire.javelin_named)} Javelin messages</div></a>
        <a class="figure" href="#/meanings"><div class="label">Open unnamed ids</div><div class="value">${num(meanings.unnamed)}</div>
          <div class="detail">${num(meanings.sections)} findings</div></a>
        <a class="figure" href="#/decomp"><div class="label">Client landmarks</div><div class="value">${num(decomp.landmarks)}</div>
          <div class="detail">${num(decomp.current_build)} on the installed build, ${num(decomp.historical)} historical; ${num(decomp.listings)} listings</div></a>
        <a class="figure" href="#/runs"><div class="label">Recorded runs</div><div class="value">${num(runs.total)}</div>
          <div class="detail">${num(runs.outcomes.streaming || 0)} streamed a world, ${num(runs.outcomes.stalled || 0)} stalled at InGame, ${num(runs.outcomes["no-ingame"] || 0)} never InGame</div></a>
        <div class="figure"><div class="label">cargo test, per STATUS.md</div><div class="value">${num(tests.cargo_passed)}</div>
          <div class="detail">${num(tests.cargo_failed)} failed on ${esc(tests.cargo_date || "\u2014")}; ${num(tests.rust_declared.declared)} #[test] in ${num(tests.rust_declared.files)} files</div></div>
        <a class="figure" href="#/fixtures"><div class="label">Wire fixtures</div><div class="value">${num(fixtures.datagrams)}</div>
          <div class="detail">datagrams, ${num(fixtures.bodies)} typed bodies, ${num(fixtures.state_bundles)} state bundles</div></a>
        <a class="figure" href="#/roadmap"><div class="label">Task rows pending</div><div class="value">${num(tasks.pending)}</div>
          <div class="detail">of ${num(tasks.rows)} rows in ${num(tasks.files)} odd/tasks files</div></a>
      </div>
    </section>
    <section class="section">
      <header><h2>How the record grew</h2><p>Dates come from git and from the landmark keys themselves.</p></header>
      <div class="grid-3">
        <div class="panel"><h3>Concept cards</h3><p class="small muted">Cumulative, by the commit that added each card.</p>${stepChart(overview.curves.cards, { label: "Concept cards over time" })}</div>
        <div class="panel"><h3>Client landmarks</h3><p class="small muted">Dated entries in client-functions.json.</p>${stepChart(overview.curves.landmarks, { label: "Landmarks over time" })}</div>
        <div class="panel"><h3>Findings</h3><p class="small muted">Total by the date of each discovery.</p>${stepChart(overview.curves.meanings, { label: "findings over time" })}</div>
      </div>
    </section>
    <section class="section grid-2">
      <div>
        <header style="margin-bottom:12px"><h2>Latest runs</h2></header>
        <table><tbody>${latest}</tbody></table>
        <p class="small"><a href="#/runs">All runs and loose logs</a></p>
      </div>
      <div>
        <header style="margin-bottom:12px"><h2>Commit cadence</h2></header>
        ${calendar(overview.commits_by_day, store.manifest.generatedAt)}
        <p class="small muted">${num(overview.commits_by_day.reduce((sum, [, count]) => sum + count, 0))} commits on ${num(overview.commits_by_day.length)} days. <a href="#/activity">Activity</a></p>
      </div>
    </section>
  </div>`;
}

async function viewRuns(arg) {
  const data = await load("runs");
  if (arg) return viewRun(data, arg);
  const counts = data.runs.reduce((acc, run) => ({ ...acc, [run.outcome]: (acc[run.outcome] || 0) + 1 }), {});
  const groups = new Map();
  for (const log of data.loose_logs) {
    if (!groups.has(log.group)) groups.set(log.group, []);
    groups.get(log.group).push(log);
  }
  const looseHtml = [...groups.entries()]
    .sort((a, b) => b[1].length - a[1].length)
    .map(
      ([group, logs]) => `<details><summary>${esc(group)} <span class="faint mono">${logs.length} file${logs.length === 1 ? "" : "s"}, ${bytes(logs.reduce((s, l) => s + l.size, 0))}</span></summary>
        <table><tbody>${logs
          .sort((a, b) => b.modified.localeCompare(a.modified))
          .map((log) => `<tr><td class="id">${esc(log.name)}</td><td class="num">${bytes(log.size)}</td><td class="muted small">${shortDate(log.modified)} ${clock(log.modified)}</td></tr>`)
          .join("")}</tbody></table></details>`,
    )
    .join("");
  const experiments = data.experiments.length
    ? `<section class="section"><header><h2>A/B replay experiments</h2><p>From .azoth/logs/ab-runs.jsonl.</p></header>
      <div class="table-wrap"><table class="stack"><thead><tr><th>Label</th><th class="num">Slice warnings</th><th class="num">Replay chunks</th><th class="num">Heartbeats</th><th class="num">Resends</th><th class="num">Replies</th><th class="num">Activity stream</th><th>Client markers</th></tr></thead><tbody>
      ${data.experiments
        .map(
          (e) => `<tr><td class="id">${esc(e.label)}</td><td class="num">${num(e.warnings)}</td><td class="num">${num(e.replay_chunks)}</td><td class="num">${num(e.heartbeat)}</td><td class="num">${num(e.resend)}</td><td class="num">${num(e.reply)}</td><td class="num">${num(e.activity_stream)}</td>
          <td class="small muted">${esc(Object.entries(e.markers || {}).map(([k, v]) => `${k} ${v}`).join(", "))}</td></tr>`,
        )
        .join("")}</tbody></table></div></section>`
    : "";
  return `<div class="page">
    ${pageHead("ii. Runs", "Sessions against the client", "Each folder under <code>.azoth/logs/runs/</code> is one measured session. The outcome is read from the launcher's own verdict line, or from the client's Game.log state machine when the verdict is missing.")}
    <div class="filterbar"><div class="filters">
      ${searchBox("runs", "Filter by name, verdict, state, file")}
      <span class="result-count" id="runs-count" aria-live="polite"></span></div>
      ${chipRow("outcome", [
        ["all", "All", data.runs.length],
        ["streaming", outcome("streaming"), counts.streaming || 0],
        ["stalled", outcome("stalled"), counts.stalled || 0],
        ["no-ingame", outcome("no-ingame"), counts["no-ingame"] || 0],
        ["unjudged", outcome("unjudged"), counts.unjudged || 0],
        ["preflight", outcome("preflight"), counts.preflight || 0],
      ], "Outcome")}
    </div>
    <div class="table-wrap"><table class="stack runs-table">
      <thead><tr><th>Date</th><th>Run</th><th>Outcome</th><th>Last client state</th><th class="num">Server time</th><th class="num">Ladder sends</th><th class="num">Slice lines</th><th class="num">Size</th><th class="num">Cited</th></tr></thead>
      <tbody id="runs-body"></tbody>
    </table></div>
    ${experiments}
    <section class="section"><header><h2>Loose logs</h2><p>${num(data.loose_logs.length)} files directly under .azoth/logs/. Listed by name and size only; their contents are never loaded.</p></header>${looseHtml}</section>
  </div>`;
}

function drawRunRows() {
  const data = store.data.runs;
  const state = ui.runs;
  const rows = data.runs.filter(
    (run) =>
      (state.outcome === "all" || run.outcome === state.outcome) &&
      matches(state.query, run.id, run.client?.verdict, run.game?.final_state, run.files.map((f) => f.name).join(" "), run.preflight?.question),
  );
  $("#runs-count").textContent = `${rows.length} of ${data.runs.length}`;
  $("#runs-body").innerHTML =
    rows
      .map(
        (run) => `<tr class="link" data-href="#/runs/${encodeURIComponent(run.id)}">
      <td class="small muted nowrap">${esc(run.date.replace("T", " "))}</td>
      <td class="id primary"><a href="#/runs/${encodeURIComponent(run.id)}">${esc(run.id)}</a></td><td>${outcome(run.outcome)}</td>
      <td class="mono small">${esc(run.game?.final_state || (run.preflight ? "not launched" : "\u2014"))}</td>
      <td class="num">${duration(run.netd?.duration_s)}</td>
      <td class="num">${num(run.netd?.counts?.ladder_sent)}</td>
      <td class="num">${run.game ? num(run.game.slice_warnings) : "\u2014"}</td>
      <td class="num">${bytes(run.total_bytes)}</td>
      <td class="num">${run.cited_in.length || ""}</td></tr>`,
      )
      .join("") || `<tr class="none"><td colspan="9">${emptyState("No run matches these filters.", "runs")}</td></tr>`;
}

function viewRun(data, id) {
  const run = data.runs.find((candidate) => candidate.id === id);
  if (!run) return `<div class="page"><p class="error">No run named ${esc(id)}. It may have been removed since the last generation.</p></div>`;
  const client = run.client || {};
  const netd = run.netd;
  const game = run.game;
  const pre = run.preflight;
  const verdict = client.verdict || pre?.headline || "The launcher wrote no verdict line for this run.";
  const reasons = netd?.reasons || [];
  const maxReason = Math.max(1, ...reasons.map(([, count]) => count));
  const ladder = game?.states?.length
    ? `<ol class="ladder">${game.states
        .map((state) => `<li class="${state === "InGame" ? "ingame" : ""} ${state === game.final_state ? "final" : ""}">${esc(state)}</li>`)
        .join("")}</ol>`
    : "";
  const files = run.files
    .map((file) => `<li><a href="${rawHref(`${run.path}/${file.name}`)}" target="_blank" rel="noopener">${esc(file.name)}</a><span>${bytes(file.size)}</span></li>`)
    .join("");
  const counts = netd
    ? Object.entries(netd.counts)
        .sort((a, b) => b[1] - a[1])
        .map(([key, value]) => `<dt>${esc(key.replace(/_/g, " "))}</dt><dd class="mono">${num(value)}${netd.bytes_out[key] ? ` <span class="faint">(${bytes(netd.bytes_out[key])})</span>` : ""}</dd>`)
        .join("")
    : "";
  return `<div class="page">
    <div class="crumbs"><a href="#/runs">Runs</a> / ${esc(run.id)}</div>
    ${pageHead(`${run.kind === "preflight" ? "Preflight" : "Run"} \u00b7 ${run.date.replace("T", " ")}`, run.id, `<code>${esc(run.path)}</code> \u00b7 ${run.files.length} files, ${bytes(run.total_bytes)} \u00b7 last write ${ago(run.modified)}`)}
    <div class="detail-grid">
      <div>
        <blockquote class="quote o-${esc(run.outcome)}">${outcome(run.outcome)}<br />${esc(verdict)}</blockquote>
        ${
          pre
            ? `<section class="section"><h2>Preflight</h2>
          ${pre.question ? `<p class="lede">${esc(pre.question)}</p>` : ""}
          <ul class="prose">${(pre.notes || []).map((note) => `<li>${inline(note)}</li>`).join("")}</ul>
          ${pre.tests ? `<p>${evidence(pre.tests.failed ? "pending" : "measured")} <span class="mono">${num(pre.tests.passed)} passed, ${num(pre.tests.failed)} failed</span> in tests.txt</p>` : ""}
          ${pre.install_checks ? `<h3>Install checks</h3><ul class="prose small">${pre.install_checks.map((line) => `<li class="mono">${esc(line)}</li>`).join("")}</ul>` : ""}
          ${pre.netd_build ? `<h3>Server build under test</h3><dl class="facts"><dt>sha256</dt><dd class="hash">${esc(pre.netd_build.sha256)}</dd><dt>profile</dt><dd>${esc(pre.netd_build.profile)}</dd><dt>revision</dt><dd class="mono">${esc(pre.netd_build.revision)} (${esc(pre.netd_build.local_state)}, ${num(pre.netd_build.local_changes)} local changes)</dd></dl>` : ""}
          </section>`
            : ""
        }
        ${
          game
            ? `<section class="section"><h2>Client state machine</h2>
          <p class="small muted">GameConnection states in the order Game.log first reached them. ${num(game.slice_warnings)} <code>[WARNING] Slice:</code> lines, ${num(game.error_lines)} error lines, ${num(game.lines)} lines from ${esc(game.first || "\u2014")} to ${esc(game.last || "\u2014")}.</p>
          ${ladder}</section>`
            : ""
        }
        ${
          netd
            ? `<section class="section"><h2>Server, everfall-netd</h2>
          <p class="small mono muted">${esc(netd.banner)}</p>
          ${netd.ladder ? `<p class="small">${esc(netd.ladder)}</p>` : ""}
          <div class="grid-2">
            <dl class="facts"><dt>window</dt><dd class="mono">${esc(netd.first || "")} \u2192 ${esc((netd.last || "").slice(11))}</dd><dt>duration</dt><dd class="mono">${duration(netd.duration_s)}</dd><dt>log lines</dt><dd class="mono">${num(netd.lines)}</dd>${counts}</dl>
            <div><h3>What the server did with inbound records</h3>${reasons
              .map(([label, count]) => `<div class="reason"><span>${esc(label)}</span><div class="bar"><span class="c-${label.startsWith("answered") ? "verdigris" : "slate"}" style="width:${pct(count, maxReason)}%"></span></div><span class="mono num">${num(count)}</span></div>`)
              .join("") || `<p class="empty">No record decisions logged.</p>`}</div>
          </div></section>`
            : ""
        }
        ${
          client.steps?.length
            ? `<section class="section"><h2>Launcher steps</h2><ol class="prose small">${client.steps.map((step) => `<li>${esc(step)}</li>`).join("")}</ol></section>`
            : ""
        }
        ${run.thumbs ? `<section class="section"><h2>Screens</h2><div class="thumbs">${run.thumbs.map((src) => `<img src="${esc(src)}" alt="Screenshot from ${esc(run.id)}" loading="lazy" />`).join("")}</div>${(run.ocr || []).map((o) => `<p class="small muted">OCR of ${esc(o.file)}: <span class="mono">${esc(o.text.replace(/\s+/g, " "))}</span></p>`).join("")}</section>` : ""}
        ${run.probe ? `<section class="section"><h2>Probe</h2><p class="mono small">${esc(run.probe.last)}</p><p class="small muted">${num(run.probe.lines)} lines in probe.log</p></section>` : ""}
        <section class="section"><h2>Files</h2><ul class="files">${files}</ul><p class="small faint">Links open through serve.ts; logs over 2 MiB show their last 2 MiB.</p></section>
      </div>
      <aside><div class="panel">
        <h3>Client</h3>
        <dl class="facts">
          <dt>build</dt><dd class="hash">${esc((client.build_sha256 || "\u2014").slice(0, 16))}</dd>
          <dt>window</dt><dd class="mono">${esc(client.window || "\u2014")}</dd>
          <dt>login</dt><dd>${client.login_attempt ? `attempt ${client.login_attempt}` : "\u2014"}</dd>
          <dt>patches</dt><dd class="mono small">${(client.patches || []).map(esc).join("<br/>") || "\u2014"}</dd>
          <dt>patched sites</dt><dd class="mono">${num(client.patched_sites)}</dd>
        </dl>
        <h3 style="margin-top:20px">Cited in</h3>
        ${run.cited_in.map((cite) => `<div class="cite"><a class="where" href="${rawHref(cite.file)}" target="_blank" rel="noopener">${esc(cite.file)}:${cite.line}</a>${inline(cite.text, cite.file)}</div>`).join("") || `<p class="empty small">No document names this run yet.</p>`}
      </div></aside>
    </div>
  </div>`;
}

async function viewAtlas(arg) {
  const atlas = await load("atlas");
  if (arg) return viewCard(atlas, arg);
  const stats = atlas.stats;
  const option = (counter) => Object.entries(counter).sort((a, b) => b[1] - a[1]);
  return `<div class="page">
    ${pageHead("iii. Atlas", "The concept cards", `One card per thing the server must mean: messages, codecs, flows, endpoints. Read from <code>research/atlas/ontology/concepts/</code>; ${num(stats.cards)} cards, ${num(stats.fields)} fields.`)}
    <div class="filterbar">
      <div class="filters">${searchBox("atlas", "Search uid, name, alias, wire id, field")}<span class="result-count" id="atlas-count" aria-live="polite"></span></div>
      ${chipRow("kind", [["all", "Every kind"], ...option(stats.by_kind).map(([k, n]) => [k, esc(k), n])], "Kind")}
      <div class="chip-pair">
      ${chipRow("status", [["all", "Any status"], ...option(stats.by_status).map(([k, n]) => [k, evidence(k), n])], "Status")}
      ${chipRow("confidence", [["all", "Any confidence"], ...option(stats.by_confidence).map(([k, n]) => [k, evidence(k), n])], "Confidence")}
      </div>
    </div>
    <div class="cards" id="atlas-cards"></div>
  </div>`;
}

function drawCards() {
  const state = ui.atlas;
  const cards = store.data.atlas.cards.filter(
    (card) =>
      (state.kind === "all" || card.kind === state.kind) &&
      (state.status === "all" || card.status === state.status) &&
      (state.confidence === "all" || card.confidence === state.confidence) &&
      matches(state.query, card.uid, card.name, card.aliases.join(" "), card.wire.id, card.summary, card.fields.map((f) => f.name).join(" ")),
  );
  $("#atlas-count").textContent = `${cards.length} of ${store.data.atlas.cards.length}`;
  $("#atlas-cards").innerHTML =
    cards
      .map((card) => {
        const measured = card.fields.filter((f) => f.evidence === "measured").length;
        return `<a class="card" href="#/atlas/${encodeURIComponent(card.uid)}">
        <div class="uid">${esc(card.uid)}</div>
        <div class="name">${esc(card.name)}</div>
        <div class="summary">${esc(card.summary)}</div>
        <div class="meta">${kindTag(card.kind)}${card.wire.id ? `<span class="mono small">${esc(card.wire.id)} ${esc(card.wire.direction || "")}</span>` : ""}
          ${evidence(card.status)}${evidence(card.confidence)}
          ${card.fields.length ? `<span class="small faint">${measured}/${card.fields.length} fields measured</span>` : ""}</div></a>`;
      })
      .join("") || emptyState("No card matches these filters.", "atlas");
}

function viewCard(atlas, uid) {
  const card = atlas.cards.find((candidate) => candidate.uid === uid);
  if (!card) return `<div class="page"><p class="error">No card ${esc(uid)}.</p></div>`;
  const known = new Set(atlas.cards.map((c) => c.uid));
  const incoming = atlas.cards.filter((other) => other.relations.some((r) => r.to === uid));
  const relationLink = (target) => (known.has(target) ? `<a href="#/atlas/${encodeURIComponent(target)}" class="mono">${esc(target)}</a>` : `<span class="mono faint">${esc(target)}</span>`);
  return `<div class="page">
    <div class="crumbs"><a href="#/atlas">Atlas</a> / ${esc(card.kind)}</div>
    ${pageHead(card.uid, card.name, esc(card.summary))}
    <div class="detail-grid">
      <div>
        ${card.purpose ? `<section class="section"><h2>Purpose</h2><p class="lede">${inline(card.purpose)}</p></section>` : ""}
        <section class="section"><h2>Fields</h2>${
          card.fields.length
            ? `<div class="table-wrap"><table><thead><tr><th>Field</th><th>Type</th><th>Evidence</th><th>Note</th></tr></thead><tbody>${card.fields
                .map((f) => `<tr><td class="id">${esc(f.name)}<div class="faint small">${esc(f.where || "")} ${esc(f.meaning || "")}</div></td><td class="mono small">${esc(f.type || "")}</td><td>${evidence(f.evidence)}</td><td class="small">${inline(f.note || "")}</td></tr>`)
                .join("")}</tbody></table></div>`
            : `<p class="empty">This card names no fields.</p>`
        }</section>
        <section class="section"><h2>Evidence</h2>${
          card.evidence.map((e) => `<div class="cite"><span class="where">${esc(e.type)}</span>${inline(e.ref)}</div>`).join("") || `<p class="empty">No evidence entries.</p>`
        }</section>
      </div>
      <aside><div class="panel">
        <dl class="facts">
          <dt>kind</dt><dd>${kindTag(card.kind)}</dd>
          <dt>status</dt><dd>${evidence(card.status)}</dd>
          <dt>confidence</dt><dd>${evidence(card.confidence)}</dd>
          <dt>authority</dt><dd>${esc(card.authority || "\u2014")}</dd>
          <dt>wire</dt><dd class="mono">${esc(card.wire.id || "\u2014")} ${esc(card.wire.direction || "")} ${esc(card.wire.transport || "")}</dd>
          <dt>build</dt><dd class="hash">${esc(card.build || "\u2014")}</dd>
          <dt>owner</dt><dd class="mono small">${esc([card.owners?.crate, card.owners?.module].filter(Boolean).join("::") || "\u2014")}</dd>
          <dt>added</dt><dd>${card.added ? shortDate(card.added) : "uncommitted"}</dd>
          <dt>file</dt><dd><a class="mono small" href="${rawHref(card.file)}" target="_blank" rel="noopener">${esc(card.file.split("/").pop())}</a></dd>
        </dl>
        ${card.aliases.length ? `<h3 style="margin-top:16px">Aliases</h3><p class="small mono">${card.aliases.map(esc).join("<br/>")}</p>` : ""}
        <h3 style="margin-top:16px">Relations</h3>
        ${card.relations.map((r) => `<div class="small"><span class="faint">${esc(r.op)}</span> ${relationLink(r.to)}</div>`).join("") || `<p class="small faint">None outgoing.</p>`}
        ${incoming.length ? `<h3 style="margin-top:16px">Referenced by</h3>${incoming.map((other) => `<div class="small">${relationLink(other.uid)}</div>`).join("")}` : ""}
        <p class="small" style="margin-top:16px"><a href="#/graph/${encodeURIComponent(card.uid)}">Show in the graph</a></p>
      </div></aside>
    </div>
  </div>`;
}

async function viewMeanings(arg) {
  const meanings = await load("meanings");
  const selected = Number.isFinite(Number(arg)) && arg !== "" ? Number(arg) : 0;
  return `<div class="page">
    ${pageHead("iv. Findings", "What was discovered, and when", `${num(meanings.sections.length)} findings, newest first. Evidence words are counted per finding; search runs over the full text.`)}
    ${
      meanings.unnamed.length
        ? `<section class="section"><header><h2>Still unnamed, with ids</h2><p>Every byte we cannot name has an id. Naming a field removes it from this list.</p></header>
      <div class="table-wrap"><table class="stack"><thead><tr><th>Id</th><th>Evidence</th><th>What is still unnamed</th></tr></thead><tbody>${meanings.unnamed
        .map((row) => `<tr><td class="id">${esc(row.id)}</td><td class="small" style="min-width:160px">${inline(row.evidence)}</td><td class="small"><span class="clip">${inline(row.what, meanings.file)}</span></td></tr>`)
        .join("")}</tbody></table></div></section>`
        : ""
    }
    <div class="filterbar"><div class="filters">${searchBox("meanings", "Search the full text: a wire id, a field, an address")}<span class="result-count" id="meanings-count" aria-live="polite"></span></div>
      <label class="toc-select"><span class="small muted">Finding</span><select id="meanings-select"></select></label></div>
    <div class="reader">
      <nav class="toc" id="meanings-toc" aria-label="Findings"></nav>
      <article id="meanings-body" data-selected="${selected}"></article>
    </div>
  </div>`;
}

function evDots(words) {
  const scale = (value) => Math.min(14, 2 + value * 2);
  const colors = { measured: "var(--verdigris)", partial: "var(--brass)", candidate: "var(--slate)", unknown: "var(--rust)" };
  return `<span class="evdots" title="${esc(Object.entries(words).map(([k, v]) => `${k} ${v}`).join(", "))}">${Object.entries(colors)
    .map(([key, color]) => (words[key] ? `<i style="height:${scale(words[key])}px;background:${color}"></i>` : ""))
    .join("")}</span>`;
}

const UNESCAPES = { "&amp;": "&", "&lt;": "<", "&gt;": ">", "&quot;": '"', "&#39;": "'" };
const unescapeHtml = (text) => text.replace(/&(amp|lt|gt|quot|#39);/g, (entity) => UNESCAPES[entity]);

// Marks every case-insensitive hit of needle in plain text, escaping each piece,
// so a query like "&a" never lands inside an entity.
function highlight(text, needle) {
  const lower = text.toLowerCase();
  let html = "";
  let from = 0;
  for (let hit = lower.indexOf(needle); hit !== -1; hit = lower.indexOf(needle, from)) {
    html += `${esc(text.slice(from, hit))}<mark>${esc(text.slice(hit, hit + needle.length))}</mark>`;
    from = hit + needle.length;
  }
  return html + esc(text.slice(from));
}

function drawMeanings() {
  const meanings = store.data.meanings;
  const body = $("#meanings-body");
  const selected = Number(body.dataset.selected) || 0;
  const query = ui.meanings.query.trim().toLowerCase();
  let shown = 0;
  $("#meanings-toc").innerHTML = meanings.sections
    .map((section, index) => {
      const hits = query ? (section.title + "\n" + section.body).toLowerCase().split(query).length - 1 : 0;
      if (query && hits === 0) return "";
      shown += 1;
      return `<a class="l${Math.max(2, section.level)}" href="#/meanings/${index}${query ? "?q=" + encodeURIComponent(ui.meanings.query) : ""}" aria-current="${index === selected}"><span>${esc(section.title)}</span>${query ? `<span class="hits">${hits}</span>` : evDots(section.words)}</a>`;
    })
    .join("");
  $("#meanings-count").textContent = query ? `${shown} findings match` : `${meanings.sections.length} findings`;
  const select = $("#meanings-select");
  const search = location.hash.includes("?") ? "?" + location.hash.split("?")[1] : "";
  select.innerHTML = meanings.sections
    .map((s, index) => [s, index])
    .filter(([s, index]) => !query || index === selected || (s.title + "\n" + s.body).toLowerCase().includes(query))
    .map(([s, index]) => `<option value="${index}" ${index === selected ? "selected" : ""}>${"\u2003".repeat(Math.max(0, s.level - 2))}${esc(s.title.replace(/`/g, ""))}</option>`)
    .join("");
  select.onchange = () => (location.hash = `#/meanings/${select.value}${search}`);
  const section = meanings.sections[selected] || meanings.sections[0];
  let html = markdown(section.body, section.file);
  if (query.length > 1) {
    html = html.replace(/>([^<]+)</g, (_, text) => `>${highlight(unescapeHtml(text), query)}<`);
  }
  body.innerHTML = `<div class="crumbs"><a href="${rawHref(section.file)}">${esc(section.file)}</a> \u00b7 ${esc(section.status)} \u00b7 ${num(section.lines)} lines ${section.wires.length ? `\u00b7 wires ${section.wires.map((w) => `<a class="mono" href="#/wire?q=${esc(w)}&amp;only=all">${esc(w)}</a>`).join(" ")}` : ""}</div>
    <h2 class="reader-title">${inline(section.title)}</h2>
    <div class="prose">${html || `<p class="empty">This heading only groups the sections under it.</p>`}</div>`;
}

async function viewWire() {
  const wire = await load("wire");
  const s = wire.stats;
  return `<div class="page">
    ${pageHead("v. Wire", "Every wire id we can name", `Joined from the type registry (${num(s.registry_names)} names), the Javelin message table, concept cards, typed fixtures, the inbound corpus and the text of the findings.`)}
    <section class="section">
      <header><h2>Coverage</h2><p>One cell per wire id, coloured by the best knowledge we hold.</p></header>
      <div class="coverage" id="wire-coverage"></div>
      <div class="legend"><span><i class="c-verdigris"></i>concept card</span><span><i class="c-brass"></i>discussed in a finding</span><span><i class="c-slate"></i>fixture or inbound capture</span><span><i class="c-faint"></i>in the type table only</span><span><i style="background:var(--rule)"></i>registry name only</span></div>
    </section>
    <div class="filterbar">
      <div class="filters">${searchBox("wire", "0x65c, RegistrationResponse, Objectives")}<span class="result-count" id="wire-count" aria-live="polite"></span></div>
      ${chipRow("only", [["known", "Known beyond the registry"], ["cards", "With a card"], ["inbound", "Seen inbound"], ["all", "Everything"]], "Show")}
    </div>
    <div class="table-wrap"><table class="stack"><thead><tr><th>Wire</th><th>Name</th><th>Family</th><th>Dir</th><th>Card</th><th>Sources</th></tr></thead><tbody id="wire-body"></tbody></table></div><div id="wire-more"></div>
  </div>`;
}

const wireLevel = (row) =>
  row.cards ? "card" : row.sources.includes("meanings") ? "meanings" : row.fixtures || row.inbound_count ? "fixture" : row.in_type_table ? "table" : "name";

function drawWire() {
  const rows = store.data.wire.rows;
  const state = ui.wire;
  const coverage = $("#wire-coverage");
  if (!coverage.childElementCount) {
    coverage.innerHTML = rows.map((row) => `<i class="lv-${wireLevel(row)}" data-hex="${hex(row.id)}" title="${hex(row.id)} ${esc(row.name || "")}"></i>`).join("");
    coverage.addEventListener("click", (event) => {
      const cell = event.target.closest("[data-hex]");
      if (!cell) return;
      location.hash = `#/wire?q=${cell.dataset.hex}&only=all`;
    });
  }
  const filtered = rows.filter((row) => {
    if (state.only === "known" && !(row.cards || row.fixtures || row.inbound_count || row.sources.includes("meanings") || row.sources.includes("javelin"))) return false;
    if (state.only === "cards" && !row.cards) return false;
    if (state.only === "inbound" && !row.inbound_count) return false;
    const exact = /^0x[0-9a-f]+$/i.test(state.query.trim());
    if (exact) return hex(row.id) === state.query.trim().toLowerCase();
    return matches(state.query, hex(row.id), row.name, row.family, row.cards?.map((c) => c.uid).join(" "));
  });
  const limited = filtered.slice(0, limits.wire);
  const all = ["registry", "javelin", "card", "meanings", "fixture", "inbound"];
  $("#wire-count").textContent = `${filtered.length} of ${rows.length}`;
  $("#wire-more").innerHTML = moreButton("wire", limited.length, filtered.length);
  $("#wire-body").innerHTML =
    limited
      .map(
        (row) => `<tr><td class="id">${hex(row.id)}</td><td class="small" style="overflow-wrap:anywhere">${esc(row.name || "")}</td><td class="small muted">${esc(row.family || "")}</td>
      <td class="mono small">${esc(row.direction || "")}${row.inbound_count ? ` <span class="faint">\u00d7${num(row.inbound_count)}</span>` : ""}</td>
      <td>${(row.cards || []).map((c) => `<a class="small mono" href="#/atlas/${encodeURIComponent(c.uid)}">${esc(c.uid)}</a> ${evidence(c.status)}`).join("<br/>")}</td>
      <td><span class="src">${all.map((s) => `<b class="${row.sources.includes(s) ? "on" : ""}">${s}</b>`).join("")}</span></td></tr>`,
      )
      .join("") || `<tr class="none"><td colspan="6">${emptyState("No wire id matches these filters.", "wire")}</td></tr>`;
}

async function viewGraph(arg) {
  await load("atlas");
  return `<div class="page">
    ${pageHead("vi. Graph", "How the cards hold each other", "Relations declared in the concept cards. Node size follows the number of fields; colour follows the kind. Drag to pan, scroll or use the buttons to zoom, select a node to read it.")}
    <div class="legend" style="margin-bottom:12px"><span><i style="background:var(--verdigris)"></i>message</span><span><i style="background:var(--brass)"></i>codec</span><span><i style="background:var(--slate)"></i>flow</span><span><i style="background:var(--rust)"></i>endpoint</span><span><i style="background:var(--moss)"></i>command, system</span><span><i style="border:1px dashed var(--faint)"></i>named but no card</span></div>
    <div class="graph-wrap"><svg id="graph" data-focus="${esc(arg || "")}" role="img" aria-label="Relations between concept cards"></svg>
      <div class="graph-tools" role="group" aria-label="Zoom"><button class="btn icon" type="button" data-zoom="in" aria-label="Zoom in">+</button><button class="btn icon" type="button" data-zoom="out" aria-label="Zoom out">−</button><button class="btn" type="button" data-zoom="reset">Fit</button></div>
      <div class="graph-info" id="graph-info" aria-live="polite"></div></div>
  </div>`;
}

const KIND_COLOR = { message: "var(--verdigris)", codec: "var(--brass)", flow: "var(--slate)", endpoint: "var(--rust)", command: "var(--moss)", system: "var(--moss)" };

function layoutGraph(cards) {
  const nodes = new Map();
  cards.forEach((card, index) => {
    const angle = (index / cards.length) * Math.PI * 2;
    nodes.set(card.uid, { id: card.uid, card, x: Math.cos(angle) * 300, y: Math.sin(angle) * 300, vx: 0, vy: 0 });
  });
  const edges = [];
  for (const card of cards) {
    for (const relation of card.relations) {
      if (!relation.to) continue;
      if (!nodes.has(relation.to)) nodes.set(relation.to, { id: relation.to, ghost: true, x: Math.random() * 400 - 200, y: Math.random() * 400 - 200, vx: 0, vy: 0 });
      edges.push({ from: card.uid, to: relation.to, op: relation.op });
    }
  }
  const list = [...nodes.values()];
  for (let step = 0; step < 360; step += 1) {
    const cooling = 1 - step / 360;
    for (let i = 0; i < list.length; i += 1) {
      for (let j = i + 1; j < list.length; j += 1) {
        const a = list[i];
        const b = list[j];
        let dx = a.x - b.x;
        let dy = a.y - b.y;
        const distance2 = Math.max(dx * dx + dy * dy, 25);
        const force = 2600 / distance2;
        const distance = Math.sqrt(distance2);
        dx /= distance;
        dy /= distance;
        a.vx += dx * force; a.vy += dy * force;
        b.vx -= dx * force; b.vy -= dy * force;
      }
    }
    for (const edge of edges) {
      const a = nodes.get(edge.from);
      const b = nodes.get(edge.to);
      const dx = b.x - a.x;
      const dy = b.y - a.y;
      const distance = Math.sqrt(dx * dx + dy * dy) || 1;
      const pull = (distance - 70) * 0.02;
      a.vx += (dx / distance) * pull; a.vy += (dy / distance) * pull;
      b.vx -= (dx / distance) * pull; b.vy -= (dy / distance) * pull;
    }
    for (const node of list) {
      node.vx -= node.x * 0.004;
      node.vy -= node.y * 0.004;
      node.x += Math.max(-20, Math.min(20, node.vx)) * cooling;
      node.y += Math.max(-20, Math.min(20, node.vy)) * cooling;
      node.vx *= 0.6;
      node.vy *= 0.6;
    }
  }
  return { nodes, edges, list };
}

function drawGraph() {
  const svg = $("#graph");
  const cards = store.data.atlas.cards;
  const { nodes, edges, list } = layoutGraph(cards);
  const degree = new Map();
  for (const edge of edges) {
    degree.set(edge.from, (degree.get(edge.from) || 0) + 1);
    degree.set(edge.to, (degree.get(edge.to) || 0) + 1);
  }
  const xs = list.map((n) => n.x);
  const ys = list.map((n) => n.y);
  const fit = { x: Math.min(...xs) - 80, y: Math.min(...ys) - 40, w: Math.max(...xs) - Math.min(...xs) + 160, h: Math.max(...ys) - Math.min(...ys) + 80 };
  let view = { ...fit };
  const setView = () => svg.setAttribute("viewBox", `${view.x} ${view.y} ${view.w} ${view.h}`);
  setView();
  const radius = (node) => (node.ghost ? 4 : 4 + Math.sqrt(node.card.fields.length) * 1.6);
  svg.innerHTML = `<g>${edges
    .map((edge, index) => {
      const a = nodes.get(edge.from);
      const b = nodes.get(edge.to);
      return `<line data-edge="${index}" x1="${a.x.toFixed(1)}" y1="${a.y.toFixed(1)}" x2="${b.x.toFixed(1)}" y2="${b.y.toFixed(1)}"><title>${esc(edge.from)} ${esc(edge.op)} ${esc(edge.to)}</title></line>`;
    })
    .join("")}</g><g>${list
    .map(
      (node) => `<circle data-node="${esc(node.id)}" class="${node.ghost ? "ghost" : ""}" cx="${node.x.toFixed(1)}" cy="${node.y.toFixed(1)}" r="${radius(node).toFixed(1)}" fill="${node.ghost ? "none" : KIND_COLOR[node.card.kind] || "var(--ink-2)"}"><title>${esc(node.id)}</title></circle>`,
    )
    .join("")}</g><g>${list
    .filter((node) => (degree.get(node.id) || 0) >= 3)
    .map((node) => `<text data-label="${esc(node.id)}" x="${(node.x + radius(node) + 3).toFixed(1)}" y="${(node.y + 3).toFixed(1)}">${esc(node.id.replace(/^(msg|codec|flow|endpoint|cmd|sys)\./, ""))}</text>`)
    .join("")}</g>`;

  const info = $("#graph-info");
  const focus = (id) => {
    for (const line of $$("line", svg)) {
      const edge = edges[Number(line.dataset.edge)];
      line.classList.toggle("hot", edge.from === id || edge.to === id);
    }
    for (const text of $$("text", svg)) text.classList.toggle("hot", text.dataset.label === id);
    const node = nodes.get(id);
    if (!node) {
      info.innerHTML = "";
      return;
    }
    const outgoing = edges.filter((e) => e.from === id).map((e) => `${esc(e.op)} <span class="mono">${esc(e.to)}</span>`);
    const incoming = edges.filter((e) => e.to === id).map((e) => `<span class="mono">${esc(e.from)}</span> ${esc(e.op)}`);
    info.innerHTML = node.ghost
      ? `<div class="mono">${esc(id)}</div><p class="small muted">Named by a relation; there is no card for it yet.</p>${incoming.join("<br/>")}`
      : `<div class="mono small muted">${esc(id)}</div><div style="font:16px var(--serif);color:var(--ink)">${esc(node.card.name)}</div>
         <div class="legend" style="margin:6px 0">${kindTag(node.card.kind)} ${evidence(node.card.status)} ${evidence(node.card.confidence)}</div>
         <div class="small">${[...outgoing, ...incoming].slice(0, 8).join("<br/>")}</div>
         <p class="small"><a href="#/atlas/${encodeURIComponent(id)}">Open the card</a></p>`;
  };
  svg.addEventListener("click", (event) => {
    const circle = event.target.closest("[data-node]");
    focus(circle ? circle.dataset.node : "");
  });
  if (svg.dataset.focus) focus(svg.dataset.focus);

  let drag = null;
  svg.addEventListener("pointerdown", (event) => {
    if (event.target.closest("[data-node]")) return;
    drag = { x: event.clientX, y: event.clientY, view: { ...view } };
    svg.setPointerCapture(event.pointerId);
  });
  svg.addEventListener("pointermove", (event) => {
    if (!drag) return;
    const scale = view.w / svg.clientWidth;
    view = { ...drag.view, x: drag.view.x - (event.clientX - drag.x) * scale, y: drag.view.y - (event.clientY - drag.y) * scale };
    setView();
  });
  svg.addEventListener("pointerup", () => (drag = null));
  svg.addEventListener("pointercancel", () => (drag = null));
  const zoom = (factor, px = view.x + view.w / 2, py = view.y + view.h / 2) => {
    view = { x: px - (px - view.x) * factor, y: py - (py - view.y) * factor, w: view.w * factor, h: view.h * factor };
    setView();
  };
  svg.addEventListener(
    "wheel",
    (event) => {
      event.preventDefault();
      const rect = svg.getBoundingClientRect();
      zoom(event.deltaY > 0 ? 1.12 : 1 / 1.12, view.x + ((event.clientX - rect.left) / rect.width) * view.w, view.y + ((event.clientY - rect.top) / rect.height) * view.h);
    },
    { passive: false },
  );
  for (const button of $("[data-zoom]")) {
    button.addEventListener("click", () => {
      if (button.dataset.zoom === "reset") {
        view = { ...fit };
        setView();
      } else zoom(button.dataset.zoom === "in" ? 1 / 1.4 : 1.4);
    });
  }
}

async function viewDecomp() {
  const decomp = await load("decomp");
  const s = decomp.stats;
  const phases = decomp.phases
    .map(
      (phase, index) => `<div class="phase"><div class="n">${index + 1}. ${esc(phase.name)}</div><div class="t">${esc(phase.title)}</div>
      <ul>${phase.targets.slice(0, 8).map((t) => `<li title="${esc(t.note || "")}">${esc(t.symbol || t.va)}</li>`).join("") || `<li class="faint">no targets yet</li>`}${phase.targets.length > 8 ? `<li class="faint">${phase.targets.length - 8} more</li>` : ""}</ul></div>`,
    )
    .join("");
  const corpora = decomp.corpora
    .sort((a, b) => b.entries - a.entries)
    .map((c) => `<tr><td class="id"><a href="${rawHref(c.file)}" target="_blank" rel="noopener">${esc(c.file.split("/").pop())}</a></td><td class="num">${num(c.entries)}</td><td class="mono small muted">${esc(c.key)}</td><td class="num">${bytes(c.size)}</td></tr>`)
    .join("");
  const listings = decomp.listings
    .sort((a, b) => b.modified.localeCompare(a.modified))
    .map((l) => `<li><a href="${rawHref(`research/derived/decomp/${l.name}`)}" target="_blank" rel="noopener">${esc(l.name)}</a><span>${l.span ? `${num(l.span)} B code \u00b7 ` : ""}${bytes(l.size)}</span></li>`)
    .join("");
  return `<div class="page">
    ${pageHead("vii. Decompilation", "Landmarks in NewWorld.exe", `Named addresses from <code>research/atlas/client-functions.json</code>. Only entries measured on the installed build (<span class="mono">${esc(decomp.installed_build)}</span>) have addresses valid for it; the rest are kept as history from earlier builds${decomp.previous_version ? `, mostly ${esc(decomp.previous_version)}` : ""}.`)}
    <section class="section"><div class="figures">
      <div class="figure"><div class="label">Landmarks</div><div class="value">${num(s.landmarks)}</div><div class="detail">named functions, tables and sites</div></div>
      <div class="figure"><div class="label">On the installed build</div><div class="value">${num(s.current_build)}</div><div class="detail">${pct(s.current_build, s.landmarks).toFixed(0)}% re-measured on ${esc(decomp.installed_version || "the installed build")}</div></div>
      <div class="figure"><div class="label">Historical</div><div class="value">${num(s.historical)}</div><div class="detail">addresses from an earlier build</div></div>
      <div class="figure"><div class="label">Decompiled listings</div><div class="value">${num(s.listings)}</div><div class="detail">${bytes(s.listing_bytes)} under research/derived/decomp</div></div>
      <div class="figure"><div class="label">Campaign targets</div><div class="value">${num(s.targets)}</div><div class="detail">across ${num(s.phases)} phases of the player flow</div></div>
    </div></section>
    <section class="section"><header><h2>Campaign, in player order</h2><p>From decomp-campaign.json. A phase is complete when its contract is in the atlas, not when this list is long.</p></header><div class="phases">${phases}</div></section>
    <section class="section">
      <header><h2>Landmark register</h2></header>
      <div class="filterbar"><div class="filters">${searchBox("decomp", "Symbol, address, wire id, words in the note")}<span class="result-count" id="decomp-count" aria-live="polite"></span></div>
        ${chipRow("current", [["false", "All builds"], ["true", "Installed build only"]], "Build")}</div>
      <div class="table-wrap"><table class="stack landmarks"><colgroup><col class="c-symbol"/><col class="c-va"/><col class="c-build"/><col class="c-date"/><col/></colgroup><thead><tr><th>Symbol</th><th>Address</th><th>Build</th><th>Dated</th><th>What it is</th></tr></thead><tbody id="decomp-body"></tbody></table></div><div id="decomp-more"></div>
    </section>
    <section class="section grid-2">
      <div><h2>Derived corpora</h2><p class="small muted">Static extractions under research/derived/, by entry count.</p><table class="stack"><thead><tr><th>File</th><th class="num">Entries</th><th>Key</th><th class="num">Size</th></tr></thead><tbody>${corpora}</tbody></table></div>
      <div><h2>Decompiled listings</h2><p class="small muted">Newest first. Local only: the folder is ignored by git.</p><ul class="files" style="columns:1">${listings || `<li class="empty">None on this machine.</li>`}</ul></div>
    </section>
    <section class="section"><h2>Method documents</h2><div class="grid-3">${decomp.docs
      .map((d) => `<div class="panel"><h3><a href="${rawHref(d.file)}" target="_blank" rel="noopener">${esc(d.title)}</a></h3><ul class="small muted" style="padding-left:18px;margin:0">${d.headings.slice(0, 10).map((h) => `<li>${esc(h)}</li>`).join("")}</ul></div>`)
      .join("")}</div></section>
  </div>`;
}

function drawDecomp() {
  const state = ui.decomp;
  const rows = store.data.decomp.landmarks.filter((l) => (!state.current || l.current) && matches(state.query, l.symbol, l.va, l.what, l.found_by));
  const shown = rows.slice(0, limits.decomp);
  $("#decomp-count").textContent = `${rows.length} of ${store.data.decomp.landmarks.length}`;
  $("#decomp-more").innerHTML = moreButton("decomp", shown.length, rows.length);
  $("#decomp-body").innerHTML =
    shown
      .map(
        (l) => `<tr><td class="id primary wrap">${esc(l.symbol)}</td><td class="mono small">${esc(l.va || "")}</td>
      <td>${l.current ? evidence("measured") : `<span class="mono small faint">${esc(l.build)}</span>`}</td><td class="small muted nowrap">${esc(l.date || "")}</td>
      <td class="small"><details><summary class="clip">${esc(l.what.slice(0, 220))}</summary><p>${esc(l.what)}</p><p class="faint">${esc(l.found_by)}</p></details></td></tr>`,
      )
      .join("") || `<tr class="none"><td colspan="5">${emptyState("No landmark matches these filters.", "decomp")}</td></tr>`;
}

function trackPlot(track) {
  if (track.length < 2) return `<p class="empty">No decoded frames.</p>`;
  const xs = track.map((p) => p[0]);
  const ys = track.map((p) => p[1]);
  const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  const span = Math.max(x1 - x0, y1 - y0) || 1;
  const size = 300;
  const sx = (x) => 20 + ((x - x0) / span) * (size - 40);
  const sy = (y) => size - 20 - ((y - y0) / span) * (size - 40);
  return `<svg class="chart" viewBox="0 0 ${size} ${size}" role="img" aria-label="Decoded player track">
    <rect x="0.5" y="0.5" width="${size - 1}" height="${size - 1}" fill="none" class="axis"/>
    ${track.map((p) => `<circle cx="${sx(p[0]).toFixed(1)}" cy="${sy(p[1]).toFixed(1)}" r="2.2" fill="var(--verdigris)" opacity="0.7"/>`).join("")}
    <text x="8" y="${size - 6}">x ${x0.toFixed(1)}\u2026${x1.toFixed(1)}</text>
    <text x="8" y="14">y ${y0.toFixed(1)}\u2026${y1.toFixed(1)}</text>
  </svg>`;
}

function histogram(values, { width = 420, height = 140 } = {}) {
  const clean = values.filter((v) => typeof v === "number");
  if (!clean.length) return `<p class="empty">No values.</p>`;
  const bins = 16;
  const [lo, hi] = [Math.min(...clean), Math.max(...clean)];
  const step = (hi - lo) / bins || 1;
  const counts = Array(bins).fill(0);
  for (const value of clean) counts[Math.min(bins - 1, Math.floor((value - lo) / step))] += 1;
  const max = Math.max(...counts);
  const barWidth = (width - 8) / bins;
  return `<svg class="chart" viewBox="0 0 ${width} ${height}">
    ${counts.map((count, i) => `<rect x="${4 + i * barWidth}" y="${height - 18 - (count / max) * (height - 30)}" width="${barWidth - 3}" height="${(count / max) * (height - 30)}" fill="var(--brass)" opacity="0.75"><title>${Math.round(lo + i * step)}\u2013${Math.round(lo + (i + 1) * step)} B: ${count}</title></rect>`).join("")}
    <line class="axis" x1="4" x2="${width - 4}" y1="${height - 18}" y2="${height - 18}"/>
    <text x="4" y="${height - 4}">${num(lo)} B</text><text x="${width - 4}" y="${height - 4}" text-anchor="end">${num(hi)} B</text>
  </svg>`;
}

async function viewFixtures() {
  const f = await load("fixtures");
  const maxChannel = Math.max(1, ...f.records_by_channel.map(([, n]) => n));
  return `<div class="page">
    ${pageHead("viii. Fixtures", "Bytes we keep to test against", `Committed wire fixtures from <code>research/fixtures/wire/</code>, captured on build <span class="mono">${esc(f.build)}</span>. They test codecs; they are never replayed to the client by the Rust server.`)}
    <section class="section"><div class="figures">
      <div class="figure"><div class="label">Datagrams</div><div class="value">${num(f.datagrams)}</div><div class="detail">wire-fixtures.json</div></div>
      <div class="figure"><div class="label">Typed bodies</div><div class="value">${num(f.bodies.length)}</div><div class="detail">wire-bodies.json</div></div>
      <div class="figure"><div class="label">State bundles</div><div class="value">${num(f.state_bundles.count)}</div><div class="detail">from ${num(f.state_bundles.distinct_sources)} captured records</div></div>
      <div class="figure"><div class="label">Input frames</div><div class="value">${num(f.channel1.count)}</div><div class="detail">channel 1, decoded yaw, pitch, x, y</div></div>
      <div class="figure"><div class="label">Hex fragments</div><div class="value">${num(f.hex_files.length)}</div><div class="detail">${bytes(f.hex_files.reduce((s, h) => s + h.bytes, 0))} of payload</div></div>
    </div></section>
    <section class="section grid-3">
      <div class="panel"><h3>Records by channel</h3><p class="small muted">Read from each datagram's shape; datagrams carrying ${f.records_per_datagram.map(([n, c]) => `${n} record${n === 1 ? "" : "s"}: ${c}`).join(", ")}.</p>${f.records_by_channel
        .map(([channel, count]) => `<div class="reason" style="grid-template-columns:90px minmax(0,1fr) 50px"><span class="mono small">channel ${esc(channel)}</span><div class="bar"><span class="c-slate" style="width:${pct(count, maxChannel)}%"></span></div><span class="mono num">${num(count)}</span></div>`)
        .join("")}<h3 style="margin-top:20px">Record lengths</h3>${histogram(f.record_lengths)}</div>
      <div class="panel"><h3>State bundle lengths</h3>${histogram(f.state_bundles.lengths)}</div>
      <div class="panel"><h3>Input track, channel 1</h3><p class="small muted">World x and y of each committed frame, as decoded. Frames are samples, not a continuous path.</p>${trackPlot(f.channel1.track)}</div>
    </section>
    <section class="section"><header><h2>Typed bodies</h2></header><div class="table-wrap"><table class="stack"><thead><tr><th>Wire</th><th>Name</th><th>Ch</th><th class="num">Header</th><th class="num">Payload</th><th>First bytes</th><th>Source</th></tr></thead><tbody>${f.bodies
      .map((b) => `<tr><td class="id"><a href="#/wire?q=${hex(b.wire_id)}&amp;only=all">${hex(b.wire_id)}</a></td><td class="small" style="overflow-wrap:anywhere">${esc(b.name)}</td><td class="mono small">${esc(b.channel ?? "")}</td><td class="num">${num(b.header_len)}</td><td class="num">${num(b.payload_len)}</td><td class="mono small faint">${esc(b.head.replace(/(..)/g, "$1 ").trim())}</td><td class="small muted">${esc(b.source)}</td></tr>`)
      .join("")}</tbody></table></div></section>
    <section class="section"><h2>Hex fragments</h2><ul class="files">${f.hex_files.map((h) => `<li><a href="${rawHref(`research/fixtures/wire/${h.name}`)}" target="_blank" rel="noopener">${esc(h.name)}</a><span>${num(h.bytes)} B</span></li>`).join("")}</ul></section>
  </div>`;
}

// Nested objects become dotted keys, so narrow columns never nest a second grid.
function flattenFacts(object, prefix = "") {
  return Object.entries(object).flatMap(([key, value]) =>
    value && typeof value === "object" && !Array.isArray(value) ? flattenFacts(value, `${prefix}${key}.`) : [[`${prefix}${key}`, value]],
  );
}

function factList(object) {
  if (!object || typeof object !== "object") return `<p>${inline(String(object ?? ""))}</p>`;
  return `<dl class="facts">${flattenFacts(object)
    .map(([key, value]) => `<dt>${esc(key.replace(/_/g, " "))}</dt><dd>${/^[0-9a-f]{64}$/.test(String(value)) ? `<span class="hash">${esc(value)}</span>` : inline(String(value ?? ""))}</dd>`)
    .join("")}</dl>`;
}

async function viewBuilds() {
  const builds = await load("builds");
  const roles = Object.entries(builds.roles)
    .map(([role, info]) => `<div class="panel"><div class="eyebrow" style="font:italic 13px var(--serif);color:var(--brass)">${esc(role.replace("_", " "))}</div>
      <div style="font:22px var(--serif);color:var(--ink);margin:4px 0 8px">${esc(info.file_version || info.product_version || "")}</div>
      <p class="hash">${esc(info.sha256 || "")}</p>${factList(Object.fromEntries(Object.entries(info).filter(([k]) => !["sha256", "file_version"].includes(k))))}</div>`)
    .join("");
  return `<div class="page">
    ${pageHead("ix. Builds", "Which client, exactly", `From <code>research/atlas/builds.json</code>. ${esc(builds.comment)}`)}
    <section class="section grid-3">${roles}</section>
    ${builds.sessions.length ? `<section class="section"><h2>Recorded sessions</h2><div class="grid-3">${builds.sessions.map((s) => `<div class="panel">${factList(s)}</div>`).join("")}</div></section>` : ""}
    <section class="section"><h2>Notes kept with the builds</h2>${Object.entries(builds.notes)
      .map(([key, value]) => `<details><summary>${esc(key.replace(/_/g, " "))}</summary><div style="padding:12px 0">${factList(value)}</div></details>`)
      .join("")}</section>
  </div>`;
}

async function viewRoadmap() {
  const roadmap = await load("roadmap");
  const tasks = roadmap.tasks
    .map((task) => {
      const pending = task.tasks.filter((row) => /pending/i.test(row.evidence)).length;
      return `<div class="panel"><h3><a href="${rawHref(task.file)}" target="_blank" rel="noopener">${esc(task.title)}</a></h3>
      <p class="small muted">${num(task.specs)} specs, ${num(task.tasks.length)} task rows (${num(pending)} pending), ${num(task.log_entries)} log entries, written ${ago(task.modified)}</p>
      ${task.tasks.length ? `<details><summary>Task rows</summary><table class="stack"><tbody>${task.tasks.map((row) => `<tr><td class="id">${esc(row.id)}</td><td class="small">${inline(row.what, task.file)}</td><td class="small" style="min-width:110px">${/pending/i.test(row.evidence) ? evidence("pending") : inline(row.evidence)}</td></tr>`).join("")}</tbody></table></details>` : ""}
      ${task.recent_log.length ? `<details open><summary>Latest log entries</summary>${task.recent_log.map((entry) => `<div class="cite"><span class="where">${esc(entry.id)}</span>${inline(entry.text, task.file)}</div>`).join("")}</details>` : ""}
      </div>`;
    })
    .join("");
  return `<div class="page">
    ${pageHead("x. Roadmap", "Where the work stands", `STATUS.md as written ${ago(roadmap.status.modified)}, the odd/tasks feature logs, decision records and plans.`)}
    <div class="detail-grid">
      <article class="prose">${markdown(roadmap.status.markdown, roadmap.status.file)}</article>
      <aside><div class="panel">
        <h3>Decision records</h3>${roadmap.adrs.map((adr) => `<div class="cite"><a href="${rawHref(adr.file)}" target="_blank" rel="noopener">${esc(adr.title)}</a><span class="where" style="display:inline;margin-left:6px">${esc(adr.status || "")}</span></div>`).join("")}
        <h3 style="margin-top:20px">Plans</h3>${roadmap.plans.map((plan) => `<div class="cite"><a href="${rawHref(plan.file)}" target="_blank" rel="noopener">${esc(plan.title)}</a><div class="small faint">${plan.headings.slice(0, 4).map(esc).join(" \u00b7 ")}</div></div>`).join("")}
        <h3 style="margin-top:20px">Research documents</h3>${roadmap.research_docs.map((doc) => `<div class="cite"><a href="${rawHref(doc.file)}" target="_blank" rel="noopener">${esc(doc.title)}</a> <span class="faint small">${ago(doc.modified)}</span></div>`).join("")}
      </div></aside>
    </div>
    <section class="section" style="margin-top:48px"><header><h2>Feature logs</h2><p>Parsed from odd/tasks/*.md.</p></header><div class="grid-2">${tasks}</div></section>
  </div>`;
}

async function viewActivity() {
  const activity = await load("activity");
  const types = activity.commits.reduce((acc, c) => ({ ...acc, [c.type]: (acc[c.type] || 0) + 1 }), {});
  const scopes = activity.commits.flatMap((c) => c.scopes).reduce((acc, s) => ({ ...acc, [s]: (acc[s] || 0) + 1 }), {});
  const topScopes = Object.entries(scopes).sort((a, b) => b[1] - a[1]).slice(0, 14);
  const maxScope = Math.max(1, ...topScopes.map(([, n]) => n));
  const weeks = new Map();
  for (const commit of activity.commits) {
    const day = new Date(commit.date);
    day.setDate(day.getDate() - ((day.getDay() + 6) % 7));
    const key = day.toISOString().slice(0, 10);
    weeks.set(key, (weeks.get(key) || 0) + 1);
  }
  const weekList = [...weeks.entries()].sort();
  const maxWeek = Math.max(1, ...weekList.map(([, n]) => n));
  const barWidth = 900 / Math.max(weekList.length, 1);
  return `<div class="page">
    ${pageHead("xi. Activity", "The repository, week by week", `Branch <span class="mono">${esc(activity.branch)}</span> at <span class="mono">${esc(activity.head)}</span>; ${num(activity.dirty.modified)} modified and ${num(activity.dirty.untracked)} untracked paths in the working tree.`)}
    <section class="section"><h2>Commits per week</h2>
      <svg class="chart" viewBox="0 0 900 150">${weekList
        .map(([week, count], i) => `<rect x="${i * barWidth + 1}" y="${130 - (count / maxWeek) * 110}" width="${Math.max(2, barWidth - 3)}" height="${(count / maxWeek) * 110}" fill="var(--verdigris)" opacity="0.8"><title>Week of ${week}: ${count}</title></rect>`)
        .join("")}<line class="axis" x1="0" x2="900" y1="130" y2="130"/><text x="0" y="146">${esc(weekList[0]?.[0] || "")}</text><text x="900" y="146" text-anchor="end">${esc(weekList[weekList.length - 1]?.[0] || "")}</text></svg>
    </section>
    <section class="section grid-2">
      <div class="panel"><h3>By type</h3>${stackedBar(Object.entries(types).sort((a, b) => b[1] - a[1]).map(([type, value], i) => ({ label: type, value, color: ["verdigris", "brass", "slate", "moss", "rust", "faint"][Math.min(i, 5)] })))}</div>
      <div class="panel"><h3>Most touched scopes</h3>${topScopes.map(([scope, count]) => `<div class="reason" style="grid-template-columns:120px minmax(0,1fr) 40px"><span class="mono small">${esc(scope)}</span><div class="bar"><span class="c-brass" style="width:${pct(count, maxScope)}%"></span></div><span class="mono num">${count}</span></div>`).join("")}</div>
    </section>
    <section class="section">
      <header><h2>Commit log</h2></header>
      <div class="filterbar"><div class="filters">${searchBox("activity", "Search subjects, scopes, hashes")}<span class="result-count" id="activity-count" aria-live="polite"></span></div>
      ${chipRow("type", [["all", "All"], ...Object.entries(types).sort((a, b) => b[1] - a[1]).map(([t, n]) => [t, esc(t), n])], "Type")}</div>
      <table class="stack commits"><thead><tr><th>Commit</th><th>Date</th><th>Type</th><th>Scope</th><th>Subject</th></tr></thead><tbody id="activity-body"></tbody></table><div id="activity-more"></div>
    </section>
  </div>`;
}

function drawActivity() {
  const state = ui.activity;
  const commits = store.data.activity.commits.filter((c) => (state.type === "all" || c.type === state.type) && matches(state.query, c.subject, c.scopes.join(" "), c.hash));
  $("#activity-count").textContent = `${commits.length} of ${store.data.activity.commits.length}`;
  $("#activity-more").innerHTML = moreButton("activity", Math.min(commits.length, limits.activity), commits.length);
  $("#activity-body").innerHTML = commits
    .slice(0, limits.activity)
    .map((c) => `<tr><td class="id">${esc(c.hash)}</td><td class="small muted nowrap">${shortDate(c.date)}</td><td><span class="tag">${esc(c.type)}</span></td><td class="mono small faint">${esc(c.scopes.join(", "))}</td><td>${inline(c.subject)}</td></tr>`)
    .join("");
}

// ------------------------------------------------------------------ progress

const PROGRESS_KNOWLEDGE = ["none", "identified", "decoded", "understood"];
const PROGRESS_SERVER = ["none", "partial", "implemented", "verified"];
const PROGRESS_COLORS = {
  knowledge: { none: "slate", identified: "brass", decoded: "verdigris", understood: "moss" },
  server: { none: "faint", partial: "brass", implemented: "verdigris", verified: "moss" },
};

function progressPercent(part, whole) {
  const perMille = whole ? Math.floor((part * 1000 + Math.floor(whole / 2)) / whole) : 0;
  return `${Math.floor(perMille / 10)}.${perMille % 10}%`;
}

function progressParts(caps, field, states, colors) {
  return states.map((state) => ({
    label: state,
    value: caps.filter((cap) => cap[field] === state).length,
    color: colors[state],
  }));
}

function progressState(label, state) {
  return `<span class="ev ev-${esc(state)}"><i class="mark-dot"></i>${esc(label)} ${esc(state)}</span>`;
}

async function viewProgress() {
  const data = await load("progress");
  const t = data.totals;
  const caps = data.systems.flatMap((system) => system.capabilities);
  const knowledgeParts = progressParts(caps, "knowledge", PROGRESS_KNOWLEDGE, PROGRESS_COLORS.knowledge);
  const serverParts = progressParts(caps, "server", PROGRESS_SERVER, PROGRESS_COLORS.server);
  const percentageLine = (entries) =>
    entries.map(({ state, count }) => `<span class="nowrap">${esc(state)} <span class="mono">${num(count)}</span> (${progressPercent(count, t.capabilities)})</span>`).join(" \u00b7 ");
  const timeline = data.timeline
    .map((item) => {
      if (item.kind === "finding") {
        return `<div class="cite">
          <div class="small muted">${shortDate(item.date)} \u00b7 <span class="tag">finding</span> <span class="tag">${esc(item.status || "current")}</span></div>
          <div><a href="${esc(item.target)}">${esc(item.title)}</a></div>
        </div>`;
      }
      const photos = item.photos
        .map((photo) =>
          photo.exists
            ? `<div><img class="progress-photo" src="${rawHref(photo.path)}" alt="${esc(photo.caption || photo.file)}" loading="lazy" /><div class="small muted">${esc(photo.caption)}</div></div>`
            : `<div class="small muted">${esc(photo.caption || photo.file)} \u2014 photo not on this machine</div>`,
        )
        .join("");
      return `<div class="cite">
        <div class="small muted">${shortDate(item.date)} \u00b7 <span class="tag">run</span> <span class="ev ev-${esc(item.result)}"><i class="mark-dot"></i>${esc(item.result)}</span></div>
        <div><a href="${esc(item.target)}">${esc(item.title)}</a> <span class="mono small faint">${esc(item.id)}</span></div>
        ${photos ? `<div class="progress-photos">${photos}</div>` : ""}
      </div>`;
    })
    .join("");
  const list = (items, render) => items.length ? items.map(render).join("") : `<p class="empty">Nothing here.</p>`;
  const historyBlock =
    data.history.length === 0
      ? `<p class="empty">No history recorded yet.</p>`
      : data.history.length === 1
        ? `<div class="panel"><h3>One snapshot so far</h3><p class="small muted">Only ${shortDate(data.history[0].date)} has been recorded, so no trend is drawn yet. A chart needs at least two days.</p>
          <p class="small">${num(data.history[0].knowledge.understood || 0)} of ${num(data.history[0].capabilities)} capabilities understood, ${num(data.history[0].server.verified || 0)} verified, ${num(data.history[0].systems)} systems listed.</p></div>`
        : `<div class="panel"><h3>Capabilities understood</h3><p class="small muted">From research/progress/history.jsonl.</p>${stepChart(data.history.map((h) => [h.date, h.knowledge.understood || 0]), { label: "Capabilities understood over time" })}</div>
           <div class="panel"><h3>Capabilities verified on the server</h3>${stepChart(data.history.map((h) => [h.date, h.server.verified || 0]), { label: "Capabilities verified over time" })}</div>`;
  return `<div class="page">
    ${pageHead("xii. Progress", "How far the game is understood and served", `Counted from the progress records in <code>research/progress/</code>: ${num(t.systems)} systems, ${num(t.capabilities)} capabilities, ${num(t.findings)} findings and ${num(t.runs)} runs.`)}
    <p class="small muted">Percentages cover what is listed, and the list keeps growing: adding capabilities lowers the percentage because the map gets bigger. ${num(t.reviewed)} of ${num(t.capabilities)} capabilities checked by a person; the rest are drafts. Python-only (lab) capabilities: ${num(t.lab_only)}, shown apart and never counted as the server.</p>
    <section class="section grid-2">
      <div class="panel">
        <h3>What we understand</h3>
        <p class="small muted">Can we name, read and explain it? Total: ${num(t.capabilities)} capabilities.</p>
        ${stackedBar(knowledgeParts)}
        <p class="small muted">${percentageLine(t.knowledge)}</p>
      </div>
      <div class="panel">
        <h3>What the server does</h3>
        <p class="small muted">What the Rust server really serves. Total: ${num(t.capabilities)} capabilities.</p>
        ${stackedBar(serverParts)}
        <p class="small muted">${percentageLine(t.server)}</p>
      </div>
    </section>

    <section class="section">
      <header><h2>Systems</h2><p>Each system lists what the game does. Open a system to see its capabilities, what is missing, its evidence and its pending items.</p></header>
      <div class="filterbar">
        <div class="filters">${searchBox("progress", "Search systems, capabilities, missing, evidence")}<span class="result-count" id="progress-count" aria-live="polite"></span></div>
        ${chipRow("knowledge", [["all", "Any knowledge", t.capabilities], ...t.knowledge.map((s) => [s.state, esc(s.state), s.count])], "Knowledge")}
        ${chipRow("server", [["all", "Any server", t.capabilities], ...t.server.map((s) => [s.state, esc(s.state), s.count])], "Server")}
      </div>
      <div id="progress-systems"></div>
    </section>

    <section class="section">
      <header><h2>To classify</h2><p>What still needs a place in the dictionary, from the same records.</p></header>
      <div class="grid-2">
        <div class="panel"><h3>Components without a system <span class="faint mono">${num(data.classify.components.length)}</span></h3>
          ${list(data.classify.components, (name) => `<span class="tag" style="margin:2px 2px 2px 0">${esc(name)}</span>`)}</div>
        <div class="panel"><h3>Systems without a component <span class="faint mono">${num(data.classify.systems.length)}</span></h3>
          ${list(data.classify.systems, (id) => `<span class="tag" style="margin:2px 2px 2px 0">${esc(id)}</span>`)}</div>
        <div class="panel"><h3>Cards no capability cites <span class="faint mono">${num(data.classify.cards.length)}</span></h3>
          <details><summary>Show ${num(data.classify.cards.length)} cards</summary><div>${list(data.classify.cards, (uid) => `<a class="mono small" href="#/atlas/${encodeURIComponent(uid)}" style="margin-right:8px;display:inline-block">${esc(uid)}</a>`)}</div></details></div>
        <div class="panel"><h3>Capabilities nobody has checked <span class="faint mono">${num(data.classify.drafts.length)}</span></h3>
          <details><summary>Show ${num(data.classify.drafts.length)} drafts</summary><div>${list(data.classify.drafts, (name) => `<span class="mono small" style="margin-right:8px;display:inline-block">${esc(name)}</span>`)}</div></details></div>
      </div>
    </section>

    <section class="section">
      <header><h2>Over time</h2><p>Progress snapshots from history.jsonl, then findings and runs by date, newest first.</p></header>
      <div class="grid-2">${historyBlock}</div>
      <h3 style="margin-top:24px">Timeline</h3>
      <div class="progress-timeline">${timeline || `<p class="empty">No findings or runs yet.</p>`}</div>
    </section>
  </div>`;
}

function drawProgress() {
  const data = store.data.progress;
  const state = ui.progress;
  const filtering = state.knowledge !== "all" || state.server !== "all";
  let shownSystems = 0;
  let shownCaps = 0;
  const html = data.systems
    .map((system) => {
      const active = (cap) =>
        (state.knowledge === "all" || cap.knowledge === state.knowledge) && (state.server === "all" || cap.server === state.server);
      const caps = system.capabilities.filter(active);
      if (filtering && !caps.length) return "";
      const systemHit = matches(state.query, system.title, system.why, system.id);
      const capHit = (cap) => matches(state.query, cap.title, cap.missing, cap.id, cap.evidence.map((e) => e.label).join(" "));
      const visible = !state.query || systemHit ? caps : caps.filter(capHit);
      if (!state.query && !caps.length && system.capabilities.length) return "";
      if (state.query && !systemHit && !visible.length) return "";
      shownSystems += 1;
      shownCaps += visible.length;
      const capHtml = visible
        .map(
          (cap) => `<div class="cite progress-cap">
            <div><strong>${esc(cap.title)}</strong> ${cap.lab ? '<span class="tag">lab only</span>' : ""} ${cap.reviewed ? "" : '<span class="tag">draft</span>'}</div>
            <div class="small">${progressState("knowledge", cap.knowledge)} ${progressState("server", cap.server)}</div>
            <div class="small muted">Missing: ${esc(cap.missing || "\u2014")}</div>
            <div class="small">Evidence: ${
              cap.evidence.length
                ? cap.evidence
                    .map((e) => `<a href="${esc(e.target)}"${e.kind === "file" ? ' target="_blank" rel="noopener"' : ""}>${esc(e.kind)}: ${esc(e.label)}</a>`)
                    .join(" \u00b7 ")
                : '<span class="faint">none</span>'
            }</div>
          </div>`,
        )
        .join("");
      const pendingHtml = system.pending.length
        ? `<div class="small progress-pending"><strong>Pending items:</strong> ${system.pending
            .map((item) => `<span class="ev ev-${esc(item.state)}"><i class="mark-dot"></i>${esc(item.state)}</span> <a href="${rawHref(item.file)}" target="_blank" rel="noopener">${esc(item.title)}</a> <span class="faint">(${esc(item.priority)})</span>`)
            .join("<br/>")}</div>`
        : "";
      return `<article class="panel progress-system" id="system-${esc(system.id)}">
        <h3>${esc(system.title)} <span class="mono small faint">${esc(system.id)}</span></h3>
        <p class="small muted">${esc(system.why)}</p>
        <div class="grid-2 progress-bars">
          <div><div class="small muted">What we understand</div>${stackedBar(progressParts(system.capabilities, "knowledge", PROGRESS_KNOWLEDGE, PROGRESS_COLORS.knowledge))}</div>
          <div><div class="small muted">What the server does</div>${stackedBar(progressParts(system.capabilities, "server", PROGRESS_SERVER, PROGRESS_COLORS.server))}</div>
        </div>
        <details${state.query || filtering ? " open" : ""}><summary>${num(system.capabilities.length)} capabilities${visible.length !== system.capabilities.length ? ` \u00b7 ${num(visible.length)} match` : ""}</summary>
          ${capHtml || '<p class="empty">No capability matches these filters.</p>'}
        </details>
        ${pendingHtml}
      </article>`;
    })
    .join("");
  const target = $("#progress-count");
  if (target) target.textContent = `${num(shownSystems)} of ${num(data.systems.length)} systems, ${num(shownCaps)} capabilities`;
  const body = $("#progress-systems");
  if (body) body.innerHTML = html || emptyState("No system matches these filters.", "progress");
}

// ------------------------------------------------------------------ routing

const ROUTES = [
  { path: "", label: "Ledger", render: viewLedger, uses: ["overview"] },
  { path: "runs", label: "Runs", key: "runs", render: viewRuns, uses: ["runs"], after: (arg) => !arg && wire("runs", drawRunRows) },
  { path: "atlas", label: "Atlas", key: "atlas", render: viewAtlas, uses: ["atlas"], after: (arg) => !arg && wire("atlas", drawCards) },
  { path: "meanings", label: "Findings", key: "meanings", render: viewMeanings, uses: ["meanings"], after: () => wire("meanings", drawMeanings) },
  { path: "wire", label: "Wire", key: "wire", render: viewWire, uses: ["wire"], after: () => wire("wire", drawWire) },
  { path: "graph", label: "Graph", render: viewGraph, uses: ["atlas"], after: () => drawGraph() },
  { path: "decomp", label: "Decompilation", key: "decomp", render: viewDecomp, uses: ["decomp"], after: () => wire("decomp", drawDecomp) },
  { path: "fixtures", label: "Fixtures", render: viewFixtures, uses: ["fixtures"] },
  { path: "builds", label: "Builds", render: viewBuilds, uses: ["builds"] },
  { path: "roadmap", label: "Roadmap", render: viewRoadmap, uses: ["roadmap"] },
  { path: "activity", label: "Activity", key: "activity", render: viewActivity, uses: ["activity"], after: () => wire("activity", drawActivity) },
  { path: "progress", label: "Progress", key: "progress", render: viewProgress, uses: ["progress"], after: () => wire("progress", drawProgress) },
];
const NUMERALS = ["i", "ii", "iii", "iv", "v", "vi", "vii", "viii", "ix", "x", "xi", "xii"];

// Binds a view's search box and chip rows to its ui state, then draws.
function wire(key, drawRows) {
  const state = ui[key];
  const draw = () => {
    drawRows();
    labelTables($("#view"));
  };
  limits[key] ??= PAGE[key];
  bindSearch(key, draw);
  for (const group of $$("[data-group]")) {
    const field = group.dataset.group;
    if (!(field in state)) continue;
    const chips = $$("[data-value]", group);
    const sync = () => chips.forEach((chip) => chip.setAttribute("aria-pressed", String(chip.dataset.value === String(state[field]))));
    sync();
    for (const chip of chips) {
      chip.addEventListener("click", () => {
        state[field] = typeof UI_DEFAULTS[key][field] === "boolean" ? chip.dataset.value === "true" : chip.dataset.value;
        sync();
        changed(key, draw);
      });
    }
  }
  const view = $("#view");
  view.addEventListener("click", (event) => {
    const more = event.target.closest(`[data-more="${key}"]`);
    if (more) {
      limits[key] += PAGE[key];
      draw();
    }
    const clear = event.target.closest(`[data-clear="${key}"]`);
    if (clear) {
      Object.assign(state, UI_DEFAULTS[key]);
      writeParams(key);
      render({ keepScroll: true });
    }
  });
  draw();
}

function currentRoute() {
  const hash = location.hash.replace(/^#\/?/, "");
  const [pathPart, query = ""] = hash.split("?");
  const [head, ...rest] = pathPart.split("/");
  const route = ROUTES.find((candidate) => candidate.path === head) || ROUTES[0];
  return { route, arg: decodeURIComponent(rest.join("/")), params: new URLSearchParams(query) };
}

function drawNav() {
  const { route } = currentRoute();
  const overview = store.data.overview;
  const counts = { runs: overview?.runs.total, atlas: overview?.atlas.cards, wire: overview?.wire.wire_ids, decomp: overview?.decomp.landmarks };
  $("#nav").innerHTML = ROUTES.map(
    (r, i) => `<a href="#/${r.path}" ${r === route ? 'aria-current="page"' : ""}><span class="num">${NUMERALS[i]}.</span><span>${r.label}</span><span class="count">${counts[r.path] != null ? num(counts[r.path]) : ""}</span></a>`,
  ).join("");
  const index = ROUTES.indexOf(route);
  $("#topbar-title").innerHTML = `<span class="num">${NUMERALS[index]}.</span> ${esc(route.label)}`;
}

// Gives every cell of a .stack table its column name, for the phone layout.
function labelTables(root) {
  for (const table of $$("table.stack", root)) {
    const heads = $$("thead th", table).map((th) => th.textContent.trim());
    for (const row of $$("tbody tr", table)) {
      $$("td", row).forEach((cell, index) => {
        if (heads[index]) cell.dataset.label = heads[index];
      });
    }
  }
  for (const row of $$("tr[data-href]", root)) {
    if (row.tabIndex >= 0) continue;
    row.tabIndex = 0;
    row.setAttribute("role", "link");
  }
}

const SKELETON = `<div class="page" aria-busy="true"><div class="skeleton head"></div><div class="skeleton line"></div><div class="skeleton line short"></div><div class="skeleton block"></div><div class="skeleton block"></div></div>`;

let renderToken = 0;
async function render({ keepScroll = false } = {}) {
  const token = ++renderToken;
  const { route, arg, params } = currentRoute();
  const view = $("#view");
  const scroll = window.scrollY;
  const focused = document.activeElement?.id;
  const caret = document.activeElement?.selectionStart;
  if (!keepScroll && route.key) {
    readParams(route.key, params);
    limits[route.key] = PAGE[route.key];
  }
  const waiting = keepScroll ? null : setTimeout(() => token === renderToken && (view.innerHTML = SKELETON), 140);
  try {
    await load("overview");
    drawNav();
    const html = await route.render(arg);
    if (token !== renderToken) return;
    clearTimeout(waiting);
    const fresh = view.cloneNode(false);
    fresh.innerHTML = html;
    view.replaceWith(fresh);
    if (!keepScroll) fresh.classList.add("enter");
    route.after?.(arg);
    labelTables(fresh);
    if (keepScroll) {
      window.scrollTo(0, scroll);
      const input = focused && document.getElementById(focused);
      if (input) {
        input.focus();
        if (caret != null) input.setSelectionRange(caret, caret);
      }
    } else if (route.path !== "meanings" || !arg) {
      window.scrollTo(0, 0);
    }
  } catch (error) {
    clearTimeout(waiting);
    view.innerHTML = `<div class="page"><div class="error-panel" role="alert"><h2>This page could not be drawn</h2><p>${esc(error.message)}</p>
      <p class="small muted">Start the server with <code>bun platform/dev-web/serve.ts</code>, or write the data with <code>bun platform/dev-web/build.ts</code>.</p>
      <button class="btn" type="button" data-retry>Try again</button></div></div>`;
    $("[data-retry]", view)?.addEventListener("click", () => render());
  }
}

// ------------------------------------------------------------------ drawer (narrow screens)

const narrow = window.matchMedia("(max-width: 1100px)");

function setDrawer(open) {
  document.body.classList.toggle("drawer-open", open);
  $("#menu").setAttribute("aria-expanded", String(open));
  $("#rail").toggleAttribute("inert", narrow.matches && !open);
  if (open) $("#nav a[aria-current]")?.focus();
}

// ------------------------------------------------------------------ palette (Ctrl+K)

let paletteEntries = null;

async function buildPaletteEntries() {
  const [runs, atlas, meanings, wireData, decomp] = await Promise.all(["runs", "atlas", "meanings", "wire", "decomp"].map(load));
  return [
    ...ROUTES.map((r, i) => ({ kind: "Section", label: r.label, hint: NUMERALS[i], href: `#/${r.path}` })),
    ...runs.runs.map((r) => ({ kind: "Run", label: r.id, hint: OUTCOME_LABEL[r.outcome] || r.outcome, href: `#/runs/${encodeURIComponent(r.id)}` })),
    ...atlas.cards.map((c) => ({ kind: "Card", label: c.name || c.uid, hint: `${c.uid} ${c.wire.id || ""}`, href: `#/atlas/${encodeURIComponent(c.uid)}` })),
    ...meanings.sections.map((s, i) => ({ kind: "Finding", label: s.title.replace(/`/g, ""), hint: s.date, href: `#/meanings/${i}` })),
    ...wireData.rows.filter((w) => w.name || w.cards).map((w) => ({ kind: "Wire", label: `${hex(w.id)} ${w.name || ""}`, hint: w.family || "", href: `#/wire?q=${hex(w.id)}&only=all` })),
    ...decomp.landmarks.map((l) => ({ kind: "Landmark", label: l.symbol, hint: l.va || "", href: `#/decomp?q=${encodeURIComponent(l.symbol)}` })),
  ];
}

function rankPalette(query) {
  if (!paletteEntries) return [];
  const needle = query.trim().toLowerCase();
  if (!needle) return paletteEntries.filter((e) => e.kind === "Section");
  const words = needle.split(/\s+/);
  return paletteEntries
    .map((entry) => {
      const label = entry.label.toLowerCase();
      const text = `${label} ${entry.hint.toLowerCase()} ${entry.kind.toLowerCase()}`;
      if (!words.every((w) => text.includes(w))) return null;
      const score = (label.startsWith(needle) ? 0 : label.includes(needle) ? 1 : 2) + (entry.kind === "Section" ? -1 : 0);
      return { entry, score };
    })
    .filter(Boolean)
    .sort((a, b) => a.score - b.score || a.entry.label.length - b.entry.label.length)
    .slice(0, 40)
    .map((hit) => hit.entry);
}

async function openPalette() {
  const dialog = $("#palette");
  if (dialog.open) return;
  dialog.showModal();
  const input = $("#palette-q");
  input.value = "";
  $("#palette-list").innerHTML = `<li class="faint small">Loading the index\u2026</li>`;
  paletteEntries ??= await buildPaletteEntries();
  drawPalette();
}

let paletteActive = 0;
function drawPalette() {
  if (!paletteEntries) return;
  const hits = rankPalette($("#palette-q").value);
  paletteActive = Math.min(paletteActive, Math.max(0, hits.length - 1));
  $("#palette-list").innerHTML =
    hits
      .map(
        (hit, i) => `<li role="option" id="pal-${i}" aria-selected="${i === paletteActive}"><a href="${esc(hit.href)}"><span class="pal-kind">${esc(hit.kind)}</span><span class="pal-label">${esc(hit.label)}</span><span class="pal-hint">${esc(hit.hint)}</span></a></li>`,
      )
      .join("") || `<li class="faint small">Nothing matches.</li>`;
  $("#palette-q").setAttribute("aria-activedescendant", hits.length ? `pal-${paletteActive}` : "");
  $(`#pal-${paletteActive}`)?.scrollIntoView({ block: "nearest" });
}

function bindPalette() {
  const dialog = $("#palette");
  const input = $("#palette-q");
  input.addEventListener("input", () => {
    paletteActive = 0;
    drawPalette();
  });
  input.addEventListener("keydown", (event) => {
    const count = $$("#palette-list [role=option]").length;
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      paletteActive = (paletteActive + (event.key === "ArrowDown" ? 1 : -1) + count) % Math.max(count, 1);
      drawPalette();
    } else if (event.key === "Enter") {
      event.preventDefault();
      const link = $(`#pal-${paletteActive} a`);
      if (link) {
        dialog.close();
        location.hash = link.getAttribute("href");
      }
    }
  });
  dialog.addEventListener("click", (event) => {
    if (event.target === dialog) dialog.close();
    if (event.target.closest("a")) dialog.close();
  });
}

// ------------------------------------------------------------------ live updates

const LIVE_LABEL = { connecting: "Connecting", live: "Live", reconnecting: "Reconnecting", polling: "Polling", paused: "Paused", static: "Static" };
const live = { state: "connecting", source: null, fallback: null, lostAt: 0 };

function setLive(state, detail = "") {
  live.state = state;
  for (const badge of $$(".live")) {
    badge.dataset.state = state;
    $(".live-label", badge).textContent = LIVE_LABEL[state];
    badge.title = detail || LIVE_LABEL[state];
  }
}

function drawStamp() {
  const m = store.manifest;
  $("#stamp-time").textContent = `${shortDate(m.generatedAt)}, ${clock(m.generatedAt)}`;
  $("#stamp-time").title = m.generatedAt;
  $("#stamp-meta").innerHTML = `${esc(m.branch)} @ ${esc(m.head)} \u00b7 ${num(m.dirty.modified + m.dirty.untracked)} uncommitted<br/>built in ${num(m.durationMs)} ms \u00b7 ${ago(m.generatedAt)}`;
  for (const el of $$(".live-time")) el.textContent = clock(m.generatedAt);
}

let toastTimer = null;
function toast(text, action) {
  const box = $("#toast");
  box.innerHTML = `<span>${esc(text)}</span>${action ? `<button class="btn" type="button">${esc(action.label)}</button>` : ""}`;
  box.classList.add("show");
  if (action) $("button", box).addEventListener("click", () => {
    box.classList.remove("show");
    action.run();
  });
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => box.classList.remove("show"), action ? 12000 : 3500);
}

const following = () => $("#auto").checked;

async function refreshData({ announce = true } = {}) {
  try {
    const next = await fetchManifest();
    if (next.generatedAt === store.manifest.generatedAt) {
      drawStamp();
      return;
    }
    const changedFiles = Object.keys(next.files).filter((name) => next.files[name].hash !== store.manifest.files[name]?.hash);
    store.manifest = next;
    paletteEntries = null;
    drawStamp();
    const { route } = currentRoute();
    const touches = ["overview", ...route.uses].some((name) => changedFiles.includes(`${name}.json`));
    if (touches && !$("#palette").open) await render({ keepScroll: true });
    if (announce && changedFiles.length) toast(`Updated ${changedFiles.map((n) => n.replace(".json", "")).join(", ")}`);
  } catch {
    toast("The data could not be re-read.");
  }
}

function onServerUpdate(message) {
  if (following()) refreshData();
  else {
    setLive("paused", "New data is waiting");
    toast(`New data: ${message.changed.map((n) => n.replace(".json", "")).join(", ")}`, {
      label: "Show",
      run: () => refreshData({ announce: false }).then(() => setLive("live")),
    });
  }
}

function startFallback() {
  if (live.fallback) return;
  setLive(store.server ? "polling" : "static", "The live stream is unavailable; re-reading every 30 s");
  live.fallback = setInterval(() => following() && refreshData({ announce: false }), 30000);
}

function stopFallback() {
  clearInterval(live.fallback);
  live.fallback = null;
}

function connectLive() {
  if (!store.server || !("EventSource" in window)) {
    startFallback();
    return;
  }
  const source = new EventSource("api/events");
  live.source = source;
  source.addEventListener("open", () => {
    live.lostAt = 0;
    stopFallback();
    setLive(following() ? "live" : "paused", "Connected to serve.ts; changes arrive as they happen");
  });
  // On every (re)connection the server says what it holds; catch up if we missed an update.
  source.addEventListener("hello", (event) => {
    if (JSON.parse(event.data).generatedAt !== store.manifest.generatedAt) refreshData({ announce: false });
  });
  source.addEventListener("update", (event) => onServerUpdate(JSON.parse(event.data)));
  source.addEventListener("reload", () => (following() ? location.reload() : toast("The page code changed.", { label: "Reload", run: () => location.reload() })));
  source.addEventListener("error", () => {
    live.lostAt ||= Date.now();
    setLive("reconnecting", "The live stream dropped; the browser retries on its own");
    if (Date.now() - live.lostAt > 10000) startFallback();
  });
}

// ------------------------------------------------------------------ boot

async function boot() {
  const ticks = [];
  for (let i = 0; i < 24; i += 1) {
    const angle = (i / 24) * Math.PI * 2;
    const inner = i % 6 === 0 ? 14.5 : 16;
    ticks.push(`<line x1="${20 + Math.cos(angle) * inner}" y1="${20 + Math.sin(angle) * inner}" x2="${20 + Math.cos(angle) * 18.5}" y2="${20 + Math.sin(angle) * 18.5}"/>`);
  }
  for (const group of $$(".mark-ticks")) group.innerHTML = ticks.join("");

  $("#menu").addEventListener("click", () => setDrawer(!document.body.classList.contains("drawer-open")));
  $("#scrim").addEventListener("click", () => setDrawer(false));
  $("#nav").addEventListener("click", (event) => event.target.closest("a") && setDrawer(false));
  narrow.addEventListener("change", () => setDrawer(false));
  setDrawer(new URLSearchParams(location.search).get("drawer") === "open");
  for (const button of $$("[data-palette]")) button.addEventListener("click", openPalette);
  bindPalette();

  document.addEventListener("keydown", (event) => {
    const typing = /^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement?.tagName || "");
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
      event.preventDefault();
      openPalette();
    } else if (event.key === "/" && !typing) {
      event.preventDefault();
      const search = $("#view .search");
      if (search) search.focus();
      else openPalette();
    } else if (event.key === "Escape" && document.body.classList.contains("drawer-open")) {
      setDrawer(false);
      $("#menu").focus();
    } else if (event.key === "Enter" && event.target.matches?.("tr[data-href]")) {
      location.hash = event.target.dataset.href;
    }
  });
  document.addEventListener("click", (event) => {
    const row = event.target.closest("tr[data-href]");
    if (row && !event.target.closest("a, button, summary")) location.hash = row.dataset.href;
  });

  try {
    store.manifest = await fetchManifest();
  } catch (error) {
    $("#view").innerHTML = `<div class="page"><div class="error-panel" role="alert"><h2>No ledger data yet</h2><p>${esc(error.message)}</p><p class="small muted">Start <code>bun platform/dev-web/serve.ts</code> from the repository root.</p></div></div>`;
    setLive("static");
    return;
  }
  drawStamp();
  setInterval(drawStamp, 30000);
  try {
    store.server = (await fetch("api/health", { cache: "no-store" })).ok;
  } catch {
    store.server = false;
  }
  const regen = $("#regen");
  regen.hidden = !store.server;
  regen.addEventListener("click", async () => {
    regen.disabled = true;
    toast("Regenerating every section\u2026");
    try {
      await fetch("api/regenerate", { method: "POST" });
      await refreshData();
    } finally {
      regen.disabled = false;
    }
  });
  $("#auto").addEventListener("change", () => {
    if (following()) refreshData({ announce: false });
    setLive(live.fallback ? (store.server ? "polling" : "static") : following() ? "live" : "paused");
  });
  window.addEventListener("hashchange", () => render());
  await render();
  connectLive();
}

boot();