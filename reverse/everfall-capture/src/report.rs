//! REPORT builder, ported from `nw_capture.py` `build_report`.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;

use crate::classify::message_type;
use crate::error::Result;
use crate::json::{read_json, read_text_lossy, split_lines_py, write_json, write_text_py};
use crate::pcap::pcapng_stats;
use crate::timefmt::utc_now;
use crate::watch::OrderedCounts;

const NEED: &[(&str, &str)] = &[
    ("log_start", "Game.log this session"),
    ("steam_auth", "Steam auth"),
    ("omni", "OmniSDK"),
    ("campfire", "Campfire login"),
    ("queue", "Login queue"),
    ("rep", "REP address"),
    ("rep_socket", "REP socket"),
    ("registration", "V3 registration"),
    ("ingame", "InGame"),
];

fn float_display(value: f64) -> String {
    let mut s = format!("{value}");
    if !s.contains(['.', 'e', 'E', 'n', 'N']) {
        s.push_str(".0");
    }
    s
}

fn py_display_opt(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => "None".to_string(),
        Some(Value::Bool(true)) => "True".to_string(),
        Some(Value::Bool(false)) => "False".to_string(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => {
            if let Some(v) = n.as_i64() {
                v.to_string()
            } else if let Some(v) = n.as_u64() {
                v.to_string()
            } else {
                float_display(n.as_f64().unwrap_or_default())
            }
        }
        Some(Value::Array(_) | Value::Object(_)) => String::new(),
    }
}

fn py_get(value: &Value, key: &str, default: &str) -> String {
    match value.get(key) {
        Some(v) => py_display_opt(Some(v)),
        None => default.to_string(),
    }
}

fn read_json_or_empty(path: &Path) -> Value {
    if path.exists() {
        read_json(path).unwrap_or(Value::Object(serde_json::Map::new()))
    } else {
        Value::Object(serde_json::Map::new())
    }
}

fn load_events(session: &Path) -> Vec<Value> {
    let path = session.join("logs").join("events.jsonl");
    let Ok(text) = read_text_lossy(&path) else {
        return Vec::new();
    };
    let mut events = Vec::new();
    for line in split_lines_py(&text) {
        if line.trim().is_empty() {
            continue;
        }
        if let Ok(value) = serde_json::from_str::<Value>(&line) {
            events.push(value);
        }
    }
    events
}

fn event_str<'a>(event: &'a Value, key: &str) -> &'a str {
    event.get(key).and_then(Value::as_str).unwrap_or("")
}

fn truncate_chars(text: &str, limit: usize) -> String {
    text.chars().take(limit).collect()
}

