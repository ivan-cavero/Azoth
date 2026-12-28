//! Command-line configuration for one simulated player.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

/// How the simulated player moves while it is in the world.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathMode {
    /// Stand at the spawn point.
    Stand,
    /// Walk a straight line toward +Y at the measured W-hold speed.
    Walk,
}

/// How a session ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// Send DTLS `close_notify`.
    CleanLeave,
    /// Stop sending and let the server's 10 s silence timeout close the peer.
    Silence,
}

/// One timed piece of the scripted action sequence sent after entry.
///
/// The bits are the measured client bits: `Block` 126 (aim or block),
/// `AttackPressed` 168 (light attack or shot) and `AttackHeld` 191 (heavy
/// charge). Reload has no proven input bit yet; a reload step sends no new
/// button and waits for the measured automatic reload after a shot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionStep {
    /// `AttackPressed` on the first frame of the step.
    pub press: bool,
    /// `AttackHeld` for the whole step (a heavy charge; also presses first).
    pub hold_attack: bool,
    /// Block bit held for the whole step (aim for ranged, block for melee).
    pub secondary: bool,
    /// How long the step lasts.
    pub hold: Duration,
}

/// Pause reading and sending after a remote enter/leave event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FreezeOptions {
    /// How long reading and sending stop.
    pub duration: Duration,
    /// Wait after the first remote enter or leave before freezing.
    pub delay: Duration,
}

/// What the simulated player does after it enters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunConfig {
    /// Character UUID the client declares in its V3 registration.
    pub character_id: String,
    /// World UUID the client declares in its V3 registration.
    pub world_id: String,
    /// Standing or walking.
    pub path: PathMode,
    /// How long to stay in the world after entry before leaving.
    pub run_for: Duration,
    /// Timed action sequence sent from entry (empty: idle/walk only, byte-identical).
    pub actions: Vec<ActionStep>,
    /// Clean close or silence.
    pub ending: Ending,
    /// Public certificate PEM of the server used as the explicit DTLS trust anchor.
    pub trusted_certificate_pem: Vec<u8>,
    /// Optional one-shot freeze after a remote enter or leave.
    pub freeze: Option<FreezeOptions>,
    /// Delay the first DTLS handshake and flush the measured delayed-handshake
    /// connect batch; None is a normal handshake and one connect request at a time.
    pub handshake_delay: Option<Duration>,
}

impl Default for RunConfig {
    fn default() -> Self {
        Self {
            // Third local character: distinct from the two real clients (instances 1 and 2).
            character_id: everfall_identity::character_for_instance(Some(3)),
            // The captured real 1.460 client's V3 world id.
            world_id: "00000000-0000-4000-8000-000000000002".to_owned(),
            path: PathMode::Stand,
            run_for: Duration::from_secs(3),
            actions: Vec::new(),
            ending: Ending::CleanLeave,
            trusted_certificate_pem: Vec::new(),
            freeze: None,
            handshake_delay: None,
        }
    }
}

/// Parsed command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cli {
    /// Loopback server address.
    pub address: SocketAddr,
    /// Session behaviour.
    pub config: RunConfig,
    /// Extra sessions after the first.
    pub reconnects: u32,
    /// Path to the server's public certificate PEM.
    pub certificate_path: PathBuf,
}

