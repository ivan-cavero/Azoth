//! Blocking HTTP/1.1 primitives for the loopback gateway.
//!
//! The wire version is always HTTP/1.1: Amazon responds HTTP/1.1 and
//! aws-sdk-cpp (WinHTTP) discards bodies of a 200 HTTP/1.0 response.
//!
//! Caddy handles TLS in front and the client count is small, so a std thread per
//! connection with exact header/status control is simpler and more faithful to
//! the Python BaseHTTPRequestHandler than tiny_http (unmaintained since 2022,
//! and its chunked HEAD handling differs).

use std::io::{self, BufRead, Read, Write};

use crate::timefmt::http_date_now;

/// Ordered request headers with case-insensitive lookup.
#[derive(Debug, Clone, Default)]
pub(crate) struct Headers {
    entries: Vec<(String, String)>,
}

impl Headers {
    pub(crate) fn push(&mut self, name: String, value: String) {
        self.entries.push((name, value));
    }

    /// First header with this name (ASCII case-insensitive).
    pub(crate) fn get(&self, name: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    pub(crate) fn entries(&self) -> &[(String, String)] {
        &self.entries
    }
}

/// Parsed request version, only 1.0 and 1.1 reach routing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct HttpVersion {
    pub(crate) major: u64,
    pub(crate) minor: u64,
}

impl HttpVersion {
    pub(crate) fn at_least_1_1(self) -> bool {
        self.major > 1 || (self.major == 1 && self.minor >= 1)
    }

    pub(crate) fn at_least_2(self) -> bool {
        self.major >= 2
    }
}

/// One parsed request line and header block (body is read by the server for
/// POST/PUT/DELETE, as Python's do_POST does).
#[derive(Debug)]
pub(crate) struct ParsedRequest {
    pub(crate) method: String,
    pub(crate) path: String,
    pub(crate) version: HttpVersion,
    pub(crate) headers: Headers,
}

/// Result of reading a request head from a keep-alive connection.
#[derive(Debug)]
pub(crate) enum ReadOutcome {
    /// Clean EOF or empty request line; close silently.
    Eof,
    /// A request head to dispatch.
    Request(ParsedRequest),
    /// A Python-style error response to write, then close.
    Error(Response),
}

/// Response before the server prepends Server and Date.
#[derive(Debug)]
pub(crate) struct Response {
    pub(crate) status: u16,
    pub(crate) reason: Option<String>,
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) body: Vec<u8>,
    pub(crate) close_after: bool,
}

impl Response {
    pub(crate) fn new(status: u16, headers: Vec<(String, String)>, body: Vec<u8>) -> Self {
        Self {
            status,
            reason: None,
            headers,
            body,
            close_after: false,
        }
    }

    /// Python BaseHTTPRequestHandler.send_error body and headers.
    pub(crate) fn error(code: u16, message: &str) -> Self {
        Self::error_with_explain(code, message, None)
    }

    pub(crate) fn error_with_explain(code: u16, message: &str, explain: Option<&str>) -> Self {
        let (_, long_message) = status_text(code);
        let explain = explain.unwrap_or(long_message);
        let escaped_message = html_escape(message);
        let escaped_explain = html_escape(explain);
        let body = format!(
            "<!DOCTYPE HTML>\n<html lang=\"en\">\n    <head>\n        <meta charset=\"utf-8\">\n        <style type=\"text/css\">\n            :root {{\n                color-scheme: light dark;\n            }}\n        </style>\n        <title>Error response</title>\n    </head>\n    <body>\n        <h1>Error response</h1>\n        <p>Error code: {code}</p>\n        <p>Message: {escaped_message}.</p>\n        <p>Error code explanation: {code} - {escaped_explain}.</p>\n    </body>\n</html>\n"
        )
        .into_bytes();
        let headers = vec![
            ("Connection".to_owned(), "close".to_owned()),
            (
                "Content-Type".to_owned(),
                "text/html;charset=utf-8".to_owned(),
            ),
            ("Content-Length".to_owned(), body.len().to_string()),
        ];
        Self {
            status: code,
            reason: Some(message.to_owned()),
            headers,
            body,
            close_after: true,
        }
    }
}

fn status_text(code: u16) -> (&'static str, &'static str) {
    match code {
        400 => ("Bad Request", "Bad request syntax or unsupported method"),
        404 => ("Not Found", "Nothing matches the given URI"),
        413 => ("Content Too Large", "Content is too large"),
        414 => ("URI Too Long", "URI is too long"),
        431 => (
            "Request Header Fields Too Large",
            "The server is unwilling to process the request because its header fields are too large",
        ),
        501 => ("Not Implemented", "Server does not support this operation"),
        505 => ("HTTP Version Not Supported", "Cannot fulfill request"),
        200 => ("OK", "Request fulfilled, document follows"),
        304 => ("Not Modified", "Document has not changed since given time"),
        500 => ("Internal Server Error", "Server got itself in trouble"),
        _ => ("", ""),
    }
}

fn reason_phrase(response: &Response) -> String {
    if let Some(reason) = &response.reason {
        return reason.clone();
    }
    status_text(response.status).0.to_owned()
}

fn html_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(character),
        }
    }
    out
}

