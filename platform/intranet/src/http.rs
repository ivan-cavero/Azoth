//! A small HTTP server for this computer: one request per connection, GET and HEAD only.

use std::{
    borrow::Cow,
    io::{self, BufRead, BufReader, Read, Write},
    net::TcpStream,
    time::Duration,
};

/// A browser sends a few hundred bytes.
const LONGEST_HEAD: u64 = 16 * 1024;
/// Browsers open connections that they may never use.
const PATIENCE: Duration = Duration::from_secs(10);

/// The page can load only what this site sends, and no other site can frame or embed it.
const PROTECTION: &str = "Content-Security-Policy: default-src 'none'; connect-src 'self'; style-src 'self'; \
    script-src 'self'; img-src 'self'; font-src 'self'; form-action 'self'; base-uri 'none'; \
    frame-ancestors 'none'\r\n\
    X-Content-Type-Options: nosniff\r\n\
    Referrer-Policy: no-referrer\r\n\
    Cross-Origin-Resource-Policy: same-origin\r\n";

/// The address a browser asked for, with its escapes undone.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Request {
    /// What stands between the slashes. A page is found by comparing these with names the
    /// site knows; they never become a path on the disk.
    pub(crate) path: Vec<String>,
    query: Vec<(String, String)>,
}

impl Request {
    pub(crate) fn parse(target: &str) -> Option<Self> {
        let target = target.split('#').next()?;
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let path = path.strip_prefix('/')?;
        let path = path.strip_suffix('/').unwrap_or(path);
        let path = if path.is_empty() {
            Vec::new()
        } else {
            path.split('/').map(unescape).collect::<Option<_>>()?
        };
        let query = query
            .split('&')
            .filter(|pair| !pair.is_empty())
            .map(|pair| {
                let pair = pair.replace('+', " ");
                let (name, value) = pair.split_once('=').unwrap_or((&pair, ""));
                Some((unescape(name)?, unescape(value)?))
            })
            .collect::<Option<_>>()?;
        Some(Self { path, query })
    }

    /// The value of a query parameter, empty when it is not there.
    pub(crate) fn value(&self, name: &str) -> &str {
        self.query
            .iter()
            .find(|(known, _)| known == name)
            .map_or("", |(_, value)| value.trim())
    }
}

/// Undoes `%2F`. Text that is not UTF-8 or that has control characters is no name here.
fn unescape(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((first, after)) = rest.split_first() {
        if *first == b'%' {
            let digits = str::from_utf8(after.get(..2)?).ok()?;
            bytes.push(u8::from_str_radix(digits, 16).ok()?);
            rest = &after[2..];
        } else {
            bytes.push(*first);
            rest = after;
        }
    }
    String::from_utf8(bytes)
        .ok()
        .filter(|text| !text.contains(char::is_control))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Status {
    Ok,
    Moved,
    BadRequest,
    Forbidden,
    NotFound,
    WrongMethod,
    Failed,
}

impl Status {
    const fn line(self) -> &'static str {
        match self {
            Self::Ok => "200 OK",
            Self::Moved => "308 Permanent Redirect",
            Self::BadRequest => "400 Bad Request",
            Self::Forbidden => "403 Forbidden",
            Self::NotFound => "404 Not Found",
            Self::WrongMethod => "405 Method Not Allowed",
            Self::Failed => "500 Internal Server Error",
        }
    }
}

/// How long a browser may keep what it got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Keep {
    /// Ask again on every load, so an edited record shows.
    Never,
    /// Fonts and pictures, which change with the program.
    Week,
}

#[derive(Debug)]
pub(crate) struct Response {
    pub(crate) status: Status,
    kind: &'static str,
    keep: Keep,
    /// Where the page is now, for `Status::Moved`.
    location: &'static str,
    pub(crate) body: Cow<'static, [u8]>,
}

impl Response {
    pub(crate) fn page(status: Status, markup: String) -> Self {
        Self {
            status,
            kind: "text/html; charset=utf-8",
            keep: Keep::Never,
            location: "",
            body: Cow::Owned(markup.into_bytes()),
        }
    }

    pub(crate) fn text(status: Status, message: &'static str) -> Self {
        Self {
            status,
            ..Self::file("text/plain; charset=utf-8", Keep::Never, message.as_bytes())
        }
    }

    pub(crate) fn file(kind: &'static str, keep: Keep, body: &'static [u8]) -> Self {
        Self {
            status: Status::Ok,
            kind,
            keep,
            location: "",
            body: Cow::Borrowed(body),
        }
    }

    /// A file read from the disk at request time, such as an item icon.
    pub(crate) fn owned_file(kind: &'static str, keep: Keep, body: Vec<u8>) -> Self {
        Self {
            status: Status::Ok,
            kind,
            keep,
            location: "",
            body: Cow::Owned(body),
        }
    }

    /// A JSON document. `Value` always encodes, so the error text is unreachable.
    pub(crate) fn json(status: Status, value: &serde_json::Value) -> Self {
        let body = serde_json::to_vec(value)
            .unwrap_or_else(|_| b"{\"error\":\"cannot encode JSON\"}".to_vec());
        Self {
            status,
            kind: "application/json; charset=utf-8",
            keep: Keep::Never,
            location: "",
            body: Cow::Owned(body),
        }
    }

    /// A generated text document, such as `llms.txt`.
    pub(crate) fn text_file(kind: &'static str, status: Status, text: String) -> Self {
        Self {
            status,
            kind,
            keep: Keep::Never,
            location: "",
            body: Cow::Owned(text.into_bytes()),
        }
    }

