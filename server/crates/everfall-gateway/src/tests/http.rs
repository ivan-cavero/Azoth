use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::TcpStream;

use crate::test_support::{
    TempDir, gateway_config, http_request, parse_json, parse_response, start_gateway,
};

#[test]
fn head_returns_headers_and_no_body() {
    let tmp = TempDir::new("head");
    let server = start_gateway(gateway_config(&tmp));
    let port = server.addr().port();
    let response = http_request(port, "HEAD", "/healthz", &[], None);
    assert_eq!(response.status, 200);
    assert_eq!(response.header("Content-Type"), Some("application/json"));
    assert_eq!(response.header("Content-Length"), Some("12"));
    assert!(response.body.is_empty());
    let channel = http_request(port, "HEAD", "/STEAM_APP_ID.1063730.json", &[], None);
    assert_eq!(channel.status, 200);
    assert!(channel.header("ETag").is_some());
    assert!(channel.header("Content-Length").is_some());
    assert!(channel.body.is_empty());
    let unknown = http_request(port, "HEAD", "/unknown/head", &[], None);
    assert_eq!(unknown.status, 404);
    assert!(unknown.body.is_empty());
    assert!(unknown.header("Content-Length").is_some());
}

#[test]
fn unsupported_method_is_python_501_html() {
    let tmp = TempDir::new("method");
    let server = start_gateway(gateway_config(&tmp));
    let response = http_request(server.addr().port(), "PATCH", "/whatever", &[], None);
    assert_eq!(response.status, 501);
    assert_eq!(response.reason, "Unsupported method ('PATCH')");
    assert_eq!(response.header("Connection"), Some("close"));
    assert_eq!(
        response.header("Content-Type"),
        Some("text/html;charset=utf-8")
    );
    let text = String::from_utf8_lossy(&response.body);
    assert!(text.starts_with("<!DOCTYPE HTML>"));
    assert!(text.contains("<p>Error code: 501</p>"));
    assert!(text.contains("<p>Message: Unsupported method ('PATCH').</p>"));
    assert!(text.contains("501 - Server does not support this operation."));
    assert_eq!(
        response.header("Content-Length"),
        Some(response.body.len().to_string().as_str())
    );
    let lower = http_request(server.addr().port(), "get", "/healthz", &[], None);
    assert_eq!(lower.status, 501);
    assert_eq!(lower.reason, "Unsupported method ('get')");
}

#[test]
fn post_root_is_unknown_not_dynamodb() {
    let tmp = TempDir::new("post-root");
    let server = start_gateway(gateway_config(&tmp));
    let response = http_request(
        server.addr().port(),
        "POST",
        "/",
        &[("Content-Type", "application/json")],
        Some(b"{}"),
    );
    assert_eq!(response.status, 404);
    assert_eq!(response.json()["error"], "unknown-path");
}

#[test]
fn keep_alive_serves_two_requests_on_one_connection() {
    let tmp = TempDir::new("keepalive");
    let server = start_gateway(gateway_config(&tmp));
    let port = server.addr().port();
    let stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    let mut writer = stream.try_clone().expect("clone");
    let mut reader = BufReader::new(stream);
    for _ in 0..2 {
        writer
            .write_all(b"GET /healthz HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
            .expect("write request");
        writer.flush().expect("flush");
        let response = read_response(&mut reader);
        assert_eq!(response.status, 200);
        assert_eq!(parse_json(&response.body)["ok"], true);
    }
    writer
        .write_all(b"GET /healthz HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
        .expect("write closing request");
    let closing = read_response(&mut reader);
    assert_eq!(closing.status, 200);
    let mut extra = [0u8; 1];
    assert_eq!(std::io::Read::read(&mut reader, &mut extra).unwrap_or(0), 0);
}

fn read_response(reader: &mut BufReader<TcpStream>) -> crate::test_support::TestResponse {
    let mut raw = Vec::new();
    loop {
        let mut line = Vec::new();
        let count = reader
            .read_until(b'\n', &mut line)
            .expect("read header line");
        assert!(count > 0, "unexpected EOF");
        raw.extend_from_slice(&line);
        if line == b"\r\n" || line == b"\n" {
            break;
        }
    }
    let head_text = String::from_utf8_lossy(&raw).into_owned();
    let length = head_text
        .split("\r\n")
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("content-length")
                .then(|| value.trim().parse::<usize>().unwrap_or(0))
        })
        .unwrap_or(0);
    let mut body = vec![0u8; length];
    if !body.is_empty() {
        reader.read_exact(&mut body).expect("read body");
    }
    raw.extend_from_slice(&body);
    parse_response(&raw)
}

#[test]
fn malformed_request_line_gets_400_html() {
    let tmp = TempDir::new("malformed");
    let server = start_gateway(gateway_config(&tmp));
    let port = server.addr().port();
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream.write_all(b"BOGUS\r\n\r\n").expect("write");
    let mut raw = Vec::new();
    std::io::Read::read_to_end(&mut stream, &mut raw).expect("read");
    let response = parse_response(&raw);
    assert_eq!(response.status, 400);
    assert_eq!(response.reason, "Bad request syntax ('BOGUS')");
    assert!(String::from_utf8_lossy(&response.body).contains("Error code: 400"));
}

#[test]
fn request_line_without_newline_is_refused_at_the_limit() {
    let tmp = TempDir::new("long-line");
    let server = start_gateway(gateway_config(&tmp));
    let mut stream = TcpStream::connect(("127.0.0.1", server.addr().port())).expect("connect");
    // One byte past the 65,536 limit, with the connection left open.
    stream.write_all(&vec![b'A'; 65_537]).expect("write");
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).expect("read");
    assert_eq!(parse_response(&raw).status, 414);
}

#[test]
fn oversized_declared_body_is_refused_before_reading_it() {
    let tmp = TempDir::new("big-body");
    let server = start_gateway(gateway_config(&tmp));
    let mut stream = TcpStream::connect(("127.0.0.1", server.addr().port())).expect("connect");
    stream
        .write_all(b"POST / HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 67108865\r\n\r\n")
        .expect("write");
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).expect("read");
    let response = parse_response(&raw);
    assert_eq!(response.status, 413);
    assert_eq!(response.header("Connection"), Some("close"));
}
