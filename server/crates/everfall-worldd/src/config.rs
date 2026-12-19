//! Arguments and environment read by the world process.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use everfall_world::PlanarPoint;

/// Default port: the client's measured REP address.
const DEFAULT_PORT: u16 = 9000;

/// Environment switch for per-record channel-1 verbose lines.
const INPUT_VERBOSE_ENV: &str = "EVERFALL_INPUT_VERBOSE";

/// Environment path for the deliberate desync provocation lever.
///
/// Off by default when unset or empty. The file is re-read on every world tick
/// and contains a wire-frame `x,y` decimal position, matching the lab's
/// `AZOTH_MOVEMENT_FORCE_FILE` format (`parse_state_position`).
const MOVEMENT_FORCE_FILE_ENV: &str = "EVERFALL_MOVEMENT_FORCE_FILE";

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

/// Read `EVERFALL_INPUT_VERBOSE=1` (or `true`); anything else stays summary.
pub(crate) fn input_verbosity_from_env() -> InputVerbosity {
    match env::var(INPUT_VERBOSE_ENV) {
        Ok(value) if value == "1" || value.eq_ignore_ascii_case("true") => InputVerbosity::Verbose,
        _ => InputVerbosity::Summary,
    }
}

/// The movement-force file path from `EVERFALL_MOVEMENT_FORCE_FILE`, or `None`
/// when unset or blank.
pub(crate) fn movement_force_file_from_env() -> Option<PathBuf> {
    let value = env::var(MOVEMENT_FORCE_FILE_ENV).ok()?;
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| PathBuf::from(trimmed))
}

/// Parse a forced wire-frame position `x,y` like Python `parse_state_position`.
///
/// Whitespace around the line and each decimal is ignored. Empty text, wrong
/// field count, non-numeric/non-finite values, or coordinates outside
/// `(-100000, 100000)` return `None` (fail closed, no provocation).
pub(crate) fn parse_movement_force(raw: &str) -> Option<PlanarPoint> {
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
    /// A valid forced wire-frame position.
    Forced(PlanarPoint),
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
                    Some(point) => MovementForceRead::Forced(point),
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
    pub(crate) fn read(&mut self) -> (Option<PlanarPoint>, Option<String>) {
        match read_movement_force(self.path.as_deref()) {
            MovementForceRead::Forced(point) => {
                self.logged_unreadable = false;
                self.logged_invalid = false;
                (Some(point), None)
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
        let point = parse_movement_force("9400.5,2700.25\n").expect("valid pair");
        assert_eq!(point, PlanarPoint::new(9400.5, 2700.25));
        let spaced = parse_movement_force(" 9500.75 , 2650.5 ").expect("trimmed pair");
        assert_eq!(spaced, PlanarPoint::new(9500.75, 2650.5));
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
            MovementForceRead::Forced(PlanarPoint::new(9400.5, 2700.25))
        );
        fs::write(&path, "9500.75,2650.5\n").expect("rewrite force");
        assert_eq!(
            read_movement_force(Some(&path)),
            MovementForceRead::Forced(PlanarPoint::new(9500.75, 2650.5))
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
            (Some(PlanarPoint::new(9400.5, 2700.25)), None),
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
            (Some(PlanarPoint::new(9400.5, 2700.25)), None)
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
}
