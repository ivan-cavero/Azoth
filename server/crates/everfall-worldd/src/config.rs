//! Arguments and environment read by the world process.

use std::env;
use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use everfall_world::PlanarPoint;

/// Default port: the client's measured REP address.
const DEFAULT_PORT: u16 = 9000;

/// Default live-session limit. 50 sessions took 3.2 ms per debug tick and tick
/// cost grows with the square of the session count, leaving room under the 20 ms
/// tick; set `EVERFALL_MAX_SESSIONS` to change it.
pub(crate) const DEFAULT_MAX_SESSIONS: usize = 50;
const MAX_SESSIONS_ENV: &str = "EVERFALL_MAX_SESSIONS";

/// Environment switch for per-record channel-1 verbose lines.
const INPUT_VERBOSE_ENV: &str = "EVERFALL_INPUT_VERBOSE";

/// Environment list of per-connection actor GUIDs (comma separated hex).
///
/// When defined and non-blank, this complete list is assigned to sessions in
/// rotation order, preferring free actors. When unset or blank, the
/// legacy behavior applies: the CLI actor (if any) is the only actor.
const PEER_ACTORS_ENV: &str = "EVERFALL_PEER_ACTORS";

/// Environment path for the deliberate provocation lever.
///
/// Off by default when unset or empty. The file is re-read on every world tick
/// and contains either a global wire-frame `x,y` decimal position (matching the
/// lab's `AZOTH_MOVEMENT_FORCE_FILE` format) or a peer-scoped
/// `<SocketAddr> x,y` line (for example `127.0.0.1:27001 9400.5,2700.25`).
const MOVEMENT_FORCE_FILE_ENV: &str = "EVERFALL_MOVEMENT_FORCE_FILE";

/// Optional path where the process writes its PUBLIC certificate (never the key).
const PUBLIC_CERT_FILE_ENV: &str = "EVERFALL_PUBLIC_CERT_FILE";

/// Enable the inherited local session-close control channel on stdin.
const WORLD_CONTROL_ENV: &str = "EVERFALL_WORLD_CONTROL";

/// Identity check mode: off (default), observe or enforce.
const IDENTITY_MODE_ENV: &str = "EVERFALL_IDENTITY_MODE";

/// Gateway loopback address for the identity check.
const IDENTITY_DIAGNOSTIC_ENV: &str = "EVERFALL_IDENTITY_DIAGNOSTIC";

/// Shared secret authenticating worldd to the gateway identity check.
const IDENTITY_SECRET_ENV: &str = "EVERFALL_IDENTITY_SECRET";

/// Identity check mode for the world process.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum IdentityMode {
    /// No check and no worker.
    #[default]
    Off,
    /// Check and log only; entry and state are unchanged.
    Observe,
    /// Check, store a `VerifiedCharacter` on success, and continue unverified on failure.
    Enforce,
}

/// Parsed identity check settings. The secret is never logged.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct IdentitySettings {
    pub(crate) mode: IdentityMode,
    pub(crate) gateway: Option<SocketAddr>,
    pub(crate) secret: Option<String>,
}

impl std::fmt::Debug for IdentitySettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IdentitySettings")
            .field("mode", &self.mode)
            .field("gateway", &self.gateway)
            .field("secret", &self.secret.as_ref().map(|_| "<redacted>"))
            .finish()
    }
}

/// Lab-compatible strict coordinate bound: `-100000 < value < 100000`.
const MOVEMENT_FORCE_LIMIT: f32 = 100_000.0;

/// Logging verbosity for parsed channel-1 input records.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum InputVerbosity {
    /// Only state/position changes and the first payload hex of each shape.
    #[default]
    Summary,
    /// Also one short line for every parsed channel-1 record.
    Verbose,
}

/// The explicit public-certificate export path, when configured.
pub(crate) fn public_certificate_path_from_env() -> Option<PathBuf> {
    let value = env::var(PUBLIC_CERT_FILE_ENV).ok()?;
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| PathBuf::from(trimmed))
}

/// Resolve the bind port from `argv[1]`, else `EVERFALL_NET_PORT`, else 9000.
pub(crate) fn port_from_args_or_env() -> Result<u16, String> {
    if let Some(arg) = env::args().nth(1) {
        return arg
            .parse()
            .map_err(|_| format!("invalid port argument: {arg:?}"));
    }
    match env::var("EVERFALL_NET_PORT") {
        Ok(value) => value
            .parse()
            .map_err(|_| format!("invalid EVERFALL_NET_PORT: {value:?}")),
        Err(_) => Ok(DEFAULT_PORT),
    }
}

/// The trial arguments after `argv[1]`: optional actor GUID and objective IDs.
pub(crate) fn trial_args() -> impl Iterator<Item = String> {
    env::args().skip(2)
}

/// Maximum live sessions from `EVERFALL_MAX_SESSIONS`, else 50.
pub(crate) fn max_sessions_from_env() -> Result<usize, String> {
    max_sessions_from(env::var(MAX_SESSIONS_ENV).ok().as_deref())
}

/// Parse a positive session limit; blank or malformed fails closed.
pub(crate) fn max_sessions_from(raw: Option<&str>) -> Result<usize, String> {
    match raw.map(str::trim) {
        None | Some("") => Ok(DEFAULT_MAX_SESSIONS),
        Some(text) => text
            .parse::<usize>()
            .ok()
            .filter(|limit| *limit > 0)
            .ok_or_else(|| {
                format!("invalid {MAX_SESSIONS_ENV}: {text:?} (expected a positive integer)")
            }),
    }
}

