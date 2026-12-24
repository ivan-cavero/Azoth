//! Game.log line classification, with the order and fields of the Python kit (`nw_capture.py`, in git at 90d28087).

use crate::json::PyJson;
use crate::patterns::{find_urls, first_url, interesting_host};
use crate::redact::redact;

/// One classified log line. Fields follow the Python dict insertion order.
#[derive(Debug, Clone)]
pub(crate) struct Event {
    pub kind: &'static str,
    pub fields: Vec<(&'static str, PyJson)>,
}

impl Event {
    fn new(kind: &'static str, fields: Vec<(&'static str, PyJson)>) -> Self {
        Self { kind, fields }
    }

    /// JSON object written to events.jsonl: kind, fields, ts, utc.
    #[must_use]
    pub(crate) fn to_json(&self, ts: &str, utc: &str) -> PyJson {
        let mut pairs: Vec<(String, PyJson)> = Vec::with_capacity(self.fields.len() + 3);
        pairs.push(("kind".to_string(), PyJson::from(self.kind)));
        for (key, value) in &self.fields {
            pairs.push(((*key).to_string(), value.clone()));
        }
        pairs.push(("ts".to_string(), PyJson::from(ts)));
        pairs.push(("utc".to_string(), PyJson::from(utc)));
        PyJson::Object(pairs)
    }

    /// Raw field value by name.
    #[must_use]
    pub(crate) fn value(&self, key: &str) -> Option<&PyJson> {
        self.fields
            .iter()
            .find_map(|(k, v)| (*k == key).then_some(v))
    }

    /// Python truthy string value (`ev.get(key) or ...`).
    #[must_use]
    pub(crate) fn non_empty_str(&self, key: &str) -> Option<&str> {
        match self.value(key) {
            Some(PyJson::Str(s)) if !s.is_empty() => Some(s),
            _ => None,
        }
    }

