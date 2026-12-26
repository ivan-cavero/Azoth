//! The `/map` page: a comic of panels over the whole client, and the JSON and binary
//! endpoints that feed its canvas. The markup only builds the page's shell; `map.js`
//! fetches the data and draws every cell on a handful of canvases, never one DOM node
//! per function.

use crate::{
    html::{html, thousands},
    map_index::{EntriesIndex, FunctionsIndex, MapData},
    page::{Page, heading},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// The page itself. Its data comes from `/api/map/*`, fetched by `map.js`.
pub(crate) fn page(data: &MapData) -> Page {
    let available = data.functions.is_some();
    let functions_version = data
        .functions
        .as_ref()
        .map_or_else(String::new, |functions| functions.stamp.token());
    let entries_version = data.entries.version();
    let body = html!(
        r#"<link rel="stylesheet" href="/map.css">
{}
<p class="lead">All {} pieces of the client's code that look like a function, and the {} things its
files name. One panel is one area of the game, and one cell is one function. Almost nothing is
explained yet: only the green cells have a name or a note.</p>
<div id="map-root" class="map-root" data-functions-available="{}"
 data-functions-url="/api/map/functions.bin?v={}" data-meta-url="/api/map/meta.json?v={}-{}"
 data-entries-url="/api/map/entries.json?v={}">
<div class="map-toolbar">
<div class="map-mode" role="group" aria-label="What to show">
<button type="button" class="ef-quiet map-mode-button" data-mode="functions" aria-pressed="true">Client functions</button>
<button type="button" class="ef-quiet map-mode-button" data-mode="entries" aria-pressed="false">Named entries</button>
</div>
<input class="ef-input map-search" type="search" placeholder="Address, FUN_146e65660, or a name" aria-label="Find a cell by address or name" autocomplete="off" spellcheck="false">
<select class="ef-select map-area" aria-label="Area"></select>
<select class="ef-select map-state" aria-label="State"></select>
<label class="map-flag"><input type="checkbox" class="ef-check" data-flag="confirmed">Confirmed only</label>
<label class="map-flag"><input type="checkbox" class="ef-check" data-flag="named">Only with a name</label>
<div class="map-zoom">
<button type="button" class="ef-quiet" data-zoom="out" aria-label="Zoom out">&minus;</button>
<button type="button" class="ef-quiet" data-zoom="in" aria-label="Zoom in">+</button>
</div>
</div>
<p class="map-shortcuts" aria-label="Shortcuts"></p>
<p class="map-legend" aria-label="Legend"></p>
<p class="map-status" role="status" aria-live="polite"></p>
<p class="map-missing ef-panel" hidden>There is no <code>.azoth/client-map/functions.jsonl</code> on
this computer. The named entries below still work. To build the function sweep, follow
<code>reverse/client-map/README.md</code>.</p>
<div class="map-panels"></div>
<p class="map-cell-help">Press the title of a panel to open it alone. Drag to move; zoom with
the wheel, or with Ctrl and the wheel while every panel shows. With the keyboard: Tab to a panel, arrow
keys to move between cells, plus and minus to zoom, Enter to open a cell.</p>
<p class="map-cell-announce ef-sr-only" aria-live="polite"></p>
<noscript><p class="map-missing ef-panel">This page draws the map with JavaScript; without it,
only this message shows.</p></noscript>
</div>
<aside id="map-detail" class="ef-panel map-detail" hidden aria-label="Selected cell"></aside>
<script src="/map.js" defer></script>"#,
        heading(&[], &html!("Client map")),
        data.functions.as_ref().map_or_else(
            || "0".to_owned(),
            |functions| thousands(functions.records.len())
        ),
        thousands(data.entries.entries.len()),
        available,
        functions_version,
        functions_version,
        entries_version,
        entries_version,
    );
    Page {
        title: "Client map".to_owned(),
        section: Some(crate::page::Section::Map),
        body,
    }
}

/// `/api/map/meta.json`: areas, totals and the small set of functions this project has
/// already named or written a note for. Small and cheap, so it is never cached long.
pub(crate) fn meta(data: &MapData) -> Value {
    let functions = data.functions.as_ref().map(functions_meta);
    json!({
        "functions": functions,
        "entries": entries_meta(&data.entries),
        "notes_refresh_seconds": 1200,
    })
}

fn functions_meta(functions: &FunctionsIndex) -> Value {
    let known: Vec<Value> = functions
        .known
        .iter()
        .map(|(va, found)| {
            json!({
                "va": format!("{va:#x}"),
                "name": found.name,
                "note": found.note,
            })
        })
        .collect();
    json!({
        "available": true,
        "total": functions.records.len(),
        "record_bytes": 13,
        "areas": functions.areas,
        "known": known,
    })
}

fn entries_meta(entries: &EntriesIndex) -> Value {
    let areas: BTreeSet<&str> = entries
        .entries
        .iter()
        .map(|entry| entry.area.as_str())
        .collect();
    let kinds: BTreeSet<&str> = entries
        .entries
        .iter()
        .map(|entry| entry.kind.as_str())
        .collect();
    json!({
        "total": entries.entries.len(),
        "areas": areas,
        "kinds": kinds,
        "states": ["unseen", "read", "checked", "proven"],
    })
}

/// `/api/map/entries.json`: every named entry, light enough to send whole (unlike the
/// function sweep, which is in the hundreds of thousands and goes out as `functions.bin`).
pub(crate) fn entries_list(entries: &EntriesIndex) -> Value {
    let rows: Vec<Value> = entries
        .entries
        .iter()
        .map(|entry| {
            json!({
                "id": entry.id,
                "kind": entry.kind,
                "name": entry.name,
                "area": entry.area,
                "state": entry.state.key(),
                "summary": entry.summary,
            })
        })
        .collect();
    Value::Array(rows)
}

/// `/api/map/function/<va>`: everything known about one sweep candidate, for the click
/// side panel. `None` when the address is not a candidate the sweep found.
pub(crate) fn function_detail(functions: &FunctionsIndex, va: u64) -> Option<Value> {
    let record = functions.find(va)?;
    let (before, after) = functions.neighbours(va);
    let known = functions.known.get(&va);
    let neighbour = |found: Option<&crate::map_index::FunctionRecord>| {
        found.map(|found| json!({"va": format!("{:#x}", found.va)}))
    };
    Some(json!({
        "va": format!("{va:#x}"),
        "end": format!("{:#x}", record.va + u64::from(record.size)),
        "size": record.size,
        "area": functions.areas.get(usize::from(record.area)),
        "pdata": record.pdata,
        "complete": matches!(record.body, crate::map_index::Body::Complete),
        "priority": record.priority,
        "callers": record.callers,
        "reason": record.reason,
        "name": known.and_then(|found| found.name.as_deref()),
        "note": known.and_then(|found| found.note.as_deref()),
        "before": neighbour(before),
        "after": neighbour(after),
    }))
}

/// `/api/map/entry/<id>`: the entry's own row and its full note, if it has one.
pub(crate) fn entry_detail(entries: &EntriesIndex, id: &str) -> Option<Value> {
    let entry = entries.raw_entries.get(id)?;
    let note = entries.raw_notes.get(id);
    Some(json!({
        "entry": entry,
        "note": note,
    }))
}