/// Read the identity mode, gateway address and shared secret from the environment.
pub(crate) fn identity_settings_from_env() -> Result<IdentitySettings, String> {
    identity_settings_from(
        env::var(IDENTITY_MODE_ENV).ok().as_deref(),
        env::var(IDENTITY_DIAGNOSTIC_ENV).ok().as_deref(),
        env::var(IDENTITY_SECRET_ENV).ok().as_deref(),
    )
}

/// Parse the identity mode and its required loopback address and secret.
pub(crate) fn identity_settings_from(
    mode: Option<&str>,
    gateway: Option<&str>,
    secret: Option<&str>,
) -> Result<IdentitySettings, String> {
    let mode = match mode.map(str::trim).filter(|value| !value.is_empty()) {
        None => {
            return Ok(IdentitySettings {
                mode: IdentityMode::Off,
                gateway: None,
                secret: None,
            });
        }
        Some(raw) => match raw.to_ascii_lowercase().as_str() {
            "off" => {
                return Ok(IdentitySettings {
                    mode: IdentityMode::Off,
                    gateway: None,
                    secret: None,
                });
            }
            "observe" => IdentityMode::Observe,
            "enforce" => IdentityMode::Enforce,
            _ => return Err(format!("invalid EVERFALL_IDENTITY_MODE: {raw:?}")),
        },
    };
    let gateway = gateway
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            "EVERFALL_IDENTITY_DIAGNOSTIC is required when mode is observe or enforce".to_owned()
        })?
        .parse::<SocketAddr>()
        .map_err(|_| format!("invalid EVERFALL_IDENTITY_DIAGNOSTIC: {gateway:?}"))?;
    if !gateway.ip().is_loopback() {
        return Err(format!(
            "EVERFALL_IDENTITY_DIAGNOSTIC must be loopback: {gateway}"
        ));
    }
    let secret = secret
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            "EVERFALL_IDENTITY_SECRET is required when mode is observe or enforce".to_owned()
        })?;
    if secret.contains(['\r', '\n']) {
        return Err("EVERFALL_IDENTITY_SECRET must be one line".to_owned());
    }
    Ok(IdentitySettings {
        mode,
        gateway: Some(gateway),
        secret: Some(secret.to_owned()),
    })
}

/// Read `EVERFALL_WORLD_CONTROL=1` (or `true`); absent or anything else stays standalone.
pub(crate) fn world_control_enabled() -> bool {
    matches!(
        env::var(WORLD_CONTROL_ENV),
        Ok(value) if value == "1" || value.eq_ignore_ascii_case("true")
    )
}

/// Read `EVERFALL_INPUT_VERBOSE=1` (or `true`); anything else stays summary.
pub(crate) fn input_verbosity_from_env() -> InputVerbosity {
    match env::var(INPUT_VERBOSE_ENV) {
        Ok(value) if value == "1" || value.eq_ignore_ascii_case("true") => InputVerbosity::Verbose,
        _ => InputVerbosity::Summary,
    }
}

/// Whether one actor GUID has the form the 1.460 client loads.
///
/// All 13 captured actor GUIDs (the captured local actor and 12 remote retail
/// actors) and all 6 live-working synthetic GUIDs (0011..., 0a1b..., V1-V4) have
/// an even first byte (bit 0 clear). Both client-stalling GUIDs (1b2c...f90a and
/// ffeedd...1100) have an odd first byte. Version/variant bits, last byte and sign
/// bits vary across the captured set, so only the first byte's low bit is constrained.
pub(crate) fn parse_actor_guid(text: &str) -> Result<[u8; 16], String> {
    if text.len() != 32 {
        return Err(format!(
            "expected 32 hex characters, got {} byte(s)",
            text.len()
        ));
    }
    if !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("expected only ASCII hex characters".to_owned());
    }
    let mut actor = [0_u8; 16];
    for (index, slot) in actor.iter_mut().enumerate() {
        let pair = &text[index * 2..index * 2 + 2];
        *slot = u8::from_str_radix(pair, 16)
            .map_err(|_| format!("invalid hex pair {pair:?} at byte {index}"))?;
    }
    validate_actor_guid(&actor)?;
    Ok(actor)
}

/// Check one configured actor GUID against the client's measured form.
///
/// The 1.460 client stalls at `WaitingForPlayerSpawn` when the first byte is odd
/// (bit 0 set); retail actor GUIDs in the captures always have it clear. Reject
/// an unusable configured value with the reason instead of handing it to a client.
pub(crate) fn validate_actor_guid(actor: &[u8; 16]) -> Result<(), String> {
    if actor[0] & 1 != 0 {
        return Err(format!(
            "first byte 0x{:02x} is odd; the client loads only actor GUIDs with an even first byte (bit 0 clear)",
            actor[0]
        ));
    }
    if *actor == [0_u8; 16] {
        return Err("all zeros is not a usable actor GUID".to_owned());
    }
    Ok(())
}

/// Fill 16 random bytes for an actor GUID from OpenSSL.
pub(crate) fn random_actor_bytes(bytes: &mut [u8; 16]) -> Result<(), String> {
    everfall_net::random_bytes(bytes)
        .map_err(|error| format!("actor GUID random generator failed: {error}"))
}

/// Generate one fresh actor GUID in the form retail uses: random bytes with the
/// first byte even (bit 0 clear), not all zeros and not in `used`.
///
/// # Errors
/// Returns the OpenSSL random error or a clear error after repeated collisions.
#[cfg(test)]
pub(crate) fn generate_actor_guid(used: impl Fn(&[u8; 16]) -> bool) -> Result<[u8; 16], String> {
    generate_actor_guid_with(used, random_actor_bytes)
}

