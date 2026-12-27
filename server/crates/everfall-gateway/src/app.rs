//! HTTP dispatch: routing order and response headers mirror the Python
//! gateway byte for byte where the client can see it.

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use crate::character_store::CharacterStore;
use crate::discovery::DiscoveryLog;
use crate::etag::{etag_for, matches_if_none_match};
use crate::http::{Headers, ParsedRequest, Response, python_repr};
use crate::identity::{
    BasePersona, InstanceRegistry, instance_from_persona, persona_from_headers,
    take_announced_login, uuid_v4,
};
use crate::json;
use crate::redact;
use crate::registry::{self, Registry};
use crate::routes::channel::{self, ChannelCache};
use crate::routes::characters;
use crate::routes::cms::{self, CmsDocs};
use crate::routes::credentials;
use crate::routes::entitlements;
use crate::routes::getlogininfo;
use crate::routes::health::Metrics;
use crate::routes::images;
use crate::routes::omni;
use crate::routes::privacy;
use crate::routes::queue;
use crate::routes::s3;
use crate::routes::worlds_list;
use crate::settings::{Config, data_dir};
use crate::traffic::TrafficLog;

#[derive(Debug)]
pub(crate) struct State {
    pub(crate) cfg: Config,
    pub(crate) cms: CmsDocs,
    pub(crate) channel_base: Value,
    pub(crate) metrics: Metrics,
    pub(crate) discovery: DiscoveryLog,
    pub(crate) traffic: Option<TrafficLog>,
    pub(crate) identities: InstanceRegistry,
    pub(crate) registry_cache: Mutex<Option<Arc<Registry>>>,
    pub(crate) channel_cache: ChannelCache,
    pub(crate) characters: CharacterStore,
    pub(crate) queue_tickets: queue::QueueTickets,
}

impl State {
    pub(crate) fn new(cfg: Config) -> Result<Self, String> {
        let cms = cms::load_cms(&cfg.schemas)?;
        let channel_base = channel::load_base(&data_dir().join("channel-azoth.json"))?;
        let discovery = DiscoveryLog::new(&cfg.discovery_dir);
        let traffic = if cfg.traffic.enabled {
            Some(TrafficLog::new(
                &cfg.traffic.jsonl_path,
                &cfg.traffic.atlas_path,
                &cfg.traffic.payload_dir,
                cfg.traffic.max_log_bytes,
                cfg.traffic.max_payload_bytes,
            ))
        } else {
            None
        };
        let characters = CharacterStore::new(&cfg.discovery_dir);
        Ok(Self {
            cfg,
            cms,
            channel_base,
            metrics: Metrics::default(),
            discovery,
            traffic,
            identities: InstanceRegistry::new(300.0),
            registry_cache: Mutex::new(None),
            channel_cache: Mutex::new(None),
            characters,
            queue_tickets: queue::QueueTickets::default(),
        })
    }
}

fn uuid_hex(len: usize) -> String {
    uuid_v4().replace('-', "").chars().take(len).collect()
}

/// Region-free helpers matching app.py's Handler methods.
fn persona_from_path(path: &str) -> Option<String> {
    const PREFIX: &str = "/players/amzn1.";
    let bytes = path.as_bytes();
    let mut search = 0;
    while let Some(relative) = path[search..].find(PREFIX) {
        let match_start = search + relative;
        let run_start = match_start + PREFIX.len();
        let mut end = run_start;
        while let Some(byte) = bytes.get(end) {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-') {
                end += 1;
            } else {
                break;
            }
        }
        if end > run_start && bytes.get(end) == Some(&b'/') {
            let capture_start = match_start + "/players/".len();
            return Some(path[capture_start..end].to_owned());
        }
        search = match_start + 1;
        if search >= path.len() {
            break;
        }
    }
    None
}

fn request_persona(headers: &Headers, path: &str) -> Option<String> {
    persona_from_headers(headers).or_else(|| persona_from_path(path))
}