/// Write one full response. HEAD suppresses the body (headers stay complete),
/// matching the Python handler's explicit `command != "HEAD"` checks.
pub(crate) fn write_response(
    writer: &mut impl Write,
    response: &Response,
    method: &str,
) -> io::Result<()> {
    let mut head = Vec::with_capacity(256);
    use std::io::Write as _;
    // Always HTTP/1.1: see the module documentation.
    let _ = write!(
        head,
        "HTTP/1.1 {} {}\r\n",
        response.status,
        reason_phrase(response)
    );
    head.extend_from_slice(b"Server: AzothGateway/0.1\r\n");
    let date = http_date_now();
    head.extend_from_slice(format!("Date: {date}\r\n").as_bytes());
    for (name, value) in &response.headers {
        head.extend_from_slice(format!("{name}: {value}\r\n").as_bytes());
    }
    head.extend_from_slice(b"\r\n");
    writer.write_all(&head)?;
    if method != "HEAD" && !response.body.is_empty() {
        writer.write_all(&response.body)?;
    }
    writer.flush()
}

/// Unit separator helper for Python repr used in error reasons.
pub(crate) fn python_repr(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::new();
    out.push(quote);
    for character in text.chars() {
        match character {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 0x20 || (c as u32) == 0x7f => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\x{:02x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| b as char).collect()
}

const MAX_LINE: usize = 65_536;
const MAX_HEADERS: usize = 100;

/// Read one line, stopping one byte past [`MAX_LINE`] so that a peer that never
/// sends a newline cannot grow the buffer without limit.
fn read_line(reader: &mut impl BufRead, line: &mut Vec<u8>) -> io::Result<usize> {
    reader
        .by_ref()
        .take(MAX_LINE as u64 + 1)
        .read_until(b'\n', line)
}

/// Read request line and headers. Mirrors the Python handler's parse_request
/// error paths closely enough for malformed and unsupported requests.
pub(crate) fn read_request_head(reader: &mut impl BufRead) -> io::Result<ReadOutcome> {
    let mut raw = Vec::new();
    let count = read_line(reader, &mut raw)?;
    if count == 0 {
        return Ok(ReadOutcome::Eof);
    }
    if raw.len() > MAX_LINE {
        return Ok(ReadOutcome::Error(Response::error(414, "Line too long")));
    }
    let line = latin1(&raw).trim_end_matches(['\r', '\n']).to_owned();
    let words: Vec<&str> = line.split_whitespace().collect();
    if words.is_empty() {
        return Ok(ReadOutcome::Eof);
    }
    let mut version = HttpVersion { major: 0, minor: 9 };
    if words.len() >= 3 {
        let raw_version = words[words.len() - 1];
        let Some(base) = raw_version.strip_prefix("HTTP/") else {
            return Ok(ReadOutcome::Error(Response::error(
                400,
                &format!("Bad request version ({})", python_repr(raw_version)),
            )));
        };
        let parts: Vec<&str> = base.split('.').collect();
        let parsed = if parts.len() == 2
            && parts
                .iter()
                .all(|p| !p.is_empty() && p.len() <= 10 && p.chars().all(|c| c.is_ascii_digit()))
        {
            Some((parts[0].parse::<u64>(), parts[1].parse::<u64>()))
        } else {
            None
        };
        let Some((major, minor)) = parsed.and_then(|(a, b)| Some((a.ok()?, b.ok()?))) else {
            return Ok(ReadOutcome::Error(Response::error(
                400,
                &format!("Bad request version ({})", python_repr(raw_version)),
            )));
        };
        version = HttpVersion { major, minor };
        if version.at_least_2() {
            return Ok(ReadOutcome::Error(Response::error(
                505,
                &format!("Invalid HTTP version ({base})"),
            )));
        }
    }
    if !(2..=3).contains(&words.len()) {
        return Ok(ReadOutcome::Error(Response::error(
            400,
            &format!("Bad request syntax ({})", python_repr(&line)),
        )));
    }
    let command = words[0].to_owned();
    let mut path = words[1].to_owned();
    if words.len() == 2 {
        return Ok(ReadOutcome::Error(Response::error(
            400,
            &format!("Bad HTTP/0.9 request type ({})", python_repr(&command)),
        )));
    }
    if path.starts_with("//") {
        path = format!("/{}", path.trim_start_matches('/'));
    }
    let mut headers = Headers::default();
    loop {
        let mut header_line = Vec::new();
        let count = read_line(reader, &mut header_line)?;
        if count == 0 {
            return Ok(ReadOutcome::Error(Response::error(
                400,
                "Bad request syntax",
            )));
        }
        if header_line.len() > MAX_LINE {
            return Ok(ReadOutcome::Error(Response::error(431, "Line too long")));
        }
        let text = latin1(&header_line)
            .trim_end_matches(['\r', '\n'])
            .to_owned();
        if text.is_empty() {
            break;
        }
        if headers.entries.len() >= MAX_HEADERS {
            return Ok(ReadOutcome::Error(Response::error(431, "Too many headers")));
        }
        if let Some((name, value)) = text.split_once(':') {
            let name = name.trim();
            if name.is_empty() {
                continue;
            }
            let value = value.trim();
            headers.push(name.to_owned(), value.to_owned());
        }
    }
    Ok(ReadOutcome::Request(ParsedRequest {
        method: command,
        path,
        version,
        headers,
    }))
}