/// The same generator with an injectable random source, for failure tests.
pub(crate) fn generate_actor_guid_with(
    used: impl Fn(&[u8; 16]) -> bool,
    mut random: impl FnMut(&mut [u8; 16]) -> Result<(), String>,
) -> Result<[u8; 16], String> {
    for _ in 0..1024 {
        let mut actor = [0_u8; 16];
        random(&mut actor)?;
        actor[0] &= 0xFE;
        if actor != [0_u8; 16] && !used(&actor) {
            return Ok(actor);
        }
    }
    Err("could not generate a unique actor GUID".to_owned())
}

/// Parse `EVERFALL_PEER_ACTORS`: comma-separated actor GUIDs, trimmed, 1..=16,
/// no empty entries and no duplicates.
pub(crate) fn parse_peer_actors(raw: &str) -> Result<Vec<[u8; 16]>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("EVERFALL_PEER_ACTORS is empty".to_owned());
    }
    let parts: Vec<&str> = trimmed.split(',').map(str::trim).collect();
    if parts.len() > 16 {
        return Err(format!(
            "EVERFALL_PEER_ACTORS has {} actors, maximum is 16",
            parts.len()
        ));
    }
    let mut actors: Vec<[u8; 16]> = Vec::with_capacity(parts.len());
    for (index, part) in parts.iter().enumerate() {
        if part.is_empty() {
            return Err(format!("EVERFALL_PEER_ACTORS entry {} is empty", index + 1));
        }
        let actor = parse_actor_guid(part)
            .map_err(|why| format!("EVERFALL_PEER_ACTORS entry {}: {why}", index + 1))?;
        if actors.contains(&actor) {
            return Err(format!(
                "EVERFALL_PEER_ACTORS entry {} duplicates an earlier actor",
                index + 1
            ));
        }
        actors.push(actor);
    }
    Ok(actors)
}

/// Resolve the actor sequence: a non-blank `EVERFALL_PEER_ACTORS` list wins
/// completely (the CLI actor is validated but not injected); otherwise the
/// legacy list is `[cli_actor]` (empty when the CLI had no actor).
pub(crate) fn resolve_peer_actors(
    cli_actor: Option<[u8; 16]>,
    env_value: Option<&str>,
) -> Result<Vec<[u8; 16]>, String> {
    match env_value {
        Some(raw) if !raw.trim().is_empty() => parse_peer_actors(raw),
        _ => Ok(cli_actor.into_iter().collect()),
    }
}

fn peer_actors_from_var(
    cli_actor: Option<[u8; 16]>,
    value: Result<String, env::VarError>,
) -> Result<Vec<[u8; 16]>, String> {
    match value {
        Ok(raw) => resolve_peer_actors(cli_actor, Some(&raw)),
        Err(env::VarError::NotPresent) => resolve_peer_actors(cli_actor, None),
        Err(env::VarError::NotUnicode(_)) => Err(
            "EVERFALL_PEER_ACTORS is not valid Unicode; refusing to guess the actor list"
                .to_owned(),
        ),
    }
}

/// Read `EVERFALL_PEER_ACTORS` and resolve the per-connection actor sequence.
pub(crate) fn peer_actors_from_env(cli_actor: Option<[u8; 16]>) -> Result<Vec<[u8; 16]>, String> {
    peer_actors_from_var(cli_actor, env::var(PEER_ACTORS_ENV))
}

/// The movement-force file path from `EVERFALL_MOVEMENT_FORCE_FILE`, or `None`
/// when unset or blank.
pub(crate) fn movement_force_file_from_env() -> Option<PathBuf> {
    let value = env::var(MOVEMENT_FORCE_FILE_ENV).ok()?;
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| PathBuf::from(trimmed))
}

/// A parsed forced position, globally for every peer or scoped to one peer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct MovementForce {
    /// Selected peer, or `None` for the global form.
    pub(crate) peer: Option<SocketAddr>,
    /// Forced wire-frame server position.
    pub(crate) point: PlanarPoint,
}

impl MovementForce {
    /// The global force applied to every connected peer.
    pub(crate) const fn global(point: PlanarPoint) -> Self {
        Self { peer: None, point }
    }

    /// The force scoped to one peer address.
    pub(crate) const fn for_peer(peer: SocketAddr, point: PlanarPoint) -> Self {
        Self {
            peer: Some(peer),
            point,
        }
    }

    /// The forced point for `peer`, or `None` when this selector excludes it.
    pub(crate) fn point_for(&self, peer: SocketAddr) -> Option<PlanarPoint> {
        (self.peer.is_none() || self.peer == Some(peer)).then_some(self.point)
    }
}

/// Parse a forced position: global `x,y` or peer-scoped `<SocketAddr> x,y`.
///
/// The global form is the lab's `parse_state_position` shape: whitespace around
/// the line and each decimal is ignored, exactly two comma-separated finite
/// values in `(-100000, 100000)`. The scoped form starts with one whitespace
/// separated `SocketAddr` (IPv4 `127.0.0.1:27001` or bracketed IPv6
/// `[::1]:27001`) followed by the same `x,y` pair. Empty, malformed, bad
/// addresses, wrong field count, non-finite values or out-of-range coordinates
/// return `None` (fail closed, no provocation).
pub(crate) fn parse_movement_force(raw: &str) -> Option<MovementForce> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(point) = parse_force_point(trimmed) {
        return Some(MovementForce::global(point));
    }
    let split_at = trimmed.find(char::is_whitespace)?;
    let address = trimmed[..split_at].trim();
    let coordinates = trimmed[split_at..].trim();
    let peer: SocketAddr = address.parse().ok()?;
    let point = parse_force_point(coordinates)?;
    Some(MovementForce::for_peer(peer, point))
}

