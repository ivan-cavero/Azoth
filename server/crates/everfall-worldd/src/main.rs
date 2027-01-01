//! `everfall-worldd` -- the DTLS server and REP carrier driver.
//!
//! Binds a UDP socket (default `127.0.0.1:9000`, the client's REP address),
//! mints an RSA 2048 self-signed certificate (`CN=New World`) in memory, and
//! drives an OpenSSL DTLS 1.2 handshake from a blocking loop. Every milestone
//! is printed with a wall-clock timestamp so the live attempt is readable from
//! the terminal.
//!
//! Each decrypted application datagram is handed to [`everfall_world::RepSession`],
//! which answers the Carrier `SM_CONNECT_REQUEST` with the acceptance flight and
//! the client's V3 registration with the `0x3` response. Those reply datagrams
//! are written back through the same DTLS session, which is what carries the
//! client past `WaitingForREPConnection`.
//!
//! Once the registration is answered, the session's post-registration ladder is
//! released on the server's own clock in the capture's order: the `0x15d`
//! heartbeat (and then once a second), `0x40a`, `0x1be`, the self-identification
//! record, level info, and the state bundle the emitter authors. The rungs are
//! loaded from the committed corpus and re-encoded through their Atlas cards, so
//! the BYTES are the server's framing while the VALUES are still the capture's
//! until the simulation owns them.
//!
//! The port comes from the first CLI argument, else `EVERFALL_NET_PORT`, else
//! `9000`.

use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr};
use std::process::ExitCode;
use std::time::Instant;

use everfall_net::{RsaIdentity, Server};

mod config;
mod control;
mod corpus;
mod creature;
mod identity;
mod inbound;
mod input_log;
mod items;
mod log;
mod outbound;
mod perks;
mod sequences;
mod sessions;
mod terrain;
mod tick;
mod wardrobe;

use crate::config::{
    IdentityMode, MovementForceLever, identity_settings_from_env, input_verbosity_from_env,
    max_sessions_from_env, port_from_args_or_env, public_certificate_path_from_env, trial_args,
};
use crate::corpus::build_actor_ladders;
use crate::identity::IdentityService;
use crate::inbound::handle_events;
use crate::input_log::InputLog;
use crate::outbound::pump_ladder;
use crate::sessions::{Sessions, trial_config};
use crate::terrain::Terrain;
use crate::tick::{TickSchedule, TickStats, run_world_tick, step_timeout};
use crate::wardrobe::Outfits;

/// The idle poll when no ladder record is imminent (~50 Hz).
const IDLE_STEP_MS: u64 = 20;

/// The server clock: milliseconds since the process started, wrapped to the
/// Carrier's `u32` field.
///
/// Monotonic on purpose. Every deadline in the session (pacing, keepalive,
/// heartbeat, ACK window, resends) is a difference of two readings, and a wall
/// clock that steps (NTP, a manual change) would fire or freeze them all at once.
/// The client only ever sees differences too: the `SM_CLOCK_SYNC` value the
/// reference sends is its own monotonic milliseconds.
fn clock_ms(start: Instant) -> u32 {
    (start.elapsed().as_millis() & 0xFFFF_FFFF) as u32
}

/// Monotonic milliseconds since the process started, full u64 range, for movement.
fn elapsed_ms(start: Instant) -> u64 {
    u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
}