fn request_instance(headers: &Headers, path: &str) -> Option<i64> {
    if let Some(header) = headers.get("X-Azoth-Instance") {
        let trimmed = header.trim();
        if !trimmed.is_empty()
            && trimmed.chars().all(|c| c.is_ascii_digit())
            && let Ok(value) = trimmed.parse::<i64>()
            && value >= 1
        {
            return Some(value);
        }
    }
    let persona = request_persona(headers, path);
    instance_from_persona(persona.as_deref(), BasePersona::One)
}

fn content_headers(content_type: &str, length: usize) -> Vec<(String, String)> {
    vec![
        ("Content-Type".to_owned(), content_type.to_owned()),
        ("Content-Length".to_owned(), length.to_string()),
    ]
}

fn simple_response(status: u16, content_type: &str, body: Vec<u8>) -> Response {
    let headers = content_headers(content_type, body.len());
    Response::new(status, headers, body)
}

fn send_json(headers: &Headers, body: Vec<u8>, etag: String, max_age: u32) -> Response {
    if matches_if_none_match(headers.get("If-None-Match"), &etag) {
        return Response::new(304, vec![("ETag".to_owned(), etag)], Vec::new());
    }
    let mut response_headers = content_headers("application/json", body.len());
    response_headers.push(("ETag".to_owned(), etag));
    response_headers.push(("Cache-Control".to_owned(), format!("max-age={max_age}")));
    Response::new(200, response_headers, body)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AwsHeaders {
    None,
    RequestOnly,
    CloudFront,
}

fn aws_header_block(req_headers: &Headers, mode: AwsHeaders) -> Vec<(String, String)> {
    if mode == AwsHeaders::None {
        return Vec::new();
    }
    // Mirror the POST routes: aws-sdk-cpp correlates responses by the request
    // id, and the landing-screen GETs went out without one.
    let request_id = req_headers
        .get("X-Amzn-Requestid")
        .filter(|value| !value.is_empty())
        .map_or_else(|| format!("azoth-{}", uuid_hex(8)), str::to_owned);
    let cf_id = uuid_hex(16);
    let mut headers = vec![
        ("x-amzn-RequestId".to_owned(), request_id),
        (
            "x-amz-apigw-id".to_owned(),
            format!("azoth-apigw/{}", uuid_hex(8)),
        ),
    ];
    if mode == AwsHeaders::CloudFront {
        headers.push(("x-amz-cf-id".to_owned(), cf_id.clone()));
        headers.push(("x-amz-cf-pop".to_owned(), "FRA56-P3".to_owned()));
        headers.push(("x-cache".to_owned(), "Miss from cloudfront".to_owned()));
        headers.push((
            "via".to_owned(),
            format!("1.1 {cf_id}.cloudfront.net (CloudFront)"),
        ));
        headers.push(("age".to_owned(), "0".to_owned()));
    }
    headers
}

fn send_body_with_headers(
    req_headers: &Headers,
    body: Vec<u8>,
    status: u16,
    content_type: &str,
    mode: AwsHeaders,
) -> Response {
    let mut headers = content_headers(content_type, body.len());
    headers.extend(aws_header_block(req_headers, mode));
    Response::new(status, headers, body)
}

fn unknown_path_response(state: &State, req: &ParsedRequest, body: &[u8]) -> Response {
    state.metrics.hit("discovery");
    let n = state
        .discovery
        .dump(&req.method, &req.path, &req.headers, body);
    let doc = json!({
        "ok": false,
        "error": "unknown-path",
        "n": n,
        "path": req.path,
    });
    let payload = format!("{}\n", json::dumps(&doc)).into_bytes();
    simple_response(404, "application/json", payload)
}

fn send_and_record(
    state: &State,
    req: &ParsedRequest,
    key: &str,
    payload: Vec<u8>,
    content_type: &str,
    mode: AwsHeaders,
) -> Response {
    let response = send_body_with_headers(&req.headers, payload, 200, content_type, mode);
    state.metrics.hit(key);
    state
        .discovery
        .dump(&req.method, &req.path, &req.headers, &[]);
    println!(
        "[gw] {} {} -> {key} mock",
        req.method,
        redact::redact_path(&req.path)
    );
    response
}

fn try_special_game_mocks(state: &State, req: &ParsedRequest) -> Option<Response> {
    let method = &req.method;
    let path = &req.path;
    let headers = &req.headers;
    let discovery_dir = &state.cfg.discovery_dir;

    if worlds_list::is_worlds_list_path(path) {
        // ListWorlds: the landing screen's world list (Game.GetWorldList).
        let payload = worlds_list::worlds_list_response(discovery_dir, &state.registry_cache);
        return Some(send_and_record(
            state,
            req,
            "worlds:list",
            payload,
            "application/x-amz-json-1.1",
            AwsHeaders::CloudFront,
        ));
    }
    if getlogininfo::is_getlogininfo_path(path) {
        // aws-sdk-cpp JavelinGatewayService client: the deserializer only
        // accepts the x-amz-json content type (observed on its requests).
        let region = getlogininfo::region_from_headers(headers);
        let payload = getlogininfo::getlogininfo_response(
            discovery_dir,
            &state.registry_cache,
            region.as_deref(),
            request_instance(headers, path),
            &state.characters,
        );
        return Some(send_and_record(
            state,
            req,
            "getlogininfo",
            payload,
            "application/x-amz-json-1.1",
            AwsHeaders::CloudFront,
        ));
    }
    if getlogininfo::is_platform_user_code_path(path) {
        // Omni account-link code request: client POSTs {token, type:ags}
        // and expects a link code. 404 makes Omni log
        // 'AGS account link error ... code: 202'. Serve a stub code.
        let payload = b"{\"code\": \"AZOTH-PRIVATE\", \"statusCode\": 0}".to_vec();
        return Some(send_and_record(
            state,
            req,
            "platform:user-code",
            payload,
            "application/json",
            AwsHeaders::None,
        ));
    }
    let _ = method;
    None
}

/// Create and delete character routes that persist through `CharacterStore`.
fn character_mutation_response(
    state: &State,
    req: &ParsedRequest,
    body: &[u8],
) -> Option<Response> {
    let method = &req.method;
    let path = &req.path;
    let headers = &req.headers;
    if method == "POST"
        && let Some(world_id) = characters::world_id_from_create_path(path)
    {
        let instance = request_instance(headers, path);
        return Some(
            match characters::create_response(world_id, body, instance, &state.characters) {
                Ok(payload) => send_and_record(
                    state,
                    req,
                    "characters:create",
                    payload,
                    "application/json",
                    AwsHeaders::None,
                ),
                Err(message) => {
                    let doc = json!({"ok": false, "error": message});
                    simple_response(
                        400,
                        "application/json",
                        format!("{}\n", json::dumps(&doc)).into_bytes(),
                    )
                }
            },
        );
    }
    if method == "DELETE"
        && let Some(character_id) = characters::character_id_from_delete_path(path)
    {
        return Some(
            match characters::delete_response(&state.characters, character_id) {
                Ok(payload) => send_and_record(
                    state,
                    req,
                    "characters:delete",
                    payload,
                    "application/json",
                    AwsHeaders::None,
                ),
                Err(message) => {
                    let doc = json!({"ok": false, "error": message});
                    simple_response(
                        500,
                        "application/json",
                        format!("{}\n", json::dumps(&doc)).into_bytes(),
                    )
                }
            },
        );
    }
    None
}

/// Post-login game routes, shared by GET/HEAD/POST/PUT/DELETE dispatch.
fn try_game_mocks(state: &State, req: &ParsedRequest, body: &[u8]) -> Option<Response> {
    if let Some(response) = try_special_game_mocks(state, req) {
        return Some(response);
    }
    if let Some(response) = character_mutation_response(state, req, body) {
        return Some(response);
    }
    let method = &req.method;
    let path = &req.path;
    let headers = &req.headers;
    let discovery_dir = &state.cfg.discovery_dir;

    let (key, payload, content_type, mode) = if characters::is_characters_validator_path(path) {
        (
            "characters:validator",
            characters::characters_validator_response(discovery_dir),
            "application/json",
            AwsHeaders::None,
        )
    } else if characters::is_characters_path(path) {
        (
            "characters",
            characters::characters_response(
                discovery_dir,
                request_instance(headers, path),
                &state.characters,
            ),
            "application/json",
            AwsHeaders::None,
        )
    } else if privacy::is_privacy_path(path) {
        (
            "privacy",
            privacy::default_privacy_response(discovery_dir),
            "application/json",
            AwsHeaders::None,
        )
    } else if queue::is_queue_path(path) {
        let region = getlogininfo::region_from_headers(headers);
        let response = match queue::queue_response(
            discovery_dir,
            path,
            body,
            region.as_deref(),
            request_instance(headers, path),
            state.cfg.rep_address.as_deref(),
            &state.registry_cache,
            &state.characters,
            &state.queue_tickets,
        ) {
            Ok(payload) => send_and_record(
                state,
                req,
                "queue",
                payload,
                "application/json",
                AwsHeaders::None,
            ),
            Err(message) => {
                let doc = json!({"ok": false, "error": message});
                simple_response(
                    400,
                    "application/json",
                    format!("{}\n", json::dumps(&doc)).into_bytes(),
                )
            }
        };
        return Some(response);
    } else if entitlements::is_entitlements_sync_path(path) {
        (
            "entitlements:sync",
            entitlements::entitlements_sync_response(discovery_dir),
            "application/json",
            AwsHeaders::None,
        )
    } else if entitlements::is_entitlements_path(path) {
        (
            "entitlements",
            entitlements::entitlements_response(discovery_dir),
            "application/json",
            AwsHeaders::None,
        )
    } else if images::is_images_path(path) {
        let payload = images::images_response(discovery_dir);
        state.metrics.hit("images");
        println!(
            "[gw] {method} {} -> images placeholder",
            redact::redact_path(path)
        );
        return Some(simple_response(200, "image/dds", payload));
    } else {
        return None;
    };

    let response = send_and_record(state, req, key, payload, content_type, mode);
    Some(response)
}

fn route_get(state: &State, req: &ParsedRequest) -> Response {
    let method = &req.method;
    let path = &req.path;
    let headers = &req.headers;
    let discovery_dir = &state.cfg.discovery_dir;

    if path == "/healthz" || path == "/health" {
        state.metrics.hit("health");
        return simple_response(200, "application/json", b"{\"ok\":true}\n".to_vec());
    }
    if path == "/metrics" {
        state.metrics.hit("metrics");
        let body = state.metrics.snapshot();
        return simple_response(200, "application/json", body);
    }
    if let Some(cms_key) = cms::is_cms_path(path) {
        if cms_key == "motd" {
            // Registry-driven MOTD (hot-reloads with data/worlds.json).
            state.metrics.hit("cms:motd");
            let motd = registry::motd_body(discovery_dir, &state.registry_cache);
            let etag = etag_for(&motd);
            return send_json(headers, motd, etag, 60);
        }
        if let Some(doc) = state.cms.get(cms_key) {
            state.metrics.hit(&format!("cms:{cms_key}"));
            return send_json(headers, doc.body.clone(), doc.etag.clone(), 60);
        }
    }
    if channel::is_channel_path(path) {
        state.metrics.hit("channel");
        let (body, etag) = channel::channel_response(
            &state.channel_base,
            discovery_dir,
            &state.registry_cache,
            &state.channel_cache,
        );
        return send_json(headers, body, etag, 30);
    }
    if path == "/ping" {
        // Region latency probe: client GETs /ping on the DynamoDB host.
        return simple_response(
            200,
            "text/plain",
            b"healthy: dynamodb.eu-central-1.amazonaws.com".to_vec(),
        );
    }
    if s3::is_s3_path(path)
        && let Some(payload) = s3::s3_body(path)
    {
        state.metrics.hit("s3");
        println!(
            "[gw] {method} {} {}B -> s3 remoteCfg mock",
            redact::redact_path(path),
            payload.len()
        );
        return simple_response(200, "application/json", payload);
    }
    if credentials::is_credentials_path(path) {
        state.metrics.hit("omni:credentials");
        state.discovery.dump(method, path, headers, &[]);
        let persona = request_persona(headers, path);
        let payload = credentials::credentials_response(discovery_dir, persona);
        println!(
            "[gw] {method} {} -> omni credentials mock",
            redact::redact_path(path)
        );
        return send_body_with_headers(
            headers,
            payload,
            200,
            "application/json",
            AwsHeaders::RequestOnly,
        );
    }
    if let Some(response) = try_game_mocks(state, req, &[]) {
        return response;
    }
    unknown_path_response(state, req, &[])
}

fn route_post(state: &State, req: &ParsedRequest, body: &[u8]) -> Response {
    let method = &req.method;
    let path = &req.path;
    let headers = &req.headers;
    let discovery_dir = &state.cfg.discovery_dir;

    if omni::is_tokens_path(path) {
        state.metrics.hit("omni:tokens");
        state.discovery.dump(method, path, headers, body);
        let fallback_token = if body.is_empty() {
            None
        } else {
            json::parse_bytes(body).and_then(|parsed| {
                parsed
                    .get("fallbackToken")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
        };
        let announced = take_announced_login(discovery_dir).map(|n| n.to_string());
        let instance = state.identities.reserve(
            headers.get("X-Azoth-Instance").or(announced.as_deref()),
            fallback_token.as_deref(),
        );
        let payload = omni::tokens_response(discovery_dir, Some(instance));
        println!(
            "[gw] {method} {} {}B -> omni tokens mock (instance {instance})",
            redact::redact_path(path),
            body.len()
        );
        return send_body_with_headers(
            headers,
            payload,
            200,
            "application/json",
            AwsHeaders::RequestOnly,
        );
    }
    if credentials::is_credentials_path(path) {
        state.metrics.hit("omni:credentials");
        state.discovery.dump(method, path, headers, body);
        let persona = request_persona(headers, path);
        let payload = credentials::credentials_response(discovery_dir, persona);
        println!(
            "[gw] {method} {} {}B -> omni credentials mock",
            redact::redact_path(path),
            body.len()
        );
        return send_body_with_headers(
            headers,
            payload,
            200,
            "application/json",
            AwsHeaders::RequestOnly,
        );
    }
    if let Some(response) = try_game_mocks(state, req, body) {
        return response;
    }
    // Unknown POST/PUT/DELETE: dump + clean 404 until mocked.
    let n = {
        state.metrics.hit("discovery");
        state.discovery.dump(method, path, headers, body)
    };
    println!(
        "[gw] {method} {} {}B -> discovery #{n}",
        redact::redact_path(path),
        body.len()
    );
    let doc = json!({
        "ok": false,
        "error": "unknown-path",
        "n": n,
        "path": path,
    });
    let payload = format!("{}\n", json::dumps(&doc)).into_bytes();
    simple_response(404, "application/json", payload)
}

/// Dispatch one request. Unsupported methods get Python's 501 HTML error.
pub(crate) fn dispatch(state: &State, req: &ParsedRequest, body: &[u8]) -> Response {
    match req.method.as_str() {
        "GET" | "HEAD" => route_get(state, req),
        "POST" | "PUT" | "DELETE" => route_post(state, req, body),
        method => Response::error(
            501,
            &format!("Unsupported method ({})", python_repr(method)),
        ),
    }
}
