//! Arguments and environment read by the world process.

use std::env;

/// Default port: the client's measured REP address.
const DEFAULT_PORT: u16 = 9000;

/// Environment switch for per-record channel-1 verbose lines.
const INPUT_VERBOSE_ENV: &str = "EVERFALL_INPUT_VERBOSE";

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
