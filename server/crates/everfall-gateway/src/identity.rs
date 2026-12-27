//! Canonical local-player identity shared by every login surface.
//!
//! The client carries the same persona and character from Omni token exchange
//! through getlogininfo, the queue handoff and Javelin V3 registration. Keeping
//! separate placeholders on those surfaces makes the selected character differ
//! from the one handed to the world server.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use sha2::{Digest, Sha256};

pub(crate) use everfall_identity::{character_for_instance, character_name_for_instance};

use crate::etag::hex_lower;
use crate::http::Headers;

pub(crate) const AZOTH_PERSONA: &str =
    "amzn1.developerPersonaId.fc906c07-42a2-2dd1-f59f-9c56cf4f212c";
pub(crate) const AZOTH_STEAM_ID: &str = "76561197960287930";
pub(crate) const AZOTH_STEAM_APP_ID: i64 = 1_063_730;

const INSTANCE_PERSONA_PREFIX: &str = "amzn1.developerPersonaId.instance";

pub(crate) fn persona_for_instance(instance: Option<i64>) -> String {
    let n = instance.unwrap_or(0);
    if n <= 1 {
        return AZOTH_PERSONA.to_owned();
    }
    format!("{INSTANCE_PERSONA_PREFIX}{n}")
}

/// Map a synthetic persona back to its instance number.
///
/// The historical persona is ambiguous between instance 1 and a client that
/// reused the old savedata fallback token, so allocation treats it as absent
/// unless the request explicitly names the historical persona.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BasePersona {
    One,
    Absent,
}

pub(crate) fn instance_from_persona(persona: Option<&str>, base: BasePersona) -> Option<i64> {
    let persona = persona?;
    if persona.is_empty() {
        return None;
    }
    if persona == AZOTH_PERSONA {
        return if base == BasePersona::One {
            Some(1)
        } else {
            None
        };
    }
    if let Some(rest) = persona.strip_prefix(INSTANCE_PERSONA_PREFIX) {
        let n = rest.trim().parse::<i64>().ok()?;
        return if n >= 2 { Some(n) } else { None };
    }
    None
}

/// Read the subject from a synthetic local JWT (header.payload.signature).
pub(crate) fn jwt_subject(token: Option<&str>) -> Option<String> {
    let token = token?;
    let mut token = token.trim();
    if token
        .get(..7)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("bearer "))
    {
        token = token.get(7..).unwrap_or("").trim();
    }
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() < 2 {
        return None;
    }
    let payload_part = parts[1];
    let padding = (4 - (payload_part.len() % 4)) % 4;
    let mut padded = String::with_capacity(payload_part.len() + padding);
    padded.push_str(payload_part);
    for _ in 0..padding {
        padded.push('=');
    }
    let payload = base64::engine::general_purpose::URL_SAFE
        .decode(padded)
        .ok()?;
    let text = std::str::from_utf8(&payload).ok()?;
    let doc: serde_json::Value = serde_json::from_str(text).ok()?;
    let subject = doc.get("sub")?.as_str()?;
    if subject.starts_with("amzn1.") {
        Some(subject.to_owned())
    } else {
        None
    }
}

/// The persona the client carries on a gateway request.
pub(crate) fn persona_from_headers(headers: &Headers) -> Option<String> {
    for name in ["X-Nw-Auth", "Authorization"] {
        let Some(value) = headers.get(name) else {
            continue;
        };
        if value.is_empty() {
            continue;
        }
        if let Some(subject) = jwt_subject(Some(value)) {
            return Some(subject);
        }
    }
    None
}

/// How long an announced login waits for its client to reach the login.
const ANNOUNCED_LOGIN_LIFE: Duration = Duration::from_secs(300);

/// Serializes claiming announcement files.
///
/// On Windows two concurrent `remove_file` calls on the same path can both
/// succeed (measured 1764 of 2000 races), so without this the two clients
/// would both consume the oldest announcement and both become instance 1.
static ANNOUNCED_LOCK: Mutex<()> = Mutex::new(());

/// The instance of the client that is logging in now, when `efm` announced it.
///
/// Every client on this PC sends the same saved token, so nothing in the request
/// tells them apart. `efm` leaves an empty file named after the instance just
/// before it launches one. The oldest file is the client that logs in first.
pub(crate) fn take_announced_login(discovery_dir: &Path) -> Option<i64> {
    let _claim = ANNOUNCED_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut waiting: Vec<(SystemTime, i64, PathBuf)> =
        fs::read_dir(discovery_dir.join("next-logins"))
            .ok()?
            .filter_map(|entry| {
                let entry = entry.ok()?;
                let instance = entry.file_name().to_str()?.parse().ok()?;
                Some((
                    entry.metadata().ok()?.modified().ok()?,
                    instance,
                    entry.path(),
                ))
            })
            .collect();
    waiting.sort();
    waiting.into_iter().find_map(|(at, instance, path)| {
        fs::remove_file(path).ok()?;
        let fresh = at.elapsed().is_ok_and(|age| age <= ANNOUNCED_LOGIN_LIFE);
        (fresh && instance >= 1).then_some(instance)
    })
}

