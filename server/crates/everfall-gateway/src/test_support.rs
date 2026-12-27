//! Test helpers: temporary directories, a minimal HTTP client and gateway launcher.

use std::fmt::Write as _;
use std::fs;
use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use base64::Engine as _;
use serde_json::{Value, json};

use crate::json;
use crate::server::GatewayHandle;
use crate::settings::{Config, TrafficConfig};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
pub(crate) struct TempDir {
    pub(crate) path: PathBuf,
}

impl TempDir {
    pub(crate) fn new(label: &str) -> Self {
        let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let base = option_env!("TEMP")
            .or(option_env!("TMP"))
            .map_or_else(|| PathBuf::from("."), PathBuf::from);
        let path = base.join(format!(
            "everfall-gateway-test-{}-{label}-{counter}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[derive(Debug)]
pub(crate) struct TestResponse {
    pub(crate) status: u16,
    pub(crate) reason: String,
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) body: Vec<u8>,
}

impl TestResponse {
    pub(crate) fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    pub(crate) fn json(&self) -> Value {
        json::parse_bytes(&self.body).expect("response is valid JSON")
    }
}

pub(crate) fn gateway_config(tmp: &TempDir) -> Config {
    let traffic = TrafficConfig {
        enabled: false,
        ..TrafficConfig::default()
    };
    Config {
        host: "127.0.0.1".to_owned(),
        port: 0,
        discovery_dir: tmp.path.join("discovery"),
        traffic,
        ..Config::default()
    }
}

pub(crate) fn start_gateway(config: Config) -> GatewayHandle {
    let gateway = crate::server::Gateway::bind(config).expect("bind gateway");
    gateway.spawn().expect("spawn gateway")
}

pub(crate) fn http_request(
    port: u16,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
) -> TestResponse {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect gateway");
    let mut request = format!("{method} {path} HTTP/1.1\r\n");
    if !headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("host"))
    {
        let _ = write!(request, "Host: 127.0.0.1:{port}\r\n");
    }
    let mut has_connection = false;
    for (name, value) in headers {
        if name.eq_ignore_ascii_case("connection") {
            has_connection = true;
        }
        let _ = write!(request, "{name}: {value}\r\n");
    }
    if let Some(body) = body {
        let _ = write!(request, "Content-Length: {}\r\n", body.len());
    }
    if !has_connection {
        request.push_str("Connection: close\r\n");
    }
    request.push_str("\r\n");
    stream.write_all(request.as_bytes()).expect("write request");
    if let Some(body) = body {
        stream.write_all(body).expect("write body");
    }
    let mut response = Vec::new();
    let mut chunk = [0_u8; 4096];
    loop {
        let read = stream.read(&mut chunk);
        // An auth failure closes before reading the body; Windows may reset
        // after sending the response, which is still a complete response.
        if let Err(error) = &read
            && error.kind() == std::io::ErrorKind::ConnectionReset
        {
            break;
        }
        let count = read.expect("read response");
        if count == 0 {
            break;
        }
        response.extend_from_slice(&chunk[..count]);
    }
    parse_response(&response)
}

pub(crate) fn parse_response(raw: &[u8]) -> TestResponse {
    let split = raw
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .expect("response header separator");
    let head = String::from_utf8_lossy(&raw[..split]);
    let body = raw[split + 4..].to_vec();
    let mut lines = head.split("\r\n");
    let status_line = lines.next().expect("status line");
    let mut status_parts = status_line.splitn(3, ' ');
    let _version = status_parts.next();
    let status = status_parts
        .next()
        .expect("status code")
        .parse::<u16>()
        .expect("numeric status");
    let reason = status_parts.next().unwrap_or("").to_owned();
    let mut headers = Vec::new();
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            headers.push((name.to_owned(), value.trim().to_owned()));
        }
    }
    TestResponse {
        status,
        reason,
        headers,
        body,
    }
}

pub(crate) fn parse_json(body: &[u8]) -> Value {
    json::parse_bytes(body).expect("valid JSON body")
}

pub(crate) fn make_token(subject: &str) -> String {
    let header = json!({"alg": "none", "typ": "JWT"});
    let payload = json!({"sub": subject});
    let encode = |value: &Value| {
        base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(json::dumps_compact(value).as_bytes())
    };
    format!("{}.{}.", encode(&header), encode(&payload))
}

pub(crate) fn write_file(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::write(path, bytes).expect("write test file");
}
