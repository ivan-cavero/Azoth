//! `everfall-gateway [--host 127.0.0.1] [--port 8080]` with the usual
//! `--schemas` and `--discovery-dir` overrides, plus AZOTH_* env vars.

mod config;

use std::process::ExitCode;

use everfall_gateway::Gateway;

fn main() -> ExitCode {
    let config = match config::config_from_env() {
        Ok(Some(config)) => config,
        Ok(None) => {
            print!("{}", config::USAGE);
            return ExitCode::SUCCESS;
        }
        Err(message) => {
            eprintln!("{message}\n{}", config::USAGE);
            return ExitCode::from(2);
        }
    };
    let gateway = match Gateway::bind(config) {
        Ok(gateway) => gateway,
        Err(error) => {
            eprintln!("[gw] {error}");
            return ExitCode::FAILURE;
        }
    };
    match gateway.run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("[gw] {error}");
            ExitCode::FAILURE
        }
    }
}