    /// URL list field for http/cms events.
    #[must_use]
    pub(crate) fn urls(&self) -> Vec<String> {
        match self.value("urls") {
            Some(PyJson::Array(items)) => items
                .iter()
                .filter_map(|item| match item {
                    PyJson::Str(s) => Some(s.clone()),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        }
    }
}

/// Split the leading `<timestamp> ` from a log line; rest is the whole line on miss.
#[must_use]
pub(crate) fn split_timestamp(line: &str) -> (String, &str) {
    let bytes = line.as_bytes();
    if bytes.first() != Some(&b'<') {
        return (String::new(), line);
    }
    let mut pos = 1;
    let fixed = [
        (4, b'-'),
        (2, b'-'),
        (2, b' '),
        (2, b':'),
        (2, b':'),
        (2, b'.'),
    ];
    for (count, separator) in fixed {
        for _ in 0..count {
            if !bytes.get(pos).is_some_and(u8::is_ascii_digit) {
                return (String::new(), line);
            }
            pos += 1;
        }
        if bytes.get(pos) != Some(&separator) {
            return (String::new(), line);
        }
        pos += 1;
    }
    let fraction_start = pos;
    while bytes.get(pos).is_some_and(u8::is_ascii_digit) {
        pos += 1;
    }
    if pos == fraction_start || bytes.get(pos) != Some(&b'>') {
        return (String::new(), line);
    }
    let ts = line[1..pos].to_string();
    let rest = line[pos + 1..].trim_start();
    (ts, rest)
}

fn next_whitespace(text: &str, start: usize) -> usize {
    text[start..]
        .char_indices()
        .find_map(|(i, ch)| ch.is_whitespace().then_some(start + i))
        .unwrap_or(text.len())
}

fn find_state(rest: &str) -> Option<(String, String)> {
    const NEEDLE: &str = "update state ";
    const MIDDLE: &str = " to new state ";
    let lower = rest.to_ascii_lowercase();
    let mut pos = 0;
    while let Some(rel) = lower[pos..].find(NEEDLE) {
        let from_start = pos + rel + NEEDLE.len();
        let from_end = next_whitespace(rest, from_start);
        if from_end > from_start {
            let after = &lower[from_end..];
            if after.starts_with(MIDDLE) {
                let to_start = from_end + MIDDLE.len();
                let to_end = next_whitespace(rest, to_start);
                if to_end > to_start {
                    return Some((
                        rest[from_start..from_end].to_string(),
                        rest[to_start..to_end].to_string(),
                    ));
                }
            }
        }
        pos += rel + 1;
    }
    None
}

fn s3_key(rest: &str) -> Option<String> {
    const NEEDLE: &str = "S3 key:";
    let mut pos = 0;
    while let Some(rel) = rest[pos..].find(NEEDLE) {
        let mut at = pos + rel + NEEDLE.len();
        let bytes = rest.as_bytes();
        while at < bytes.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        if bytes.get(at) == Some(&b'"') {
            let key_start = at + 1;
            if let Some(close) = rest[key_start..].find('"')
                && close > 0
            {
                return Some(rest[key_start..key_start + close].to_string());
            }
        }
        pos += rel + 1;
    }
    None
}

fn parse_octet(bytes: &[u8], start: usize) -> Option<usize> {
    let mut at = start;
    while at < bytes.len() && at - start < 3 && bytes[at].is_ascii_digit() {
        at += 1;
    }
    (at > start).then_some(at)
}

fn extract_endpoint_scan(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut start = 0;
    while start < bytes.len() {
        if !bytes[start].is_ascii_digit() {
            start += 1;
            continue;
        }
        let mut at = start;
        let mut ok = true;
        for octet in 0..4 {
            let Some(end) = parse_octet(bytes, at) else {
                ok = false;
                break;
            };
            at = end;
            if octet < 3 {
                if bytes.get(at) != Some(&b'.') {
                    ok = false;
                    break;
                }
                at += 1;
            }
        }
        if ok && bytes.get(at) == Some(&b':') {
            at += 1;
            let port_start = at;
            while at < bytes.len() && at - port_start < 5 && bytes[at].is_ascii_digit() {
                at += 1;
            }
            if at > port_start {
                return Some(text[start..at].to_string());
            }
        }
        start += 1;
    }
    None
}

fn extract_endpoint(text: &str) -> String {
    if let Some(found) = extract_endpoint_scan(text) {
        return found;
    }
    let mut pos = 0;
    while let Some(rel) = text[pos..].find("RepAddress") {
        let mut at = pos + rel + "RepAddress".len();
        let bytes = text.as_bytes();
        while at < bytes.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        if bytes.get(at) == Some(&b'=') {
            at += 1;
            while at < bytes.len() && bytes[at].is_ascii_whitespace() {
                at += 1;
            }
            let end = next_whitespace(text, at);
            if end > at {
                return text[at..end].to_string();
            }
        }
        pos += rel + 1;
    }
    String::new()
}

fn last_after<'a>(text: &'a str, needle: &str) -> &'a str {
    text.rsplit_once(needle).map_or("", |(_, tail)| tail).trim()
}

fn text_event(kind: &'static str, red: &str) -> Event {
    Event::new(kind, vec![("text", PyJson::from(red))])
}

fn text_with_fields(kind: &'static str, prefix: Vec<(&'static str, PyJson)>, red: &str) -> Event {
    let mut fields = prefix;
    fields.push(("text", PyJson::from(red)));
    Event::new(kind, fields)
}