fn parse_force_point(raw: &str) -> Option<PlanarPoint> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut parts = trimmed.split(',');
    let x = parts.next()?.trim();
    let y = parts.next()?.trim();
    if parts.next().is_some() {
        return None;
    }
    let x: f32 = x.parse().ok()?;
    let y: f32 = y.parse().ok()?;
    if !valid_force_coordinate(x) || !valid_force_coordinate(y) {
        return None;
    }
    Some(PlanarPoint::new(x, y))
}

fn valid_force_coordinate(value: f32) -> bool {
    value.is_finite() && value > -MOVEMENT_FORCE_LIMIT && value < MOVEMENT_FORCE_LIMIT
}

/// One read of the movement-force file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum MovementForceRead {
    /// No path configured, or the file exists and is empty/blank.
    Inactive,
    /// The configured file could not be read (missing or unreadable).
    Unreadable,
    /// The file exists but does not contain a valid `x,y` pair.
    Invalid,
    /// A valid forced position with optional peer selector.
    Forced(MovementForce),
}

/// Read and parse the force file; no path or missing/empty/malformed content
/// means no forced position.
pub(crate) fn read_movement_force(path: Option<&Path>) -> MovementForceRead {
    let Some(path) = path else {
        return MovementForceRead::Inactive;
    };
    match fs::read_to_string(path) {
        Ok(raw) => {
            if raw.trim().is_empty() {
                MovementForceRead::Inactive
            } else {
                match parse_movement_force(&raw) {
                    Some(force) => MovementForceRead::Forced(force),
                    None => MovementForceRead::Invalid,
                }
            }
        }
        Err(_) => MovementForceRead::Unreadable,
    }
}

/// Re-reading movement-force lever for one world process.
///
/// The force file is read once per world tick. Missing/unreadable and invalid
/// states produce at most one operator notice per transition so a bad path
/// cannot flood the log at 50 Hz.
#[derive(Debug)]
pub(crate) struct MovementForceLever {
    path: Option<PathBuf>,
    logged_unreadable: bool,
    logged_invalid: bool,
}

impl MovementForceLever {
    /// Build the lever from `EVERFALL_MOVEMENT_FORCE_FILE` (off when unset/blank).
    pub(crate) fn from_env() -> Self {
        Self::at(movement_force_file_from_env())
    }

    fn at(path: Option<PathBuf>) -> Self {
        Self {
            path,
            logged_unreadable: false,
            logged_invalid: false,
        }
    }