/// Allocate stable per-login game instances without a client header.
///
/// The game client stores the server's fallbackToken in its profile and sends
/// it again on the next login. A fallback token whose subject is
/// amzn1.developerPersonaId.instanceN therefore reuses N; the historical token
/// has no suffix and allocates the lowest free lease slot (slot 1 first). A
/// lease only prevents two simultaneous fresh logins from sharing slot 1.
#[derive(Debug)]
pub(crate) struct InstanceRegistry {
    lease_seconds: f64,
    start: Instant,
    last_seen: Mutex<HashMap<i64, f64>>,
}

impl InstanceRegistry {
    pub(crate) fn new(lease_seconds: f64) -> Self {
        Self {
            lease_seconds,
            start: Instant::now(),
            last_seen: Mutex::new(HashMap::new()),
        }
    }

    pub(crate) fn reserve(
        &self,
        header_instance: Option<&str>,
        fallback_token: Option<&str>,
    ) -> i64 {
        self.reserve_at(
            header_instance,
            fallback_token,
            self.start.elapsed().as_secs_f64(),
        )
    }

    pub(crate) fn reserve_at(
        &self,
        header_instance: Option<&str>,
        fallback_token: Option<&str>,
        now: f64,
    ) -> i64 {
        if let Some(header) = header_instance {
            let trimmed = header.trim();
            if !trimmed.is_empty()
                && trimmed.chars().all(|c| c.is_ascii_digit())
                && let Ok(n) = trimmed.parse::<i64>()
                && n >= 1
            {
                if let Ok(mut seen) = self.last_seen.lock() {
                    seen.insert(n, now);
                }
                return n;
            }
        }
        let subject = jwt_subject(fallback_token);
        let explicit = instance_from_persona(subject.as_deref(), BasePersona::Absent);
        if let Some(n) = explicit {
            if let Ok(mut seen) = self.last_seen.lock() {
                seen.insert(n, now);
            }
            return n;
        }
        if let Ok(mut seen) = self.last_seen.lock() {
            seen.retain(|_, timestamp| now - *timestamp <= self.lease_seconds);
            let mut n = 1;
            while seen.contains_key(&n) {
                n += 1;
            }
            seen.insert(n, now);
            n
        } else {
            1
        }
    }
}

static RANDOM_COUNTER: AtomicU64 = AtomicU64::new(0);
const ALPHABET: &[u8; 62] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

/// Synthetic random bytes. The values are mock credentials and ids, not
/// authentication secrets; SHA-256 over time, pid and a counter avoids a new
/// RNG dependency and keeps the values unique across threads and processes.
pub(crate) fn random_bytes(len: usize) -> Vec<u8> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let pid = u128::from(std::process::id());
    let mut out = Vec::with_capacity(len);
    while out.len() < len {
        let counter = RANDOM_COUNTER.fetch_add(1, Ordering::Relaxed);
        let mut hasher = Sha256::new();
        hasher.update(b"everfall-gateway-mock");
        hasher.update(pid.to_le_bytes());
        hasher.update(nanos.to_le_bytes());
        hasher.update(counter.to_le_bytes());
        let digest = hasher.finalize();
        let take = (len - out.len()).min(digest.len());
        out.extend_from_slice(&digest[..take]);
    }
    out
}

/// `uuid.uuid4()` shape, lower-case hyphenated.
pub(crate) fn uuid_v4() -> String {
    let mut bytes = [0u8; 16];
    let random = random_bytes(16);
    for (slot, byte) in bytes.iter_mut().zip(random) {
        *slot = byte;
    }
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex = hex_lower(&bytes);
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

/// Strict `[A-Za-z0-9]` random string (no `+`/`=`; some clients validate
/// key charset).
pub(crate) fn alnum(nchars: usize) -> String {
    let mut out = String::with_capacity(nchars);
    while out.len() < nchars {
        for byte in random_bytes(16) {
            if out.len() >= nchars {
                break;
            }
            out.push(ALPHABET[usize::from(byte) % ALPHABET.len()] as char);
        }
    }
    out
}
