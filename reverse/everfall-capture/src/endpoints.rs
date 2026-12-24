//! Merge channel config, Game.log URLs, DNS and pcap SNI into an endpoint catalog.
//!
//! Reads local session files only and
//! fetches the public channel config with curl.exe when no local copy exists.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use crate::defaults::CHANNEL_CONFIG_URL;
use crate::error::Result;
use crate::json::{PyJson, object, read_json, read_text_lossy, split_lines_py, write_json};
use crate::patterns::{find_urls, parse_url, role_for_host};
use crate::timefmt::utc_now;

const PATH_ROLES: &[(&str, &str)] = &[
    ("credentials/omni", "auth-credentials-omni"),
    ("/prod/game/getlogininfo", "game-getlogininfo"),
    ("/prod/game/login/queue", "game-login-queue"),
    ("/characters/validator", "character-validate"),
    ("/characters", "character-create"),
    ("/entitlements/sync", "entitlements-sync"),
    ("/entitlements", "entitlements-list"),
    ("/games/new-world/tokens", "omni-tokens"),
    ("jwks.json", "omni-jwks"),
    ("openid-configuration", "omni-oidc"),
    ("/motd/", "cms-motd"),
    ("/newsstories/", "cms-news"),
    ("/marketingtiles/", "cms-marketing"),
    ("configuration-sets", "remote-config"),
    ("steam_app_id.1063730.json", "channel-config"),
];

/// Role for a URL path, or "unknown" when nothing matches.
#[must_use]
pub(crate) fn path_role(path: &str) -> &'static str {
    let lower = path.to_lowercase();
    PATH_ROLES
        .iter()
        .find_map(|(needle, role)| lower.contains(needle).then_some(*role))
        .unwrap_or("unknown")
}

fn load_channel(repo: &Path) -> Value {
    let local = repo
        .join("research")
        .join("_re")
        .join("channel_config.json");
    if local.exists()
        && let Ok(value) = read_json(&local)
    {
        return value;
    }
    let args = vec![
        "--ssl-no-revoke".to_string(),
        "-fsSL".to_string(),
        "--max-time".to_string(),
        "20".to_string(),
        CHANNEL_CONFIG_URL.to_string(),
    ];
    if let Ok(out) = crate::proc::run_command("curl.exe", &args, Duration::from_secs(25))
        && out.success
        && let Ok(value) = serde_json::from_str::<Value>(out.stdout.trim())
    {
        return value;
    }
    Value::Object(serde_json::Map::new())
}

fn urls_from_session(session: &Path) -> Vec<String> {
    let mut urls: BTreeSet<String> = BTreeSet::new();
    let ufile = session.join("extracted").join("urls.txt");
    if ufile.exists()
        && let Ok(text) = read_text_lossy(&ufile)
    {
        for line in split_lines_py(&text) {
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                urls.insert(trimmed.to_string());
            }
        }
    }
    let redacted = session.join("logs").join("Game.log.redacted");
    let raw = if redacted.exists() {
        redacted
    } else {
        session.join("logs").join("Game.log.raw")
    };
    if raw.exists()
        && let Ok(text) = read_text_lossy(&raw)
    {
        for url in find_urls(&text) {
            urls.insert(url);
        }
    }
    urls.into_iter().collect()
}

#[derive(Debug, Default)]
struct HostRecord {
    roles: BTreeSet<String>,
    paths: BTreeSet<String>,
    sources: BTreeSet<String>,
    ips: BTreeSet<String>,
    cluster: Option<PyJson>,
    aws_region: Option<PyJson>,
}