#[expect(
    clippy::too_many_lines,
    reason = "one startup-and-loop sequence keeps the control poll beside the transport step"
)]
fn main() -> ExitCode {
    let start = Instant::now();
    let port = match port_from_args_or_env() {
        Ok(port) => port,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    let max_sessions = match max_sessions_from_env() {
        Ok(limit) => limit,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    let trial = match trial_config(trial_args()) {
        Ok(trial) => trial,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    match trial.validate() {
        Ok(Some(decision)) => log::log(format_args!(
            "initial tracked objectives seeded by the server: {decision:?}"
        )),
        Ok(None) => {}
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    }
    let verbosity = input_verbosity_from_env();
    let identity_settings = match identity_settings_from_env() {
        Ok(settings) => settings,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    let identity = match identity_settings.mode {
        IdentityMode::Off => None,
        mode => {
            let gateway = identity_settings
                .gateway
                .expect("validated gateway address");
            let secret = identity_settings.secret.expect("validated identity secret");
            match IdentityService::start(gateway, secret, mode) {
                Ok(service) => {
                    log::log(format_args!("identity mode={mode:?} gateway={gateway}"));
                    Some(service)
                }
                Err(error) => {
                    eprintln!("identity worker failed: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
    };
    let bind = SocketAddr::from((Ipv4Addr::LOCALHOST, port));

    let certificate = match RsaIdentity::generate() {
        Ok(identity) => identity,
        Err(error) => {
            log::log(format_args!("{error}"));
            return ExitCode::FAILURE;
        }
    };

    if let Err(error) = export_public_certificate(&certificate) {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }

    let mut server = match Server::bind(bind, &certificate) {
        Ok(server) => server,
        Err(error) => {
            log::log(format_args!("bind failed: {error}"));
            return ExitCode::FAILURE;
        }
    };

    log::log(format_args!(
        "everfall-worldd listening on {bind} (DTLS 1.2, RSA 2048 self-signed CN=New World, minted in memory)"
    ));

    let ladders = build_actor_ladders(&trial);
    let ground = Terrain::from_env();
    if !ground.is_present() {
        log::log(format_args!(
            "no ground heights: others see players at the height their camera gives"
        ));
    }
    let outfits = Outfits::from_env();
    log::log(format_args!("{} items to wear", outfits.known_items()));
    let mut sessions = Sessions::new(trial, ladders)
        .with_max_sessions(max_sessions)
        .on_ground(ground)
        .with_test_creature()
        .dressed_from(outfits)
        .animated_with(sequences::from_env());
    let mut input_logs: HashMap<SocketAddr, InputLog> = HashMap::new();
    let mut tick = TickSchedule::new(Instant::now());
    let mut tick_stats = TickStats::new();
    let mut movement_force = MovementForceLever::from_env();
    let control = control::Control::from_env();

    loop {
        let now_ms = elapsed_ms(start);
        sessions.expire_verified_cache(now_ms);
        if let Some(service) = identity.as_ref() {
            for result in service.drain_results() {
                let _ = sessions.apply_identity_result(result, now_ms);
            }
        }
        control::serve(
            control.as_ref(),
            &mut sessions,
            &mut server,
            &mut input_logs,
        );
        run_world_tick(
            &mut sessions,
            &mut server,
            &mut input_logs,
            &mut tick,
            &mut tick_stats,
            &mut movement_force,
            start,
        );
        // Sleep at most until the next ladder record or world tick is due, so the
        // reference's 4 ms chunk gap is honoured instead of being rounded up to
        // the idle poll. The session still refuses an early record.
        let wait_ms = sessions
            .wait_ms(clock_ms(start))
            .map_or(IDLE_STEP_MS, |ms| u64::from(ms).min(IDLE_STEP_MS));
        let timeout = step_timeout(tick.wait(Instant::now()), wait_ms);
        match server.step(timeout) {
            Ok(events) => handle_events(
                events,
                &mut sessions,
                &mut server,
                &mut input_logs,
                start,
                verbosity,
                identity.as_ref(),
            ),
            Err(error) => {
                log::log(format_args!("fatal Error: {error}"));
                return ExitCode::FAILURE;
            }
        }
        control::serve(
            control.as_ref(),
            &mut sessions,
            &mut server,
            &mut input_logs,
        );
        pump_ladder(&mut sessions, &mut server, start);
    }
}

/// Write the explicit public-certificate export path, never the private key.
fn export_public_certificate(certificate: &RsaIdentity) -> Result<(), String> {
    let Some(path) = public_certificate_path_from_env() else {
        return Ok(());
    };
    let pem = certificate
        .public_certificate_pem()
        .map_err(|error| format!("public certificate encode failed: {error}"))?;
    std::fs::write(&path, pem)
        .map_err(|error| format!("public certificate export failed: {error}"))?;
    log::log(format_args!(
        "public certificate exported for verified test peers: {}",
        path.display()
    ));
    Ok(())
}