    /// Read the current forced position and an optional bounded notice line.
    pub(crate) fn read(&mut self) -> (Option<MovementForce>, Option<String>) {
        match read_movement_force(self.path.as_deref()) {
            MovementForceRead::Forced(force) => {
                self.logged_unreadable = false;
                self.logged_invalid = false;
                (Some(force), None)
            }
            MovementForceRead::Inactive => {
                self.logged_unreadable = false;
                self.logged_invalid = false;
                (None, None)
            }
            MovementForceRead::Unreadable => {
                self.logged_invalid = false;
                let notice = if self.logged_unreadable {
                    None
                } else {
                    self.logged_unreadable = true;
                    self.path.as_deref().map(|path| {
                        format!(
                            "movement-force: unreadable file {} - provocation not applied",
                            path.display()
                        )
                    })
                };
                (None, notice)
            }
            MovementForceRead::Invalid => {
                self.logged_unreadable = false;
                let notice = if self.logged_invalid {
                    None
                } else {
                    self.logged_invalid = true;
                    self.path.as_deref().map(|path| {
                        format!(
                            "movement-force: invalid x,y in {} - provocation not applied",
                            path.display()
                        )
                    })
                };
                (None, notice)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_force_path(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        env::temp_dir().join(format!(
            "everfall-force-{tag}-{}-{nanos}.txt",
            std::process::id()
        ))
    }

    #[test]
    fn movement_force_parses_lab_format_and_fails_closed() {
        let parsed = parse_movement_force("9400.5,2700.25\n").expect("valid pair");
        assert_eq!(parsed.peer, None);
        assert_eq!(parsed.point, PlanarPoint::new(9400.5, 2700.25));
        let spaced = parse_movement_force(" 9500.75 , 2650.5 ").expect("trimmed pair");
        assert_eq!(spaced.peer, None);
        assert_eq!(spaced.point, PlanarPoint::new(9500.75, 2650.5));
        let scoped =
            parse_movement_force(" 127.0.0.1:27001 9400.5,2700.25 ").expect("peer scoped pair");
        assert_eq!(
            scoped,
            MovementForce::for_peer(
                "127.0.0.1:27001".parse().expect("addr"),
                PlanarPoint::new(9400.5, 2700.25)
            )
        );
        let scoped_spaces = parse_movement_force("127.0.0.1:27001 9400.5 , 2700.25")
            .expect("spaces inside coordinates");
        assert_eq!(scoped_spaces.point, PlanarPoint::new(9400.5, 2700.25));
        let ipv6 = parse_movement_force("[::1]:27001 9400.5,2700.25").expect("ipv6 selector");
        assert_eq!(
            ipv6.peer,
            Some("[::1]:27001".parse::<SocketAddr>().expect("ipv6"))
        );
        for bad in [
            "",
            "   \n",
            "9400.5",
            "9400.5,",
            "1,2,3",
            "a,b",
            "NaN,1",
            "inf,1",
            "100000,0",
            "-100000,0",
            "100000.1,2",
            "-100000.1,2",
            "127.0.0.1:27001",
            "127.0.0.1:27001 9400.5",
            "not-an-addr 9400.5,2700.25",
            "::1:27001 9400.5,2700.25",
            "127.0.0.1:27001 100000,0",
            "127.0.0.1:27001 9400.5,2700.25 extra",
        ] {
            assert_eq!(parse_movement_force(bad), None, "bad spec {bad:?}");
        }
        for bad in [
            "",
            "   \n",
            "9400.5",
            "9400.5,",
            "1,2,3",
            "a,b",
            "NaN,1",
            "inf,1",
            "100000,0",
            "-100000,0",
            "100000.1,2",
            "-100000.1,2",
        ] {
            assert_eq!(parse_movement_force(bad), None, "bad spec {bad:?}");
        }
    }

    #[test]
    fn movement_force_reads_the_file_on_every_call_and_handles_missing_and_empty() {
        assert_eq!(read_movement_force(None), MovementForceRead::Inactive);
        let missing = temp_force_path("missing");
        assert_eq!(
            read_movement_force(Some(&missing)),
            MovementForceRead::Unreadable
        );

        let path = temp_force_path("file");
        fs::write(&path, "9400.5,2700.25\n").expect("write force");
        assert_eq!(
            read_movement_force(Some(&path)),
            MovementForceRead::Forced(MovementForce::global(PlanarPoint::new(9400.5, 2700.25)))
        );
        fs::write(&path, "9500.75,2650.5\n").expect("rewrite force");
        assert_eq!(
            read_movement_force(Some(&path)),
            MovementForceRead::Forced(MovementForce::global(PlanarPoint::new(9500.75, 2650.5)))
        );
        fs::write(&path, "not-a-position\n").expect("invalid force");
        assert_eq!(read_movement_force(Some(&path)), MovementForceRead::Invalid);
        fs::write(&path, " \n").expect("empty force");
        assert_eq!(
            read_movement_force(Some(&path)),
            MovementForceRead::Inactive
        );
        fs::remove_file(&path).expect("remove force");
    }

    #[test]
    fn movement_force_lever_notices_crossed_missing_and_invalid_transitions() {
        let path = temp_force_path("lever-cross");
        let mut lever = MovementForceLever::at(Some(path.clone()));

        let (forced, notice) = lever.read();
        assert_eq!(forced, None);
        assert!(
            notice.expect("missing notice").contains("unreadable"),
            "missing transition warns"
        );
        assert_eq!(lever.read(), (None, None), "repeated missing is silent");

        fs::write(&path, "bad spec\n").expect("write invalid force");
        let (forced, notice) = lever.read();
        assert_eq!(forced, None);
        assert!(
            notice.expect("invalid notice").contains("invalid"),
            "missing -> invalid warns once"
        );
        assert_eq!(lever.read(), (None, None), "repeated invalid is silent");

        fs::remove_file(&path).expect("remove force");
        let (forced, notice) = lever.read();
        assert_eq!(forced, None);
        assert!(
            notice
                .expect("crossed missing notice")
                .contains("unreadable"),
            "invalid -> missing warns again across the crossed transition"
        );
        assert_eq!(
            lever.read(),
            (None, None),
            "repeated missing is silent again"
        );

        fs::write(&path, "9400.5,2700.25\n").expect("write valid force");
        assert_eq!(
            lever.read(),
            (
                Some(MovementForce::global(PlanarPoint::new(9400.5, 2700.25))),
                None
            ),
            "valid clears both notice flags"
        );
        fs::remove_file(&path).expect("remove force after valid");
        let (forced, notice) = lever.read();
        assert_eq!(forced, None);
        assert!(
            notice
                .expect("post-valid missing notice")
                .contains("unreadable"),
            "valid -> missing warns once"
        );
        assert_eq!(lever.read(), (None, None), "then stays silent");
    }

    #[test]
    fn movement_force_lever_logs_missing_or_invalid_once_per_transition() {
        let missing = temp_force_path("lever-missing");
        let mut lever = MovementForceLever::at(Some(missing.clone()));
        let (forced, notice) = lever.read();
        assert_eq!(forced, None);
        assert!(notice.is_some());
        assert!(notice.expect("notice").contains("unreadable"));
        assert_eq!(lever.read(), (None, None), "missing files do not flood");

        let path = temp_force_path("lever-file");
        fs::write(&path, "9400.5,2700.25\n").expect("write force");
        let mut lever = MovementForceLever::at(Some(path.clone()));
        assert_eq!(
            lever.read(),
            (
                Some(MovementForce::global(PlanarPoint::new(9400.5, 2700.25))),
                None
            )
        );
        fs::write(&path, "garbage\n").expect("invalid force");
        let (forced, notice) = lever.read();
        assert_eq!(forced, None);
        assert!(notice.expect("invalid notice").contains("invalid"));
        assert_eq!(lever.read(), (None, None));
        fs::write(&path, "").expect("empty force");
        assert_eq!(lever.read(), (None, None));
        fs::remove_file(&path).expect("remove force");
    }

    fn actor_from_hex(hex: &str) -> [u8; 16] {
        parse_actor_guid(hex).expect("valid test actor")
    }

    #[test]
    fn peer_actor_list_parses_comma_separated_guids_and_falls_back_to_cli() {
        let a = actor_from_hex("00112233445566778899aabbccddeeff");
        let b = actor_from_hex("3c757da5b2549230fdd559012f5bb05e");
        assert_eq!(
            parse_peer_actors("00112233445566778899aabbccddeeff").unwrap(),
            vec![a]
        );
        assert_eq!(
            parse_peer_actors(
                " 00112233445566778899aabbccddeeff , 3c757da5b2549230fdd559012f5bb05e "
            )
            .unwrap(),
            vec![a, b]
        );
        assert_eq!(
            parse_peer_actors("3C757DA5B2549230FDD559012F5BB05E").unwrap(),
            vec![b],
            "hex case is accepted"
        );

        assert_eq!(resolve_peer_actors(Some(a), None).unwrap(), vec![a]);
        assert_eq!(resolve_peer_actors(Some(a), Some("")).unwrap(), vec![a]);
        assert_eq!(resolve_peer_actors(Some(a), Some("   ")).unwrap(), vec![a]);
        assert_eq!(
            resolve_peer_actors(None, None).unwrap(),
            Vec::<[u8; 16]>::new()
        );
        assert_eq!(
            resolve_peer_actors(Some(a), Some("3c757da5b2549230fdd559012f5bb05e")).unwrap(),
            vec![b],
            "env list wins completely over CLI actor"
        );
        for bad in [
            "",
            "   ",
            "00112233445566778899aabbccddeef",
            "00112233445566778899aabbccddeeff0",
            "zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz",
            "000000000000000000000000000000+1",
            "000000000000000000000000000000-1",
            "00112233445566778899aabbccddeeff,",
            ",00112233445566778899aabbccddeeff",
            "00112233445566778899aabbccddeeff,00112233445566778899aabbccddeeff",
            "00112233445566778899aabbccddeeff,not-a-guid",
        ] {
            let error = parse_peer_actors(bad).expect_err("bad list must fail");
            assert!(
                error.starts_with("EVERFALL_PEER_ACTORS"),
                "error prefix for {bad:?}: {error}"
            );
        }
        assert_eq!(
            parse_peer_actors("000000000000000000000000000000+1")
                .expect_err("plus sign is not hex"),
            "EVERFALL_PEER_ACTORS entry 1: expected only ASCII hex characters"
        );
        assert_eq!(
            parse_peer_actors("").expect_err("empty"),
            "EVERFALL_PEER_ACTORS is empty"
        );
        assert_eq!(
            parse_peer_actors("00112233445566778899aabbccddeeff,")
                .expect_err("trailing empty entry"),
            "EVERFALL_PEER_ACTORS entry 2 is empty"
        );
        assert_eq!(
            parse_peer_actors("00112233445566778899aabbccddeeff,00112233445566778899aabbccddeeff")
                .expect_err("duplicate"),
            "EVERFALL_PEER_ACTORS entry 2 duplicates an earlier actor"
        );
        let many: String = (0_u8..17)
            .map(|index| format!("{:032x}", u128::from(index) + 1))
            .collect::<Vec<_>>()
            .join(",");
        assert_eq!(
            parse_peer_actors(&many).expect_err("more than 16 actors"),
            "EVERFALL_PEER_ACTORS has 17 actors, maximum is 16"
        );

        assert_eq!(
            peer_actors_from_var(None, Err(env::VarError::NotPresent)).unwrap(),
            Vec::<[u8; 16]>::new()
        );
        let non_unicode = peer_actors_from_var(
            Some(a),
            Err(env::VarError::NotUnicode(std::ffi::OsString::from("bad"))),
        )
        .expect_err("non-Unicode env must fail closed");
        assert!(
            non_unicode.starts_with("EVERFALL_PEER_ACTORS"),
            "non-Unicode error prefix: {non_unicode}"
        );
        assert!(non_unicode.contains("not valid Unicode"), "{non_unicode}");
    }
    #[test]
    fn known_good_and_bad_actor_guids_all_have_retail_first_byte_parity() {
        let good = [
            "00112233445566778899aabbccddeeff",
            "0a1b2c3d4e5f60718293a4b5c6d7e8f9",
            "00112233445576778899aabbccddeeff",
            "00112233445566778899aabbccddee0f",
            "00112233445576778899aabbccddee0f",
            "00112233445566778899aabbccddee0a",
            "1a954abc4b3185bfbe37c3d8592618e0",
            "3c757da5b2549230fdd559012f5bb05e",
            "e2917c2cb9fb4ed3f1018cef205f6686",
            "e440562ddc204f7f8cb013ceb696fff4",
            "fe77eefa932f9c7c9d784a8f6f4430ef",
            "5eeaa6572a88a3bee0488cb4dcb9895e",
            "4c48151bfa86ffbb33c823cd6d9c1479",
            "c229bb14a86d25cc50f115381df53b7d",
            "84515ae9909636e95f2d6df3d0440c0e",
            "dcf7ff88ddb9cbf893ffa94f3f130a9d",
            "c0f655ce4e0991da5d38262dee3c5290",
            "9c5c7eb3e469380ea1a41cf482316a35",
            "8e4972fff4e9b510fb6ebae832f27c59",
        ];
        for text in good {
            let guid = parse_actor_guid(text).expect("known good actor GUID parses");
            assert_eq!(guid[0] & 1, 0, "{text}: first byte must be even");
        }
        for text in [
            "1b2c3d4e5f60718293a4b5c6d7e8f90a",
            "ffeeddccbbaa99887766554433221100",
        ] {
            let error = parse_actor_guid(text).expect_err("bad actor GUID");
            assert!(error.contains("first byte"), "{text}: {error}");
            assert!(error.contains("odd"), "{text}: {error}");
        }
    }

    #[test]
    fn retail_guid_hypotheses_that_do_not_separate_all_known_guids() {
        let guid = |text: &str| parse_actor_guid(text).expect("known good");
        let bytes = |text: &str| -> [u8; 16] {
            let mut out = [0_u8; 16];
            for (index, slot) in out.iter_mut().enumerate() {
                *slot = u8::from_str_radix(&text[index * 2..index * 2 + 2], 16).expect("hex pair");
            }
            out
        };
        let odd_actor = bytes("1b2c3d4e5f60718293a4b5c6d7e8f90a");
        let black_actor = bytes("ffeeddccbbaa99887766554433221100");
        let v1 = guid("00112233445576778899aabbccddeeff");
        let v4 = guid("00112233445566778899aabbccddee0a");
        let retail = guid("3c757da5b2549230fdd559012f5bb05e");
        let retail_last = guid("1a954abc4b3185bfbe37c3d8592618e0");

        // Standard UUID version (byte 6 high nibble) and variant (byte 8 high bits)
        // do not separate: 1b2c has version 7 and variant 10, exactly like good V1.
        let version = |g: [u8; 16]| g[6] >> 4;
        let variant = |g: [u8; 16]| g[8] >> 6;
        assert_eq!(
            (version(odd_actor), variant(odd_actor)),
            (version(v1), variant(v1))
        );
        assert_eq!((version(v1), variant(v1)), (7, 2));

        // The last byte is not a rule: 1b2c ends in 0x0a like good V4; old bad ends 00.
        assert_eq!(odd_actor[15], v4[15]);
        assert_eq!(black_actor[15], 0x00);
        assert_ne!(retail[15], 0x00);
        assert_ne!(retail_last[15], 0x00);
        // The old byte-8 range 0x80..0xbf fits 1b2c (0x93) but misses old bad (0x77);
        // retail actors cover other variants too.
        assert!((0x80..=0xbf).contains(&odd_actor[8]));
        assert_eq!(black_actor[8], 0x77);
        assert!((0x80..=0xbf).contains(&retail_last[8]));
        // Sign bits vary on both sides: high bit of first byte clear on good 0a1b
        // and bad 1b2c, set on good fe77/retail and bad ffeeddcc.
        let good_low = guid("0a1b2c3d4e5f60718293a4b5c6d7e8f9");
        let good_high = guid("fe77eefa932f9c7c9d784a8f6f4430ef");
        assert_eq!(good_low[0] >> 7, odd_actor[0] >> 7);
        assert_eq!(good_high[0] >> 7, black_actor[0] >> 7);
        assert_eq!(black_actor[0] >> 7, 1);
        // Framing marker bytes (00 01 / record type prefix) are raw body data:
        // good 0a1b contains neither 0x00 nor 0x01, just like bad 1b2c.
        let has_marker =
            |g: [u8; 16]| g.windows(2).any(|pair| pair == [0x00, 0x01]) || g.contains(&0x00);
        assert_eq!(has_marker(good_low), has_marker(odd_actor));
        assert!(!has_marker(good_low));
        assert!(has_marker(guid("00112233445566778899aabbccddeeff")));

        // Only the first byte's bit 0 separates all 19 good GUIDs (13 captured +
        // 6 live synthetic) from both bad GUIDs.
        let good = [
            "00112233445566778899aabbccddeeff",
            "0a1b2c3d4e5f60718293a4b5c6d7e8f9",
            "00112233445576778899aabbccddeeff",
            "00112233445566778899aabbccddee0f",
            "00112233445576778899aabbccddee0f",
            "00112233445566778899aabbccddee0a",
            "1a954abc4b3185bfbe37c3d8592618e0",
            "3c757da5b2549230fdd559012f5bb05e",
            "e2917c2cb9fb4ed3f1018cef205f6686",
            "e440562ddc204f7f8cb013ceb696fff4",
            "fe77eefa932f9c7c9d784a8f6f4430ef",
            "5eeaa6572a88a3bee0488cb4dcb9895e",
            "4c48151bfa86ffbb33c823cd6d9c1479",
            "c229bb14a86d25cc50f115381df53b7d",
            "84515ae9909636e95f2d6df3d0440c0e",
            "dcf7ff88ddb9cbf893ffa94f3f130a9d",
            "c0f655ce4e0991da5d38262dee3c5290",
            "9c5c7eb3e469380ea1a41cf482316a35",
            "8e4972fff4e9b510fb6ebae832f27c59",
        ];
        let good_guids: Vec<[u8; 16]> = good.iter().map(|text| guid(text)).collect();
        assert_eq!(good_guids.len(), 19);
        assert!(good_guids.iter().all(|g| g[0] & 1 == 0));
        assert_eq!(odd_actor[0] & 1, 1);
        assert_eq!(black_actor[0] & 1, 1);
        let mut separators = Vec::new();
        for byte in 0..16 {
            for bit in 0..8 {
                let good_bit = (good_guids[0][byte] >> bit) & 1;
                let all_good_same = good_guids.iter().all(|g| (g[byte] >> bit) & 1 == good_bit);
                let bad_opposite = [odd_actor, black_actor]
                    .iter()
                    .all(|b| (b[byte] >> bit) & 1 != good_bit);
                if all_good_same && bad_opposite {
                    separators.push((byte, bit));
                }
            }
        }
        assert_eq!(
            separators,
            vec![(0, 0)],
            "only bit 0 of byte 0 separates them"
        );
        // Truncation to 32 or 64 bits is not a separator: bad GUIDs do not share
        // their first or last 4/8 bytes with any good GUID (and are unique).
        for bad in [odd_actor, black_actor] {
            assert!(
                !good_guids
                    .iter()
                    .any(|g| g[..4] == bad[..4] || g[..8] == bad[..8])
            );
            assert!(
                !good_guids
                    .iter()
                    .any(|g| g[12..] == bad[12..] || g[8..] == bad[8..])
            );
            assert!(!good_guids.contains(&bad));
        }
    }

    #[test]
    fn configured_actor_guid_errors_name_the_odd_first_byte() {
        let error = parse_peer_actors("1b2c3d4e5f60718293a4b5c6d7e8f90a").expect_err("odd actor");
        assert_eq!(
            error,
            "EVERFALL_PEER_ACTORS entry 1: first byte 0x1b is odd; the client loads only actor GUIDs with an even first byte (bit 0 clear)"
        );
        let error = parse_peer_actors("ffeeddccbbaa99887766554433221100").expect_err("odd actor");
        assert_eq!(
            error,
            "EVERFALL_PEER_ACTORS entry 1: first byte 0xff is odd; the client loads only actor GUIDs with an even first byte (bit 0 clear)"
        );
        let error = parse_peer_actors("00000000000000000000000000000000").expect_err("zero actor");
        assert_eq!(
            error,
            "EVERFALL_PEER_ACTORS entry 1: all zeros is not a usable actor GUID"
        );
        let error =
            parse_peer_actors("00112233445566778899aabbccddeeff,1b2c3d4e5f60718293a4b5c6d7e8f90a")
                .expect_err("bad second actor");
        assert!(
            error.starts_with("EVERFALL_PEER_ACTORS entry 2:"),
            "{error}"
        );
        assert!(error.contains("first byte 0x1b is odd"), "{error}");
    }

    #[test]
    fn generated_actor_guids_are_unique_even_and_nonzero() {
        let mut used = std::collections::HashSet::new();
        for _ in 0..256 {
            let actor =
                generate_actor_guid(|candidate| used.contains(candidate)).expect("generate");
            assert_eq!(actor[0] & 1, 0, "retail form: even first byte");
            assert_ne!(actor, [0_u8; 16], "never all zeros");
            assert!(used.insert(actor), "unique against previous actors");
        }
    }

    #[test]
    fn generated_actor_guid_reports_collision_exhaustion() {
        let error = generate_actor_guid(|_| true).expect_err("all candidates collide");
        assert_eq!(error, "could not generate a unique actor GUID");
    }

    #[test]
    fn max_sessions_defaults_to_fifty_and_parses_positive_limits() {
        assert_eq!(DEFAULT_MAX_SESSIONS, 50);
        assert_eq!(max_sessions_from(None).expect("default"), 50);
        assert_eq!(max_sessions_from(Some("  ")).expect("blank"), 50);
        assert_eq!(max_sessions_from(Some("2")).expect("limit"), 2);
        for (raw, expected) in [
            (
                "0",
                "invalid EVERFALL_MAX_SESSIONS: \"0\" (expected a positive integer)",
            ),
            (
                "-1",
                "invalid EVERFALL_MAX_SESSIONS: \"-1\" (expected a positive integer)",
            ),
            (
                "abc",
                "invalid EVERFALL_MAX_SESSIONS: \"abc\" (expected a positive integer)",
            ),
        ] {
            let error = max_sessions_from(Some(raw)).expect_err("invalid limit");
            assert_eq!(error, expected);
        }
    }

    #[test]
    fn generator_random_source_failure_is_reported() {
        let error = generate_actor_guid_with(
            |_| false,
            |_| Err("actor GUID random generator failed: test".to_owned()),
        )
        .expect_err("random fails");
        assert_eq!(error, "actor GUID random generator failed: test");
    }

    #[test]
    fn identity_settings_are_off_by_default_and_require_loopback_and_secret() {
        let off = identity_settings_from(None, None, None).expect("off");
        assert_eq!(off.mode, IdentityMode::Off);
        assert_eq!(
            identity_settings_from(Some("  "), None, None)
                .expect("blank")
                .mode,
            IdentityMode::Off
        );
        let observe = identity_settings_from(
            Some("observe"),
            Some("127.0.0.1:8081"),
            Some("shared-secret"),
        )
        .expect("observe");
        assert_eq!(observe.mode, IdentityMode::Observe);
        assert_eq!(
            observe.gateway,
            Some("127.0.0.1:8081".parse().expect("addr"))
        );
        assert_eq!(observe.secret.as_deref(), Some("shared-secret"));
        let debug = format!("{observe:?}");
        assert!(debug.contains("<redacted>"), "{debug}");
        assert!(!debug.contains("shared-secret"), "{debug}");
        assert_eq!(
            identity_settings_from(Some("enforce"), Some("127.0.0.1:8081"), Some("s"))
                .expect("enforce")
                .mode,
            IdentityMode::Enforce
        );
        assert!(
            identity_settings_from(Some("observe"), Some("192.0.2.1:8081"), Some("s")).is_err()
        );
        assert!(identity_settings_from(Some("observe"), Some("127.0.0.1:8081"), None).is_err());
        assert!(identity_settings_from(Some("observe"), None, Some("s")).is_err());
        assert!(identity_settings_from(Some("other"), Some("127.0.0.1:8081"), Some("s")).is_err());
        assert!(
            identity_settings_from(Some("observe"), Some("127.0.0.1:8081"), Some("a\nb")).is_err()
        );
    }
}