/// Parse command-line arguments without the program name.
///
/// # Errors
/// Returns a message when an argument is missing, malformed, or the address is
/// not loopback.
#[expect(
    clippy::too_many_lines,
    reason = "one flag loop keeps each option and its validation together"
)]
pub fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Cli, String> {
    let mut address = None;
    let mut config = RunConfig::default();
    let mut reconnects = 0_u32;
    let mut certificate_path = None;
    let mut freeze_ms = None;
    let mut freeze_delay_ms = None;
    let mut handshake_delay_ms = None;
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--character" => {
                config.character_id = parse_uuid("--character", iter.next())?;
            }
            "--world" => {
                config.world_id = parse_uuid("--world", iter.next())?;
            }
            "--path" => {
                let value = iter.next().ok_or("--path needs stand or walk")?;
                config.path = match value.as_str() {
                    "stand" => PathMode::Stand,
                    "walk" => PathMode::Walk,
                    other => return Err(format!("unknown path {other:?}; use stand or walk")),
                };
            }
            "--actions" => {
                let value = iter.next().ok_or("--actions needs a list of names")?;
                config.actions = parse_actions(&value)?;
            }
            "--seconds" => {
                let value = iter.next().ok_or("--seconds needs a number")?;
                let seconds: f64 = value
                    .parse()
                    .map_err(|_| format!("invalid seconds {value:?}"))?;
                if !seconds.is_finite() || seconds < 0.0 {
                    return Err(format!(
                        "seconds must be finite and non-negative, got {value:?}"
                    ));
                }
                config.run_for = Duration::from_secs_f64(seconds);
            }
            "--leave" => {
                let value = iter.next().ok_or("--leave needs clean or silence")?;
                config.ending = match value.as_str() {
                    "clean" => Ending::CleanLeave,
                    "silence" => Ending::Silence,
                    other => return Err(format!("unknown leave {other:?}; use clean or silence")),
                };
            }
            "--cert" => {
                let value = iter.next().ok_or("--cert needs a PEM path")?;
                certificate_path = Some(PathBuf::from(value));
            }
            "--freeze-ms" => {
                let value = iter.next().ok_or("--freeze-ms needs milliseconds")?;
                freeze_ms = Some(
                    value
                        .parse::<u64>()
                        .map_err(|_| format!("invalid freeze milliseconds {value:?}"))?,
                );
            }
            "--freeze-delay-ms" => {
                let value = iter.next().ok_or("--freeze-delay-ms needs milliseconds")?;
                freeze_delay_ms = Some(
                    value
                        .parse::<u64>()
                        .map_err(|_| format!("invalid freeze delay milliseconds {value:?}"))?,
                );
            }
            "--handshake-delay-ms" => {
                let value = iter
                    .next()
                    .ok_or("--handshake-delay-ms needs milliseconds")?;
                handshake_delay_ms = Some(
                    value
                        .parse::<u64>()
                        .map_err(|_| format!("invalid handshake delay milliseconds {value:?}"))?,
                );
            }
            "--reconnect" => reconnects = reconnects.saturating_add(1),
            "--reconnects" => {
                let value = iter.next().ok_or("--reconnects needs a count")?;
                reconnects = value
                    .parse()
                    .map_err(|_| format!("invalid reconnect count {value:?}"))?;
            }
            other if other.starts_with("--") => return Err(format!("unknown option {other:?}")),
            other => {
                if address.is_some() {
                    return Err(format!("unexpected extra positional {other:?}"));
                }
                let parsed: SocketAddr = other
                    .parse()
                    .map_err(|_| format!("invalid address {other:?}"))?;
                if !parsed.ip().is_loopback() {
                    return Err(format!("address must be loopback, got {parsed}"));
                }
                address = Some(parsed);
            }
        }
    }
    config.freeze = match (freeze_ms, freeze_delay_ms) {
        (Some(duration), Some(delay)) => Some(FreezeOptions {
            duration: Duration::from_millis(duration),
            delay: Duration::from_millis(delay),
        }),
        (None, None) => None,
        _ => return Err("--freeze-ms and --freeze-delay-ms must be given together".to_owned()),
    };
    config.handshake_delay = handshake_delay_ms.map(Duration::from_millis);
    Ok(Cli {
        address: address.ok_or("missing 127.0.0.1:PORT address")?,
        config,
        reconnects,
        certificate_path: certificate_path.ok_or("missing --cert PATH")?,
    })
}

/// Parse the process arguments, skipping the program name.
///
/// # Errors
/// Returns the same message as [`parse_args`].
pub fn parse_process_args() -> Result<Cli, String> {
    parse_args(std::env::args().skip(1))
}

