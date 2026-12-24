//! Host roles, URLs and interesting-host checks without a regex dependency.

/// Known endpoint host roles.
pub(crate) const ENDPOINT_ROLES: &[(&str, &str)] = &[
    ("d2c74t4zimux3r.cloudfront.net", "channel-config"),
    ("tokenservice.amazongames.com", "omni-tokens"),
    ("prod.newworld.com", "nw-token-legacy"),
    ("d1w0bfy6smo4d1.cloudfront.net", "gateway-cf-eu"),
    ("d2oeuvxi3kfsrw.cloudfront.net", "gateway-cf-us-east"),
    ("d3bj4csovi1fe8.cloudfront.net", "gateway-cf-us-west"),
    ("d1cjlmzk0xrm0z.cloudfront.net", "gateway-cf-sa-east"),
    ("de4mfzk9wkelz.cloudfront.net", "gateway-cf-ap-se"),
    ("d1hkbwzm1bktgo.cloudfront.net", "cms"),
    ("client.content-service.amazongames.com", "cms-images"),
    ("client.entitlementservice.amazongames.com", "entitlements"),
    ("client.catalogservice.amazongames.com", "catalog"),
    (
        "client.agsprivacysettingsservice.amazongames.com",
        "privacy",
    ),
    (
        "ags-javelin-remote-config.s3.amazonaws.com",
        "remote-config-s3",
    ),
];

const KNOWN_HOSTS: &[&str] = &[
    "d2c74t4zimux3r.cloudfront.net",
    "d1w0bfy6smo4d1.cloudfront.net",
    "d2oeuvxi3kfsrw.cloudfront.net",
    "d3bj4csovi1fe8.cloudfront.net",
    "d1cjlmzk0xrm0z.cloudfront.net",
    "de4mfzk9wkelz.cloudfront.net",
    "d1hkbwzm1bktgo.cloudfront.net",
    "tokenservice.amazongames.com",
    "prod.newworld.com",
    "client.content-service.amazongames.com",
    "client.entitlementservice.amazongames.com",
    "client.catalogservice.amazongames.com",
    "client.agsprivacysettingsservice.amazongames.com",
    "ags-javelin-remote-config.s3.amazonaws.com",
];

const INTERESTING_DOMAINS: &[&str] = &[
    "cloudfront.net",
    "amazonaws.com",
    "amazongames.com",
    "amazon.com",
    "newworld.com",
    "vivox.com",
    "steamcommunity.com",
    "steampowered.com",
    "epicgames.com",
    "easyanticheat.net",
];

/// Role for a hostname (lower-cases and drops a trailing port).
#[must_use]
pub(crate) fn role_for_host(host: &str) -> &'static str {
    let lower = host.to_lowercase();
    let host_only = lower.split(':').next().unwrap_or("");
    if let Some((_, role)) = ENDPOINT_ROLES.iter().find(|(h, _)| *h == host_only) {
        return role;
    }
    if host_only.contains("execute-api") && host_only.contains("amazonaws.com") {
        "api-gateway"
    } else if host_only.contains("cloudfront.net") {
        "cloudfront-unknown"
    } else if host_only.contains("vivox.com") {
        "voice-vivox"
    } else if host_only.contains("steampowered.com") || host_only.contains("steamcommunity.com") {
        "steam"
    } else if host_only.contains("easyanticheat") || host_only.contains("eac-cdn") {
        "eac-backend"
    } else {
        "unknown"
    }
}

/// Case-insensitive match against the capture kit's interesting hosts.
#[must_use]
pub(crate) fn interesting_host(name: &str) -> bool {
    let lower = name.to_lowercase();
    INTERESTING_DOMAINS.iter().any(|d| lower.contains(d))
}

/// DNS names kept by the watcher: interesting regex or a known host substring.
#[must_use]
pub(crate) fn is_watched_dns_name(name: &str) -> bool {
    interesting_host(name)
        || KNOWN_HOSTS
            .iter()
            .any(|h| name.ends_with(h) || name.contains(h))
}

fn is_url_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric()
        || matches!(
            byte,
            b'.' | b'_'
                | b'~'
                | b':'
                | b'/'
                | b'?'
                | b'#'
                | b'['
                | b']'
                | b'@'
                | b'!'
                | b'$'
                | b'&'
                | b'\''
                | b'('
                | b')'
                | b'*'
                | b'+'
                | b','
                | b';'
                | b'='
                | b'%'
                | b'-'
        )
}

/// All `https?://[A-Za-z0-9._~:/?#\[\]@!$&'()*+,;=%\-]+` matches in order.
#[must_use]
pub(crate) fn find_urls(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let prefix_len = if bytes[i..].starts_with(b"https://") {
            8
        } else if bytes[i..].starts_with(b"http://") {
            7
        } else {
            0
        };
        if prefix_len == 0 {
            i += 1;
            continue;
        }
        let content_start = i + prefix_len;
        let mut end = content_start;
        while end < bytes.len() && is_url_char(bytes[end]) {
            end += 1;
        }
        if end > content_start {
            out.push(text[i..end].to_string());
            i = end;
        } else {
            i += 1;
        }
    }
    out
}

/// First URL in text, or an empty string.
#[must_use]
pub(crate) fn first_url(text: &str) -> String {
    find_urls(text).into_iter().next().unwrap_or_default()
}

/// The host part of a URL the Python watcher took with `u.split("/")[2]`.
#[must_use]
pub(crate) fn naive_url_host(url: &str) -> String {
    if let Some((_, after)) = url.split_once("://") {
        after.split('/').next().unwrap_or("").to_string()
    } else {
        String::new()
    }
}

/// Parse netloc and path like Python `urllib.parse.urlparse` for http(s) URLs.
#[derive(Debug, Clone, Default)]
pub(crate) struct ParsedUrl {
    pub netloc: String,
    pub path: String,
}

/// Minimal urlsplit for the <scheme://netloc/path> shape used by the catalogs.
#[must_use]
pub(crate) fn parse_url(url: &str) -> ParsedUrl {
    let Some((_, rest)) = url.split_once("://") else {
        return ParsedUrl::default();
    };
    let netloc_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let netloc = rest[..netloc_end].to_string();
    let after = &rest[netloc_end..];
    if !after.starts_with('/') {
        return ParsedUrl {
            netloc,
            path: String::new(),
        };
    }
    let path_end = after.find(['?', '#']).unwrap_or(after.len());
    ParsedUrl {
        netloc,
        path: after[..path_end].to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_stop_at_delimiters() {
        let line = "see https://a.example/path?x=1 and http://b.test/ end";
        assert_eq!(
            find_urls(line),
            vec![
                "https://a.example/path?x=1".to_string(),
                "http://b.test/".to_string()
            ]
        );
    }

    #[test]
    fn urlparse_splits_netloc_path_query() {
        let p = parse_url("https://d1.example/prod/credentials/omni?x=1#f");
        assert_eq!(p.netloc, "d1.example");
        assert_eq!(p.path, "/prod/credentials/omni");
        let p = parse_url("https://d1.example?x=1");
        assert_eq!(p.netloc, "d1.example");
        assert_eq!(p.path, "");
    }

    #[test]
    fn roles_follow_the_existing_table() {
        assert_eq!(
            role_for_host("TOKENSERVICE.amazonGAMES.com:443"),
            "omni-tokens"
        );
        assert_eq!(
            role_for_host("u4.example.execute-api.us-east-1.amazonaws.com"),
            "api-gateway"
        );
        assert_eq!(role_for_host("unknown.example"), "unknown");
    }
}