    pub(crate) fn moved(location: &'static str) -> Self {
        Self {
            location,
            ..Self::text(Status::Moved, "")
        }
    }

    fn head(&self) -> String {
        let extra = match self.status {
            Status::Moved => format!("Location: {}\r\n", self.location),
            Status::WrongMethod => "Allow: GET, HEAD\r\n".to_owned(),
            _ => String::new(),
        };
        format!(
            "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: {}\r\n\
             Connection: close\r\n{PROTECTION}{extra}\r\n",
            self.status.line(),
            self.kind,
            self.body.len(),
            match self.keep {
                Keep::Never => "no-cache",
                Keep::Week => "max-age=604800",
            },
        )
    }
}

/// The parts of a request that decide the answer.
#[derive(Debug, Default)]
struct Head {
    method: String,
    target: String,
    host: String,
}

/// Reads one request and answers it.
pub(crate) fn serve(
    stream: &TcpStream,
    port: u16,
    answer: impl FnOnce(&Request) -> Response,
) -> io::Result<()> {
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    let Some(head) = read_head(&mut BufReader::new(stream.take(LONGEST_HEAD)))? else {
        return Ok(());
    };
    let response = respond(&head, port, answer);
    let mut out = stream;
    out.write_all(response.head().as_bytes())?;
    if head.method != "HEAD" {
        out.write_all(&response.body)?;
    }
    out.flush()
}

fn respond(head: &Head, port: u16, answer: impl FnOnce(&Request) -> Response) -> Response {
    // A page elsewhere can point its own domain at this computer and read the answers. The
    // browser then still sends that domain as the host.
    let is_ours = [format!("127.0.0.1:{port}"), format!("localhost:{port}")].contains(&head.host);
    if !is_ours {
        return Response::text(
            Status::Forbidden,
            "This site answers only to its own address.",
        );
    }
    if head.method != "GET" && head.method != "HEAD" {
        return Response::text(Status::WrongMethod, "This site is read only.");
    }
    match Request::parse(&head.target) {
        Some(request) => answer(&request),
        None => Response::text(Status::BadRequest, "This address cannot be read."),
    }
}

/// Reads up to the empty line. Nothing comes back for a connection that sent no request.
fn read_head(input: &mut impl BufRead) -> io::Result<Option<Head>> {
    let mut head = Head::default();
    let mut line = Vec::new();
    let mut is_first = true;
    loop {
        line.clear();
        input.read_until(b'\n', &mut line)?;
        let Some(text) = line.strip_suffix(b"\n") else {
            return Ok(None);
        };
        let text = String::from_utf8_lossy(text);
        let text = text.trim_end_matches('\r');
        if is_first {
            let mut words = text.split(' ');
            words
                .next()
                .unwrap_or_default()
                .clone_into(&mut head.method);
            words
                .next()
                .unwrap_or_default()
                .clone_into(&mut head.target);
            is_first = false;
        } else if text.is_empty() {
            return Ok(Some(head));
        } else if let Some((name, value)) = text.split_once(':')
            && name.eq_ignore_ascii_case("host")
        {
            head.host = value.trim().to_ascii_lowercase();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(text: &str) -> Option<String> {
        let head = read_head(&mut text.as_bytes()).unwrap()?;
        let response = respond(&head, 8095, |request| {
            Response::page(Status::Ok, format!("{:?}", request.path))
        });
        Some(format!(
            "{} {}",
            response.status.line(),
            String::from_utf8_lossy(&response.body)
        ))
    }

    #[test]
    fn it_answers_only_to_its_own_address() {
        let to = |host: &str| ask(&format!("GET / HTTP/1.1\r\nHost: {host}\r\n\r\n")).unwrap();
        assert_eq!(to("127.0.0.1:8095"), "200 OK []");
        assert_eq!(to("localhost:8095"), "200 OK []");
        for other in [
            "evil.example",
            "127.0.0.1",
            "127.0.0.1:80",
            "localhost.evil.example:8095",
        ] {
            assert!(to(other).starts_with("403"), "{other}");
        }
        assert!(ask("GET / HTTP/1.1\r\n\r\n").unwrap().starts_with("403"));
    }

    #[test]
    fn it_only_reads() {
        for method in ["POST", "PUT", "DELETE", "OPTIONS", "get"] {
            let answer = ask(&format!(
                "{method} / HTTP/1.1\r\nHost: localhost:8095\r\n\r\n"
            ));
            assert!(answer.unwrap().starts_with("405"), "{method}");
        }
    }

    #[test]
    fn a_request_that_never_ends_gets_no_answer() {
        assert_eq!(ask(""), None);
        assert_eq!(ask("GET / HTTP/1.1\r\nHost: localhost:8095\r\n"), None);
    }

    #[test]
    fn an_address_is_split_and_then_unescaped() {
        let request =
            Request::parse("/documents/docs%2Fx/a%20b.md/?q=%3Cb%3E+c&all=1#top").unwrap();
        assert_eq!(request.path, ["documents", "docs/x", "a b.md"]);
        assert_eq!(request.value("q"), "<b> c");
        assert_eq!(request.value("all"), "1");
        assert_eq!(request.value("none"), "");
        assert_eq!(Request::parse("/").unwrap().path.len(), 0);
        for wrong in [
            "",
            "x",
            "http://evil.example/",
            "/%",
            "/%2",
            "/%zz",
            "/%ff",
            "/a%00b",
        ] {
            assert_eq!(Request::parse(wrong), None, "{wrong}");
        }
    }
}