/// Classify one log line body (the part after the timestamp), like `classify_log_line`.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "kept in the Python classifier's order so rule precedence stays identical"
)]
pub(crate) fn classify_log_line(rest: &str) -> Option<Event> {
    let red = redact(rest);

    if let Some((from, to)) = find_state(rest) {
        return Some(Event::new(
            "state",
            vec![
                ("from", PyJson::from(from)),
                ("to", PyJson::from(to)),
                ("text", PyJson::from(red.as_str())),
            ],
        ));
    }
    if rest.contains("Log Started at") {
        return Some(text_event("log_start", &red));
    }
    if rest.contains("FileVersion:") || rest.contains("ProductVersion:") {
        return Some(text_event("version", &red));
    }
    if rest.contains("Channel service uri:") {
        let url = first_url(rest);
        return Some(Event::new(
            "channel_uri",
            vec![("url", PyJson::from(url)), ("text", PyJson::from(red))],
        ));
    }
    if rest.contains("Found cluster data for cluster id:") {
        return Some(Event::new(
            "cluster",
            vec![
                ("id", PyJson::from(last_after(rest, "cluster id:"))),
                ("text", PyJson::from(red)),
            ],
        ));
    }
    if rest.contains("Auth Stack:")
        || rest.contains("Gateway Host:")
        || rest.contains("Gateway Stack:")
    {
        return Some(text_event("cluster_endpoint", &red));
    }
    if rest.contains("[SteamAuth]") || rest.contains("Initializing Steam Auth") {
        return Some(text_event("steam_auth", &red));
    }
    if rest.contains("[OmniAuthBackend]") || rest.contains("OmniSDK") {
        return Some(text_event("omni", &red));
    }
    if rest.to_lowercase().contains("credentials/omni") {
        return Some(text_event("credentials", &red));
    }
    if rest.contains("OnCampfireLoginComplete") {
        return Some(text_event("campfire", &red));
    }
    if rest.contains("ConfigureLogin") || rest.contains("Gateway Mode:") {
        return Some(text_event("gateway", &red));
    }
    if rest.contains("playerName =") {
        let name = rest
            .split_once("playerName =")
            .map_or("", |(_, tail)| tail)
            .trim();
        return Some(Event::new(
            "player",
            vec![("name", PyJson::from(name)), ("text", PyJson::from(red))],
        ));
    }
    if rest.contains("Persona ID:") {
        return Some(Event::new(
            "persona",
            vec![
                ("id", PyJson::from(last_after(rest, "Persona ID:"))),
                ("text", PyJson::from(red)),
            ],
        ));
    }
    if rest.contains("Character ID:") {
        return Some(Event::new(
            "character",
            vec![
                ("id", PyJson::from(last_after(rest, "Character ID:"))),
                ("text", PyJson::from(red)),
            ],
        ));
    }
    if rest.contains("World ID:") {
        return Some(Event::new(
            "world_id",
            vec![
                ("id", PyJson::from(last_after(rest, "World ID:"))),
                ("text", PyJson::from(red)),
            ],
        ));
    }
    if rest.contains("World Name:") {
        return Some(Event::new(
            "world_name",
            vec![
                ("name", PyJson::from(last_after(rest, "World Name:"))),
                ("text", PyJson::from(red)),
            ],
        ));
    }
    if rest.contains("REP Address:") || rest.contains("RepAddress =") {
        return Some(Event::new(
            "rep",
            vec![
                ("text", PyJson::from(red)),
                ("endpoint", PyJson::from(extract_endpoint(rest))),
            ],
        ));
    }
    if rest.contains("REP socket connection established") {
        return Some(text_event("rep_socket", &red));
    }
    if rest.contains("registration response from REP") {
        return Some(text_event("registration", &red));
    }
    if rest.contains("Server version:") {
        return Some(text_event("server_version", &red));
    }
    if rest.contains("player spawn succeeds")
        || (rest.contains("InGame") && rest.contains("new state InGame"))
    {
        return Some(text_event("ingame", &red));
    }
    if rest.contains("Loading level") {
        return Some(text_event("level", &red));
    }
    if rest.contains("Login ticket") || rest.contains("login ticket") {
        return Some(text_event("login_ticket", &red));
    }
    if rest.contains("Queuing login") {
        return Some(text_event("queue", &red));
    }
    if rest.contains("[CMS]") {
        let urls = find_urls(rest);
        return Some(text_with_fields(
            "cms",
            vec![("urls", urls_json(&urls))],
            &red,
        ));
    }
    if rest.contains("remoteCfg") || s3_key(rest).is_some() {
        let key = s3_key(rest).unwrap_or_default();
        return Some(text_with_fields(
            "s3",
            vec![("key", PyJson::from(key))],
            &red,
        ));
    }
    if rest.contains("RMIDispatch") || rest.contains("\"messageType\":") {
        return Some(text_event("rmi", &red));
    }
    if rest.contains("[ERROR]") || rest.contains("Failure in") {
        return Some(text_event("error", &red));
    }
    if rest.contains("[Vivox]") {
        return Some(text_event("vivox", &red));
    }
    if interesting_host(rest) && !find_urls(rest).is_empty() {
        let urls = find_urls(rest);
        return Some(text_with_fields(
            "http",
            vec![("urls", urls_json(&urls))],
            &red,
        ));
    }

    const FLAGS: &[&str] = &[
        "Javelin",
        "GameConnection",
        "AuthManager",
        "Campfire",
        "Omni",
        "SteamAuth",
        "ActorContainer",
        "ClientContext",
        "EasyAntiCheat",
    ];
    if FLAGS.iter().any(|f| rest.contains(f)) {
        return Some(text_event("log", &red));
    }
    None
}