/// Build `REPORT.md` and `network/pcap_stats.json` (when a pcapng exists).
///
/// # Errors
/// Returns read/write errors for the session files.
#[expect(
    clippy::too_many_lines,
    reason = "one sequential report mirroring the Python section order"
)]
pub(crate) fn build_report(session: &Path) -> Result<()> {
    let events = load_events(session);
    let identities = read_json_or_empty(&session.join("extracted").join("identities.json"));
    let pcap = session.join("network").join("pktmon.pcapng");
    let net_stats = if pcap.exists() {
        pcapng_stats(&pcap)
    } else {
        None
    };
    let status = read_json_or_empty(&session.join("status.json"));
    let metrics = read_json_or_empty(&session.join("metrics.json"));

    let mut kinds = OrderedCounts::default();
    for event in &events {
        kinds.add(event_str(event, "kind"));
    }
    let state_events: Vec<&Value> = events
        .iter()
        .filter(|e| event_str(e, "kind") == "state")
        .collect();
    let errors: Vec<&Value> = events
        .iter()
        .filter(|e| event_str(e, "kind") == "error")
        .collect();
    let rmi: Vec<&Value> = events
        .iter()
        .filter(|e| event_str(e, "kind") == "rmi")
        .collect();

    let mut have: BTreeSet<String> = kinds.entries().iter().map(|(k, _)| k.clone()).collect();
    if state_events
        .iter()
        .any(|e| e.get("to").and_then(Value::as_str) == Some("InGame"))
    {
        have.insert("ingame".to_string());
    }
    let missing: Vec<&str> = NEED
        .iter()
        .filter(|(key, _)| !have.contains(*key))
        .map(|(_, label)| *label)
        .collect();

    let session_name = session
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let pcap_packets = net_stats.as_ref().map_or(0, |s| s.packets);
    let mut lines = vec![
        format!("# New World capture \u{2014} {session_name}"),
        String::new(),
        format!("Generated: {}", utc_now()),
        String::new(),
        "## Metrics".to_string(),
        String::new(),
        format!("- elapsed_sec: `{}`", py_get(&metrics, "elapsed_sec", "")),
        format!("- log_lines: `{}`", py_get(&metrics, "log_lines", "0")),
        format!("- events: `{}`", py_get(&metrics, "events", "0")),
        format!(
            "- process_starts: `{}`",
            py_get(&metrics, "process_starts", "0")
        ),
        format!("- conn_opens: `{}`", py_get(&metrics, "conn_opens", "0")),
        format!("- tick_errors: `{}`", py_get(&metrics, "tick_errors", "0")),
        format!("- unique_urls: `{}`", py_get(&metrics, "unique_urls", "0")),
        format!("- pcap_packets: `{pcap_packets}`"),
        String::new(),
        "## Identity".to_string(),
        String::new(),
        format!("- Player: `{}`", py_get(&identities, "player", "")),
        format!("- Persona: `{}`", py_get(&identities, "persona", "")),
        format!("- Character: `{}`", py_get(&identities, "character", "")),
        format!(
            "- World: `{}` `{}`",
            py_get(&identities, "world_name", ""),
            py_get(&identities, "world_id", "")
        ),
        format!("- REP: `{}`", py_get(&identities, "rep", "")),
        format!(
            "- InGame: **{}**",
            py_get(&status, "reached_ingame", "False")
        ),
        String::new(),
        "## Session checklist".to_string(),
        String::new(),
    ];
    for (key, label) in NEED {
        let mark = if have.contains(*key) { "x" } else { " " };
        lines.push(format!("- [{mark}] {label}"));
    }
    if missing.is_empty() {
        lines.extend([
            String::new(),
            "Full ladder: launcher -> InGame.".to_string(),
            String::new(),
        ]);
    } else {
        lines.extend([
            String::new(),
            format!("Missing: {}", missing.join(", ")),
            String::new(),
        ]);
    }

    lines.extend(["## GameConnection states".to_string(), String::new()]);
    if state_events.is_empty() {
        lines.push("_No GameConnection transitions. Did the client start?_".to_string());
    } else {
        lines.push("```".to_string());
        for event in &state_events {
            let ts = py_get(event, "ts", "");
            let from = py_display_opt(event.get("from"));
            let to = py_display_opt(event.get("to"));
            lines.push(format!("{ts:<26}  {from} -> {to}"));
        }
        lines.push("```".to_string());
    }

    lines.extend([
        String::new(),
        "## Events by kind".to_string(),
        String::new(),
        "| kind | count |".to_string(),
        "|---|---|".to_string(),
    ]);
    let mut kind_rows = kinds.entries().to_vec();
    kind_rows.sort_by_key(|a| std::cmp::Reverse(a.1));
    for (kind, count) in kind_rows {
        lines.push(format!("| `{kind}` | {count} |"));
    }

    lines.extend([
        String::new(),
        "## HTTP / CMS (from Game.log)".to_string(),
        String::new(),
    ]);
    let mut urls: Vec<String> = Vec::new();
    let up = session.join("extracted").join("urls.txt");
    if let Ok(text) = read_text_lossy(&up) {
        urls = split_lines_py(&text)
            .into_iter()
            .filter(|u| !u.trim().is_empty())
            .collect();
    }
    if urls.is_empty() {
        lines.push("_No URLs extracted._".to_string());
    } else {
        lines.push("```".to_string());
        lines.extend(urls.into_iter().take(80));
        lines.push("```".to_string());
    }

    lines.extend([
        String::new(),
        "## Network (pcapng)".to_string(),
        String::new(),
    ]);
    if let Some(stats) = &net_stats {
        lines.push(format!("- packets: **{}**", stats.packets));
        lines.push(format!("- L4: `{}`", stats.l4_repr()));
        lines.extend([
            String::new(),
            "Top IPs:".to_string(),
            String::new(),
            "| ip | pkts | bytes |".to_string(),
            "|---|---|---|".to_string(),
        ]);
        for (ip, pkts, bytes) in stats.top_ips.iter().take(15) {
            lines.push(format!("| `{ip}` | {pkts} | {bytes} |"));
        }
        if !stats.top_udp_endpoints.is_empty() {
            lines.extend([
                String::new(),
                "UDP endpoints (REP candidates):".to_string(),
                String::new(),
            ]);
            for (endpoint, pkts) in stats.top_udp_endpoints.iter().take(10) {
                lines.push(format!("- `{endpoint}` ({pkts} pkts)"));
            }
        }
        write_json(
            &session.join("network").join("pcap_stats.json"),
            &stats.to_json(),
        )?;
    } else {
        lines.push("_No pcapng. Need admin pktmon, or etl2pcap failed._".to_string());
    }

    lines.extend([String::new(), "## Client errors".to_string(), String::new()]);
    if errors.is_empty() {
        lines.push("_No [ERROR] lines in parsed log._".to_string());
    } else {
        lines.push("```".to_string());
        for event in errors.iter().take(40) {
            let ts = py_get(event, "ts", "");
            let text = truncate_chars(&py_get(event, "text", ""), 300);
            lines.push(format!("{ts} {text}"));
        }
        lines.push("```".to_string());
    }

    lines.extend([
        String::new(),
        "## RMI / facets (live protocol names)".to_string(),
        String::new(),
    ]);
    if rmi.is_empty() {
        lines.push("_No RMI. Normal if you never spawned._".to_string());
    } else {
        let mut types = OrderedCounts::default();
        for event in &rmi {
            let text = event_str(event, "text");
            if let Some(kind) = message_type(text) {
                types.add(&kind);
            }
        }
        if types.entries().is_empty() {
            lines.push(format!(
                "{} RMI lines without parseable messageType.",
                rmi.len()
            ));
        } else {
            lines.extend([
                "| messageType | count |".to_string(),
                "|---|---|".to_string(),
            ]);
            let mut rows = types.entries().to_vec();
            rows.sort_by_key(|a| std::cmp::Reverse(a.1));
            for (kind, count) in rows.into_iter().take(40) {
                lines.push(format!("| `{kind}` | {count} |"));
            }
        }
    }

    lines.extend([
        String::new(),
        "## Session files".to_string(),
        String::new(),
        "```".to_string(),
        "metrics.json                 counters for this run".to_string(),
        "logs/Game.log.raw            full log (Steam tickets \u{2014} do not share)".to_string(),
        "logs/Game.log.redacted       same log, tickets stripped".to_string(),
        "logs/events.jsonl            structured events".to_string(),
        "network/pktmon.pcapng        NIC UDP/HTTPS".to_string(),
        "network/connections.jsonl    netstat for game PIDs".to_string(),
        "extracted/                   urls, hosts, states, identities".to_string(),
        "```".to_string(),
        String::new(),
        "## Next use".to_string(),
        String::new(),
        "1. `extracted/identities.json` + `rep_endpoints.json` feed the auth mock (RepAddress)."
            .to_string(),
        "2. `events.jsonl` is the HTTP sequence the gateway must answer.".to_string(),
        "3. `pktmon.pcapng` is DTLS/UDP timing (ciphertext: IP/port/sizes/handshake).".to_string(),
        "4. Do not read process memory while EAC talks to Amazon.".to_string(),
        String::new(),
    ]);
    write_text_py(
        &session.join("REPORT.md"),
        &format!("{}\n", lines.join("\n")),
    )?;
    Ok(())
}
