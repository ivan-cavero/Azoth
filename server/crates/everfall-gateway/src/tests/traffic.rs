use std::fs;

use serde_json::{Value, json};

use crate::etag::sha256_hex;
use crate::http::Headers;
use crate::json;
use crate::test_support::{
    TempDir, gateway_config, http_request, parse_json, start_gateway, write_file,
};
use crate::traffic::{MAX_EXAMPLE_BYTES, TrafficLog, body_field, normalize_path};

#[test]
fn uuid_and_tokens_collapse() {
    assert_eq!(
        normalize_path(
            "/prod/game/worlds/86ae8332-ed32-420e-985c-61011022847a/characters/jwt/omni"
        ),
        "/prod/game/worlds/{id}/characters/jwt/omni"
    );
    assert_eq!(
        normalize_path("/STEAM_APP_ID.1063730.json"),
        "/STEAM_APP_ID.json"
    );
    assert_eq!(
        normalize_path(
            "/prod/game/login/queue/v2/86ae8332-ed32-420e-985c-61011022847a_7978b8a9-1234-5678-9abc-def012345678/jwt/omni"
        ),
        "/prod/game/login/queue/v2/{id}/jwt/omni"
    );
    assert_eq!(normalize_path("/"), "/");
}

#[test]
fn oversize_json_stays_valid_and_small_json_is_not_flagged() {
    let big = json!({"blob": "x".repeat(5000), "small": 1});
    let body = json::dumps(&big).into_bytes();
    let out = body_field(&body, 1024);
    assert!(out.get("json").is_some());
    assert_eq!(out.get("truncated"), Some(&Value::Bool(true)));
    let json_value = out.get("json").expect("json field");
    let serialized = json::dumps_utf8(json_value);
    assert!(serialized.chars().count() <= 1100);
    let small = body_field(br#"{"a":1}"#, 1024);
    assert_eq!(small, json!({"json": {"a": 1}}));
    let sensitive = body_field(br#"{"token":"secret-value","a":1}"#, 1024);
    assert_eq!(sensitive, json!({"json": {"token": "<redacted>", "a": 1}}));
}

#[test]
fn history_is_published_once_and_restart_does_not_duplicate_hits() {
    let tmp = TempDir::new("traffic-history");
    let history = tmp.path.join("traffic.jsonl");
    let atlas = tmp.path.join("observed.json");
    let payloads = tmp.path.join("payloads");
    let row = json::dumps(&json!({"method": "GET", "norm": "/ping", "ts": "2026-01-01"}));
    let mut text = String::new();
    for _ in 0..3 {
        text.push_str(&row);
        text.push('\n');
    }
    text.push_str("broken\n");
    write_file(&history, text.as_bytes());

    let _first = TrafficLog::new(&history, &atlas, &payloads, 1 << 20, 1 << 20);
    let first_atlas = parse_json(&fs::read(&atlas).expect("first atlas"));
    assert_eq!(first_atlas["endpoints"][0]["hits"], Value::from(3));

    let log = TrafficLog::new(&history, &atlas, &payloads, 1 << 20, 1 << 20);
    let headers = Headers::default();
    log.record_full("GET", "/ping", 200, &headers, &[], &[]);
    log.record_full("POST", "/ping", 200, &headers, &[], &[]);
    let _third = TrafficLog::new(&history, &atlas, &payloads, 1 << 20, 1 << 20);
    let atlas_doc = parse_json(&fs::read(&atlas).expect("atlas"));
    let endpoints = atlas_doc["endpoints"].as_array().expect("endpoints");
    assert_eq!(endpoints.len(), 1);
    assert_eq!(endpoints[0]["hits"], Value::from(5));
    assert_eq!(endpoints[0]["methods"], json!(["GET", "POST"]));
    assert_eq!(endpoints[0]["first"], "2026-01-01");
}

#[test]
fn full_capture_redacts_and_feeds_atlas_shape() {
    let tmp = TempDir::new("traffic-full");
    let mut config = gateway_config(&tmp);
    config.traffic.enabled = true;
    config.traffic.jsonl_path = tmp.path.join("traffic.jsonl");
    config.traffic.atlas_path = tmp.path.join("observed.json");
    config.traffic.payload_dir = tmp.path.join("payloads");
    let server = start_gateway(config);
    let port = server.addr().port();
    let auth = make_fake_bearer();
    let response = http_request(
        port,
        "POST",
        "/games/new-world/tokens",
        &[("Authorization", &auth)],
        Some(b"{}"),
    );
    assert!(response.body.windows(11).any(|w| w == b"accessToken"));
    server.shutdown();

    let lines: Vec<String> = fs::read_to_string(tmp.path.join("traffic.jsonl"))
        .expect("traffic log")
        .lines()
        .map(str::to_owned)
        .collect();
    assert_eq!(lines.len(), 1);
    let rec = parse_json(lines[0].as_bytes());
    assert_eq!(rec["method"], "POST");
    assert_eq!(rec["path"], "/games/new-world/tokens");
    assert_eq!(rec["norm"], "/games/new-world/tokens");
    assert_eq!(rec["status"], Value::from(200));
    assert_eq!(rec["req_headers"]["Authorization"], "<redacted>");
    assert_eq!(rec["req_body"], json!({"json": {}}));
    let resp_json = &rec["resp_body"]["json"];
    assert_eq!(resp_json["accessToken"], "<redacted>");
    assert!(resp_json.get("expiresIn").is_some());
    let payload_refs = rec["raw_payloads"].as_object().expect("raw_payloads");
    for (role, reference) in payload_refs {
        let name = reference["file"].as_str().expect("file");
        let bytes = fs::read(tmp.path.join("payloads").join(name)).expect("sidecar");
        assert_eq!(reference["length"], Value::from(bytes.len()));
        assert_eq!(reference["sha256"], Value::String(sha256_hex(&bytes)));
        if role == "response" {
            assert!(!String::from_utf8_lossy(&bytes).contains("eyJ"));
        }
    }
    let atlas = parse_json(&fs::read(tmp.path.join("observed.json")).expect("atlas"));
    let families = atlas["endpoints"].as_array().expect("endpoints");
    let family = families
        .iter()
        .find(|entry| entry["path"] == "/games/new-world/tokens")
        .expect("family");
    assert!(family["example"]["request"].is_object());
    assert_eq!(
        family["example"]["response"]["json"]["accessToken"],
        "<redacted>"
    );
}

fn make_fake_bearer() -> String {
    format!(
        "Bearer {}",
        crate::test_support::make_token("amzn1.example.persona")
    )
}

#[test]
fn an_empty_session_does_not_erase_the_atlas() {
    let tmp = TempDir::new("traffic-merge");
    let atlas_path = tmp.path.join("observed.json");
    let prior = json!({
        "$comment": "pre-existing",
        "generated": "2026-10-22T21:50:45Z",
        "endpoints": [{
            "path": "/prod/game/old-family",
            "methods": ["GET"],
            "hits": 8223,
            "first": "2026-09-13T15:07:54Z",
            "last": "2026-10-22T21:50:45Z",
            "example": {"response": {"kept": true}}
        }]
    });
    write_file(&atlas_path, json::dumps_indent(&prior, 2).as_bytes());
    let log = TrafficLog::new(
        &tmp.path.join("traffic.jsonl"),
        &atlas_path,
        &tmp.path.join("payloads"),
        1 << 20,
        1 << 20,
    );
    let headers = Headers::default();
    log.record_full(
        "GET",
        "/prod/game/worlds/86ae8332-ed32-420e-985c-61011022847a/characters",
        200,
        &headers,
        &[],
        b"{}",
    );
    let atlas = parse_json(&fs::read(&atlas_path).expect("atlas"));
    let find = |path: &str| -> Value {
        atlas["endpoints"]
            .as_array()
            .expect("endpoints")
            .iter()
            .find(|entry| entry["path"] == path)
            .cloned()
            .expect("family present")
    };
    let old = find("/prod/game/old-family");
    assert_eq!(old["hits"], Value::from(8223));
    assert_eq!(old["first"], "2026-09-13T15:07:54Z");
    assert_eq!(old["example"], json!({"response": {"kept": true}}));
    assert_eq!(
        find("/prod/game/worlds/{id}/characters")["hits"],
        Value::from(1)
    );
}

#[test]
fn traffic_rotates_log_and_payloads_at_size_limit() {
    let tmp = TempDir::new("traffic-rotate");
    let jsonl = tmp.path.join("traffic.jsonl");
    let atlas = tmp.path.join("observed.json");
    let payloads = tmp.path.join("payloads");
    let log = TrafficLog::new(&jsonl, &atlas, &payloads, 100, 3);
    let headers = Headers::default();
    log.record_full("GET", "/ping", 200, &headers, &[], b"{}");
    log.record_full("POST", "/ping", 200, &headers, b"{}", b"{}");
    assert!(tmp.path.join("traffic.jsonl.1").is_file());
    assert!(tmp.path.join("payloads.1").is_dir());
    let current_lines: Vec<_> = fs::read_to_string(&jsonl)
        .expect("current log")
        .lines()
        .map(str::to_owned)
        .collect();
    let old_lines: Vec<_> = fs::read_to_string(tmp.path.join("traffic.jsonl.1"))
        .expect("rotated log")
        .lines()
        .map(str::to_owned)
        .collect();
    assert_eq!(old_lines.len(), 1);
    assert_eq!(current_lines.len(), 1);
    assert_eq!(parse_json(old_lines[0].as_bytes())["path"], "/ping");
    let old_payloads: Vec<_> = fs::read_dir(tmp.path.join("payloads.1"))
        .expect("old payloads")
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(old_payloads.len(), 1);
    let current_payloads: Vec<_> = fs::read_dir(&payloads)
        .expect("current payloads")
        .filter_map(Result::ok)
        .collect();
    assert_eq!(current_payloads.len(), 2);
}

#[test]
fn large_cms_news_truncates_without_hanging() {
    let path = crate::settings::repo_root()
        .join("research")
        .join("schemas")
        .join("live")
        .join("cms_news.json");
    let body = fs::read(path).expect("cms_news.json");
    let out = body_field(&body, MAX_EXAMPLE_BYTES);
    assert!(out.get("json").is_some());
    assert_eq!(out.get("truncated"), Some(&Value::Bool(true)));
    let serialized = json::dumps_utf8(out.get("json").expect("json"));
    assert!(serialized.chars().count() <= MAX_EXAMPLE_BYTES);
}

#[test]
fn redact_path_hides_queue_ticket_segment() {
    assert_eq!(
        crate::redact::redact_path(
            "/prod/game/login/queue/v2/86ae8332-ed32-420e-985c-61011022847a/jwt/omni?tokenVersion=10"
        ),
        "/prod/game/login/queue/v2/<redacted>/jwt/omni?tokenVersion=10"
    );
    assert_eq!(
        crate::redact::redact_path("/prod/game/login/queue/v2/enqueue"),
        "/prod/game/login/queue/v2/enqueue"
    );
}