fn json_str(row: &Value, key: &str) -> String {
    row.get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn add_host(
    hosts: &mut BTreeMap<String, HostRecord>,
    host: &str,
    role: &str,
    source: &str,
    path: &str,
    ip: &str,
) {
    let full = host.to_lowercase();
    let host_key = full.split(':').next().unwrap_or("").to_string();
    if host_key.is_empty() {
        return;
    }
    let rec = hosts.entry(host_key.clone()).or_default();
    let chosen = if role.is_empty() {
        role_for_host(&host_key).to_string()
    } else {
        role.to_string()
    };
    rec.roles.insert(chosen);
    rec.sources.insert(source.to_string());
    if !path.is_empty() {
        rec.paths.insert(path.to_string());
    }
    if !ip.is_empty() {
        rec.ips.insert(ip.to_string());
    }
}

fn merge_channel(hosts: &mut BTreeMap<String, HostRecord>, channel: &Value) {
    let Some(map) = channel.as_object() else {
        return;
    };
    for (key, value) in map {
        if key == "platformMetadata" {
            if let Some(platform) = value.as_object()
                && let Some(omni) = platform
                    .get("OMNI.STEAM_APP_ID.1063730")
                    .and_then(Value::as_object)
            {
                for url in omni.values().filter_map(Value::as_str) {
                    if url.starts_with("http") {
                        let parsed = parse_url(url);
                        add_host(
                            hosts,
                            &parsed.netloc,
                            "omni-meta",
                            "channel_config",
                            &parsed.path,
                            "",
                        );
                    }
                }
            }
            continue;
        }
        let Some(val) = value.as_object() else {
            continue;
        };
        let Some(apis) = val.get("publicApis").and_then(Value::as_array) else {
            continue;
        };
        for api in apis {
            let endpoint = json_str(api, "apiEndpoint");
            let tag = json_str(api, "clientTag");
            let role = if tag.is_empty() { "api" } else { &tag };
            add_host(hosts, &endpoint, role, "channel_config", "", "");
            let host_key = endpoint.to_lowercase();
            let rec = hosts.entry(host_key).or_default();
            rec.cluster = Some(PyJson::from(key.as_str()));
            let region = api.get("awsRegion").unwrap_or(&Value::Null);
            rec.aws_region = Some(PyJson::from_value(region));
        }
    }
}

fn merge_session(
    hosts: &mut BTreeMap<String, HostRecord>,
    session: &Path,
    extra_analysis: Option<&Path>,
) {
    for url in urls_from_session(session) {
        let parsed = parse_url(&url);
        add_host(
            hosts,
            &parsed.netloc,
            path_role(&parsed.path),
            "gamelog",
            &parsed.path,
            "",
        );
    }
    let dns = session.join("network").join("dns.jsonl");
    if dns.exists()
        && let Ok(text) = read_text_lossy(&dns)
    {
        for line in split_lines_py(&text) {
            let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(line.trim()) else {
                continue;
            };
            let entries = obj
                .get("entries")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            for entry in &entries {
                add_host(
                    hosts,
                    &json_str(entry, "name"),
                    &json_str(entry, "role"),
                    "dns",
                    "",
                    &json_str(entry, "data"),
                );
            }
        }
    }
    let analysis_path = extra_analysis.map_or_else(
        || session.join("network").join("pktmon.analysis.json"),
        Path::to_path_buf,
    );
    if analysis_path.exists()
        && let Ok(analysis) = read_json(&analysis_path)
    {
        if let Some(rows) = analysis.get("sni").and_then(Value::as_array) {
            for row in rows {
                add_host(
                    hosts,
                    &json_str(row, "host"),
                    &json_str(row, "role"),
                    "tls-sni",
                    "",
                    "",
                );
            }
        }
        if let Some(rows) = analysis.get("rep_candidates").and_then(Value::as_array) {
            for flow in rows {
                for side_key in ["a", "b"] {
                    let Some(side) = flow.get(side_key).and_then(Value::as_str) else {
                        continue;
                    };
                    if !side.is_empty() && !side.starts_with("192.168.") && !side.starts_with("10.")
                    {
                        let ip = side.rsplit_once(':').map_or(side, |(ip, _)| ip);
                        add_host(hosts, ip, "rep-udp-dtls", "pcap-dtls", "", "");
                    }
                }
            }
        }
    }
}

/// Merge all sources into the catalog JSON object.
#[must_use]
pub(crate) fn merge(repo: &Path, session: Option<&Path>, extra_analysis: Option<&Path>) -> PyJson {
    let channel = load_channel(repo);
    let mut hosts: BTreeMap<String, HostRecord> = BTreeMap::new();
    merge_channel(&mut hosts, &channel);
    if let Some(session) = session {
        merge_session(&mut hosts, session, extra_analysis);
    }
    let mut endpoints = Vec::with_capacity(hosts.len());
    for (host, rec) in hosts {
        let roles: Vec<PyJson> = rec.roles.iter().map(|r| PyJson::from(r.as_str())).collect();
        let paths: Vec<PyJson> = rec
            .paths
            .iter()
            .take(40)
            .map(|p| PyJson::from(p.as_str()))
            .collect();
        let sources: Vec<PyJson> = rec
            .sources
            .iter()
            .map(|s| PyJson::from(s.as_str()))
            .collect();
        let ips: Vec<PyJson> = rec.ips.iter().map(|i| PyJson::from(i.as_str())).collect();
        let protocol = if rec.roles.contains("rep-udp-dtls") {
            "UDP/DTLS"
        } else {
            "HTTPS/TLS"
        };
        endpoints.push(object! {
            "host" => host.as_str(),
            "roles" => PyJson::Array(roles),
            "paths" => PyJson::Array(paths),
            "sources" => PyJson::Array(sources),
            "ips" => PyJson::Array(ips),
            "cluster" => rec.cluster.unwrap_or(PyJson::Null),
            "awsRegion" => rec.aws_region.unwrap_or(PyJson::Null),
            "protocol" => protocol,
        });
    }
    let channel_name = channel
        .get("channelName")
        .map_or(PyJson::Null, PyJson::from_value);
    object! {
        "utc" => utc_now(),
        "channelName" => channel_name,
        "count" => endpoints.len(),
        "endpoints" => PyJson::Array(endpoints),
        "notes" => PyJson::Array(vec![
            PyJson::from("HTTPS: mock these hosts (hosts file + CA) for private login."),
            PyJson::from("UDP/DTLS: the queue ticket RepAddress must point at OUR socket."),
            PyJson::from("Omni CreateSession still wants a local Steam ticket; Steam open, Amazon not."),
        ]),
    }
}

fn last_session(repo: &Path) -> Option<PathBuf> {
    let pointer = repo
        .join("research")
        .join("tools")
        .join("capture")
        .join(".last-session");
    if pointer.exists()
        && let Ok(text) = read_text_lossy(&pointer)
    {
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    let fallback = repo
        .join("research")
        .join("sessions")
        .join("20260906_existing_gamelog");
    fallback.exists().then_some(fallback)
}

/// CLI endpoint command: default session resolution, write, summary print.
///
/// # Errors
/// Returns JSON parse/write or channel fetch errors.
pub(crate) fn run_endpoints(
    repo: &Path,
    session_arg: Option<&Path>,
    out_arg: Option<&Path>,
) -> Result<()> {
    let session = session_arg
        .map(Path::to_path_buf)
        .or_else(|| last_session(repo));
    let catalog = merge(repo, session.as_deref(), None);
    let out = out_arg.map_or_else(
        || {
            session.as_ref().map_or_else(
                || {
                    repo.join("research")
                        .join("sessions")
                        .join("endpoints_catalog.json")
                },
                |s| s.join("extracted").join("endpoints_catalog.json"),
            )
        },
        Path::to_path_buf,
    );
    write_json(&out, &catalog)?;
    let count = match catalog {
        PyJson::Object(ref pairs) => pairs
            .iter()
            .find_map(|(k, v)| (k == "count").then_some(v))
            .and_then(|v| match v {
                PyJson::UInt(n) => Some(*n),
                _ => None,
            })
            .unwrap_or(0),
        _ => 0,
    };
    println!("{count} endpoints -> {}", out.display());
    if let PyJson::Object(pairs) = &catalog
        && let Some(PyJson::Array(rows)) = pairs
            .iter()
            .find_map(|(k, v)| (k == "endpoints").then_some(v))
    {
        for row in rows {
            let (protocol, roles, host) = endpoint_print(row);
            let joined: String = roles.chars().take(28).collect();
            println!("  {protocol:<10} {joined:<28} {host}");
        }
    }
    Ok(())
}

fn endpoint_print(row: &PyJson) -> (String, String, String) {
    let mut protocol = String::new();
    let mut roles = String::new();
    let mut host = String::new();
    if let PyJson::Object(pairs) = row {
        for (k, v) in pairs {
            match (k.as_str(), v) {
                ("protocol", PyJson::Str(s)) => protocol.clone_from(s),
                ("host", PyJson::Str(s)) => host.clone_from(s),
                ("roles", PyJson::Array(items)) => {
                    roles = items
                        .iter()
                        .filter_map(|item| match item {
                            PyJson::Str(s) => Some(s.as_str()),
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                        .join(",");
                }
                _ => {}
            }
        }
    }
    (protocol, roles, host)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_roles_follow_order_and_case() {
        assert_eq!(path_role("/prod/Credentials/Omni"), "auth-credentials-omni");
        assert_eq!(path_role("/characters/validator"), "character-validate");
        assert_eq!(path_role("/characters"), "character-create");
        assert_eq!(path_role("/totally/new"), "unknown");
    }
}