/// One-line usage for the CLI.
#[must_use]
pub const fn usage() -> &'static str {
    "usage: everfall-sim-client <127.0.0.1:PORT> --cert PEM [--character UUID] [--world UUID] [--path stand|walk] [--actions light,heavy,block,aim,shoot,reload] [--seconds N] [--leave clean|silence] [--reconnect] [--freeze-ms N --freeze-delay-ms M] [--handshake-delay-ms N]"
}

/// Parse a comma-separated action script: NAME[:MS], with + joining a chord.
fn parse_actions(value: &str) -> Result<Vec<ActionStep>, String> {
    let mut steps = Vec::new();
    for item in value.split(',') {
        let item = item.trim();
        if item.is_empty() {
            return Err("--actions has an empty step".to_owned());
        }
        let (names, hold_ms) = match item.split_once(':') {
            Some((names, ms)) => {
                let ms: u64 = ms
                    .parse()
                    .map_err(|_| format!("invalid action milliseconds {ms:?}"))?;
                if ms == 0 {
                    return Err("action milliseconds must be positive".to_owned());
                }
                (names, Some(ms))
            }
            None => (item, None),
        };
        let mut step = ActionStep {
            press: false,
            hold_attack: false,
            secondary: false,
            hold: Duration::from_millis(0),
        };
        let mut default_ms = 250_u64;
        for name in names.split('+') {
            let word = name.trim();
            let ms = match word {
                "light" | "shoot" => {
                    step.press = true;
                    250
                }
                "heavy" => {
                    step.press = true;
                    step.hold_attack = true;
                    800
                }
                "block" | "aim" => {
                    step.secondary = true;
                    1_000
                }
                "reload" => 1_600,
                "idle" => 500,
                other => {
                    return Err(format!(
                        "unknown action {other:?}; use light, heavy, block, aim, shoot, reload or idle"
                    ));
                }
            };
            default_ms = default_ms.max(ms);
        }
        step.hold = Duration::from_millis(hold_ms.unwrap_or(default_ms));
        steps.push(step);
    }
    Ok(steps)
}

fn parse_uuid(flag: &str, value: Option<String>) -> Result<String, String> {
    let value = value.ok_or_else(|| format!("{flag} needs a UUID"))?;
    if is_uuid(&value) {
        Ok(value)
    } else {
        Err(format!(
            "{flag} must be a lower-case dashed UUID, got {value:?}"
        ))
    }
}