fn urls_json(urls: &[String]) -> PyJson {
    PyJson::Array(urls.iter().cloned().map(PyJson::Str).collect())
}

/// Highlight tag used in capture-runner.log.
#[must_use]
pub(crate) fn highlight(kind: &str) -> Option<&'static str> {
    match kind {
        "log_start" => Some("LOG"),
        "version" => Some("BUILD"),
        "channel_uri" => Some("CHANNEL"),
        "cluster" => Some("CLUSTER"),
        "steam_auth" => Some("STEAM"),
        "omni" => Some("OMNI"),
        "credentials" => Some("CREDS"),
        "campfire" => Some("LOGIN"),
        "player" => Some("PLAYER"),
        "persona" => Some("PERSONA"),
        "character" => Some("CHAR"),
        "world_id" | "world_name" => Some("WORLD"),
        "queue" => Some("QUEUE"),
        "login_ticket" => Some("TICKET"),
        "rep" | "rep_socket" => Some("REP"),
        "registration" => Some("V3"),
        "ingame" => Some("INGAME"),
        "level" => Some("LEVEL"),
        "state" => Some("STATE"),
        "error" => Some("ERROR"),
        _ => None,
    }
}

/// Used by report: first `"messageType":"...` value.
#[must_use]
pub(crate) fn message_type(text: &str) -> Option<String> {
    const NEEDLE: &str = "\"messageType\":\"";
    let start = text.find(NEEDLE)? + NEEDLE.len();
    let end = text[start..].find('"')?;
    Some(text[start..start + end].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamp_and_rest_match_the_python_regex() {
        let line = "<2026-12-23 22:42:46.183> : [Info]: hi";
        assert_eq!(
            split_timestamp(line),
            ("2026-12-23 22:42:46.183".to_string(), ": [Info]: hi")
        );
        assert_eq!(split_timestamp("plain line"), (String::new(), "plain line"));
    }

    #[test]
    fn state_is_case_insensitive_and_keeps_tokens() {
        let ev =
            classify_log_line(": [GameConnection] Update state InGame to new state Disconnected")
                .expect("state event");
        assert_eq!(ev.kind, "state");
        assert_eq!(ev.non_empty_str("from"), Some("InGame"));
        assert_eq!(ev.non_empty_str("to"), Some("Disconnected"));
    }

    #[test]
    fn rep_endpoint_prefers_ip_port_then_repaddress() {
        assert_eq!(
            extract_endpoint("REP Address: 127.0.0.1:9000"),
            "127.0.0.1:9000"
        );
        assert_eq!(
            extract_endpoint("RepAddress = 10.20.30.40:7777"),
            "10.20.30.40:7777"
        );
        assert_eq!(extract_endpoint("none"), "");
    }

    #[test]
    fn fields_keep_python_order() {
        let ev = classify_log_line("S3 key: \"abc\"").expect("s3 event");
        assert_eq!(ev.kind, "s3");
        let json = ev.to_json("t", "u").to_compact();
        assert_eq!(
            json,
            r#"{"kind": "s3", "key": "abc", "text": "S3 key: \"abc\"", "ts": "t", "utc": "u"}"#
        );
    }
}
