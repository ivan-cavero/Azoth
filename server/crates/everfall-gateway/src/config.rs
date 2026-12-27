//! Operator config for the binary: command-line options and AZOTH_* env vars.
//! This is the only module that reads the process environment.

use std::env;
use std::path::PathBuf;

use everfall_gateway::Config;

pub(crate) const USAGE: &str = "usage: everfall-gateway [--host HOST] [--port PORT] [--schemas SCHEMAS] [--discovery-dir DISCOVERY_DIR]\n\nEverfall HTTP gateway (channel + CMS + discovery mocks)\n";

#[derive(Debug, Clone)]
pub(crate) struct Cli {
    pub(crate) host: String,
    pub(crate) port: u16,
    pub(crate) schemas: PathBuf,
    pub(crate) discovery_dir: PathBuf,
}

pub(crate) enum Parsed {
    Cli(Cli),
    Help,
}

pub(crate) fn parse_args<I>(args: I) -> Result<Parsed, String>
where
    I: IntoIterator<Item = String>,
{
    let defaults = Config::default();
    let mut cli = Cli {
        host: defaults.host,
        port: defaults.port,
        schemas: defaults.schemas,
        discovery_dir: defaults.discovery_dir,
    };
    let mut iter = args.into_iter();
    while let Some(argument) = iter.next() {
        if argument == "-h" || argument == "--help" {
            return Ok(Parsed::Help);
        }
        let (name, value) = if let Some((name, value)) = argument.split_once('=') {
            (name.to_owned(), Some(value.to_owned()))
        } else {
            (argument.clone(), None)
        };
        let needs_value = matches!(
            name.as_str(),
            "--host" | "--port" | "--schemas" | "--discovery-dir"
        );
        if !needs_value {
            return Err(format!("unrecognized argument: {argument}"));
        }
        let value = match value {
            Some(value) => value,
            None => match iter.next() {
                Some(value) => value,
                None => return Err(format!("argument {name} expected one argument")),
            },
        };
        match name.as_str() {
            "--host" => cli.host = value,
            "--port" => {
                cli.port = value
                    .parse::<u16>()
                    .map_err(|_| format!("invalid port: {value}"))?;
            }
            "--schemas" => cli.schemas = PathBuf::from(value),
            "--discovery-dir" => cli.discovery_dir = PathBuf::from(value),
            _ => return Err(format!("unrecognized argument: {argument}")),
        }
    }
    Ok(Parsed::Cli(cli))
}

pub(crate) fn config_from(cli: Cli) -> Config {
    let mut config = Config {
        host: cli.host,
        port: cli.port,
        schemas: cli.schemas,
        discovery_dir: cli.discovery_dir,
        ..Config::default()
    };
    if let Ok(value) = env::var("AZOTH_NO_TRAFFIC")
        && !value.is_empty()
    {
        config.traffic.enabled = false;
    }
    if let Ok(value) = env::var("AZOTH_TRAFFIC_JSONL")
        && !value.is_empty()
    {
        config.traffic.jsonl_path = PathBuf::from(&value);
        config.traffic.payload_dir = config.traffic.jsonl_path.with_file_name("traffic-payloads");
    }
    if let Ok(value) = env::var("AZOTH_TRAFFIC_PAYLOAD_DIR")
        && !value.is_empty()
    {
        config.traffic.payload_dir = PathBuf::from(value);
    }
    if let Ok(value) = env::var("AZOTH_ATLAS_JSONL")
        && !value.is_empty()
    {
        config.traffic.atlas_path = PathBuf::from(value);
    }
    if let Ok(value) = env::var("AZOTH_REP_ADDRESS")
        && !value.is_empty()
    {
        config.rep_address = Some(value);
    }
    if let Ok(value) = env::var("EVERFALL_IDENTITY_COMPARE") {
        let trimmed = value.trim();
        if !trimmed.is_empty()
            && let Ok(address) = trimmed.parse::<std::net::SocketAddr>()
            && address.ip().is_loopback()
        {
            config.identity_compare = Some(address);
        }
    }
    if let Ok(value) = env::var("EVERFALL_IDENTITY_SECRET") {
        let trimmed = value.trim();
        if !trimmed.is_empty() && !trimmed.contains(['\r', '\n']) {
            config.identity_secret = Some(trimmed.to_owned());
        }
    }
    config
}

pub(crate) fn config_from_env() -> Result<Option<Config>, String> {
    match parse_args(env::args().skip(1))? {
        Parsed::Help => Ok(None),
        Parsed::Cli(cli) => Ok(Some(config_from(cli))),
    }
}

#[cfg(test)]
mod tests {
    use super::{Parsed, parse_args};

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn parses_overrides_and_help_and_rejects_unknown() {
        let parsed = parse_args(args(&[
            "--host",
            "127.0.0.2",
            "--port=9123",
            "--schemas",
            "s",
            "--discovery-dir",
            "d",
        ]))
        .expect("valid args");
        assert!(matches!(parsed, Parsed::Cli(_)));
        if let Parsed::Cli(cli) = parsed {
            assert_eq!(cli.host, "127.0.0.2");
            assert_eq!(cli.port, 9123);
            assert_eq!(cli.schemas.to_string_lossy(), "s");
            assert_eq!(cli.discovery_dir.to_string_lossy(), "d");
        }
        assert!(matches!(parse_args(args(&["--help"])), Ok(Parsed::Help)));
        assert!(parse_args(args(&["--nope"])).is_err());
        assert!(parse_args(args(&["--port", "not-a-number"])).is_err());
        assert!(parse_args(args(&["--host"])).is_err());
    }
}