fn is_uuid(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 36
        && bytes.iter().enumerate().all(|(index, byte)| match index {
            8 | 13 | 18 | 23 => *byte == b'-',
            _ => byte.is_ascii_digit() || (b'a'..=b'f').contains(byte),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_flag_and_path_parse() {
        let cli = parse_args([
            "127.0.0.1:9000".to_owned(),
            "--cert".to_owned(),
            "server.pem".to_owned(),
            "--path".to_owned(),
            "walk".to_owned(),
            "--seconds".to_owned(),
            "1.5".to_owned(),
            "--leave".to_owned(),
            "silence".to_owned(),
            "--reconnect".to_owned(),
        ])
        .expect("valid args");
        assert_eq!(cli.address.port(), 9000);
        assert_eq!(cli.config.path, PathMode::Walk);
        assert_eq!(cli.config.ending, Ending::Silence);
        assert_eq!(cli.config.run_for, Duration::from_millis(1500));
        assert_eq!(cli.reconnects, 1);
        assert_eq!(cli.certificate_path, PathBuf::from("server.pem"));
        assert_eq!(cli.config.freeze, None);
        let frozen = parse_args([
            "127.0.0.1:9000".to_owned(),
            "--cert".to_owned(),
            "server.pem".to_owned(),
            "--freeze-ms".to_owned(),
            "2500".to_owned(),
            "--freeze-delay-ms".to_owned(),
            "1000".to_owned(),
            "--handshake-delay-ms".to_owned(),
            "1000".to_owned(),
        ])
        .expect("frozen args");
        assert_eq!(
            frozen.config.handshake_delay,
            Some(Duration::from_millis(1000))
        );
        assert_eq!(
            frozen.config.freeze,
            Some(FreezeOptions {
                duration: Duration::from_millis(2500),
                delay: Duration::from_millis(1000),
            })
        );
    }

    #[test]
    fn default_character_is_own_and_character_is_selectable() {
        let default = RunConfig::default();
        let first = everfall_identity::character_for_instance(Some(1));
        let second = everfall_identity::character_for_instance(Some(2));
        let third = everfall_identity::character_for_instance(Some(3));
        assert_eq!(default.character_id, third);
        assert_ne!(default.character_id, first);
        assert_ne!(default.character_id, second);
        let chosen = parse_args([
            "127.0.0.1:9000".to_owned(),
            "--cert".to_owned(),
            "server.pem".to_owned(),
            "--character".to_owned(),
            everfall_identity::character_for_instance(Some(4)),
        ])
        .expect("character option");
        assert_eq!(
            chosen.config.character_id,
            everfall_identity::character_for_instance(Some(4))
        );
        assert_ne!(chosen.config.character_id, default.character_id);
        let bad = parse_args([
            "127.0.0.1:9000".to_owned(),
            "--cert".to_owned(),
            "server.pem".to_owned(),
            "--character".to_owned(),
            "not-a-uuid".to_owned(),
        ])
        .expect_err("bad character");
        assert!(bad.contains("--character"), "{bad}");
    }

    #[test]
    fn default_world_is_real_clients_and_world_is_selectable() {
        assert_eq!(
            RunConfig::default().world_id,
            "00000000-0000-4000-8000-000000000002"
        );
        let chosen = parse_args([
            "127.0.0.1:9000".to_owned(),
            "--cert".to_owned(),
            "server.pem".to_owned(),
            "--world".to_owned(),
            "00000000-0000-4000-8000-000000000005".to_owned(),
        ])
        .expect("world option");
        assert_eq!(
            chosen.config.world_id,
            "00000000-0000-4000-8000-000000000005"
        );
        let bad = parse_args([
            "127.0.0.1:9000".to_owned(),
            "--cert".to_owned(),
            "server.pem".to_owned(),
            "--world".to_owned(),
            "not-a-uuid".to_owned(),
        ])
        .expect_err("bad world");
        assert!(bad.contains("--world"), "{bad}");
    }

    #[test]
    fn actions_parse_names_chords_and_durations() {
        let cli = parse_args([
            "127.0.0.1:9000".to_owned(),
            "--cert".to_owned(),
            "server.pem".to_owned(),
            "--actions".to_owned(),
            "light,heavy:800,block,aim,shoot,reload:1600,aim+shoot:100".to_owned(),
        ])
        .expect("actions");
        let steps = cli.config.actions;
        assert_eq!(steps.len(), 7);
        assert!(steps[0].press && !steps[0].secondary);
        assert_eq!(steps[0].hold, Duration::from_millis(250));
        assert!(steps[1].press && steps[1].hold_attack);
        assert_eq!(steps[1].hold, Duration::from_millis(800));
        assert!(steps[2].secondary && !steps[2].press);
        assert!(steps[3].secondary);
        assert!(steps[4].press && !steps[4].hold_attack);
        assert!(!steps[5].press && !steps[5].hold_attack && !steps[5].secondary);
        assert_eq!(steps[5].hold, Duration::from_millis(1600));
        assert!(steps[6].press && steps[6].secondary);
        assert_eq!(steps[6].hold, Duration::from_millis(100));
        let bad = parse_args([
            "127.0.0.1:9000".to_owned(),
            "--cert".to_owned(),
            "server.pem".to_owned(),
            "--actions".to_owned(),
            "dance".to_owned(),
        ])
        .expect_err("unknown action");
        assert!(bad.contains("--actions") || bad.contains("dance"), "{bad}");
    }

    #[test]
    fn a_non_loopback_address_is_refused() {
        let error = parse_args([
            "192.0.2.10:9000".to_owned(),
            "--cert".to_owned(),
            "server.pem".to_owned(),
        ])
        .expect_err("non-loopback must be refused");
        assert!(error.contains("loopback"), "{error}");
    }
}
