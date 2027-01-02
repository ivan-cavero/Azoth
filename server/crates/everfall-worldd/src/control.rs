//! Local session-close control over the inherited stdin mailslot.
//!
//! `efm` creates a private mailslot restricted to the current Windows user,
//! spawns `worldd` with its server handle as stdin and
//! `EVERFALL_WORLD_CONTROL=1`, and later connects by name from a fresh `efm`
//! process. The channel accepts only a read-only session lookup by loopback
//! port and a generation-conditional session close; there is no generic admin
//! command. The session generation and process instance reject old, duplicate,
//! foreign and ambiguous orders.

use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write as _};
use std::net::SocketAddr;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use everfall_net::Server;

use crate::config::world_control_enabled;
use crate::input_log::InputLog;
use crate::log;
use crate::sessions::{CloseOutcome, PlaceOutcome, PortLookup, Sessions};

const MAX_REQUEST_BYTES: usize = 256;
const MAX_TOKEN_BYTES: usize = 64;
const REPLY_MAILSLOT_PREFIX: &str = r"\\.\mailslot\everfall-efm-";

/// Reader side of the inherited control channel, enabled only when efm launched it.
#[derive(Debug)]
pub(crate) struct Control {
    lines: Receiver<String>,
}

impl Control {
    /// Start reading stdin only when the launcher set the control environment switch.
    pub(crate) fn from_env() -> Option<Self> {
        world_control_enabled().then(Self::start)
    }

    fn start() -> Self {
        let (sender, lines) = mpsc::channel();
        let spawned = thread::Builder::new()
            .name("world-control".into())
            .spawn(move || read_requests(&sender));
        if let Err(error) = spawned {
            log::log(format_args!("control: reader thread failed: {error}"));
        }
        Self { lines }
    }

    fn take(&self) -> Vec<String> {
        self.lines.try_iter().collect()
    }
}

fn read_requests(sender: &Sender<String>) {
    let stdin = std::io::stdin();
    let mut reader = BufReader::new(stdin.lock());
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let line = line.trim_end_matches(['\r', '\n']);
                if line.is_empty() || line.len() > MAX_REQUEST_BYTES {
                    continue;
                }
                if sender.send(line.to_owned()).is_err() {
                    break;
                }
            }
        }
    }
}

/// One reply routed back to the caller's per-request mailslot.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Answer {
    pub(crate) reply_token: String,
    pub(crate) line: String,
}

/// Process all pending control lines this loop turn.
pub(crate) fn serve(
    control: Option<&Control>,
    sessions: &mut Sessions,
    server: &mut Server,
    input_logs: &mut HashMap<SocketAddr, InputLog>,
) {
    let Some(control) = control else {
        return;
    };
    for line in control.take() {
        if let Some(answer) = answer_line(sessions, server, input_logs, &line) {
            write_reply(&answer);
        }
    }
}

/// Answer one control line. `None` means it cannot be routed or is not a control command.
pub(crate) fn answer_line(
    sessions: &mut Sessions,
    server: &mut Server,
    input_logs: &mut HashMap<SocketAddr, InputLog>,
    line: &str,
) -> Option<Answer> {
    if line.len() > MAX_REQUEST_BYTES {
        return None;
    }
    let fields: Vec<&str> = line.split(' ').collect();
    match fields.as_slice() {
        ["session", token, port] => {
            let token = control_token(token)?;
            let Some(port) = canonical_u16(port) else {
                return Some(error(token, "invalid"));
            };
            Some(match sessions.port_lookup(port) {
                PortLookup::None => reply(token, format!("session {token} none")),
                PortLookup::One { generation } => reply(
                    token,
                    format!("session {token} {} {generation}", sessions.instance()),
                ),
                PortLookup::Ambiguous => error(token, "ambiguous"),
            })
        }
        ["close", token, instance, generation] => {
            let token = control_token(token)?;
            let (Some(instance), Some(generation)) =
                (canonical_u64(instance), canonical_u64(generation))
            else {
                return Some(error(token, "invalid"));
            };
            Some(match sessions.close_generation(instance, generation) {
                CloseOutcome::Closed { peer } => {
                    input_logs.remove(&peer);
                    let transport_removed = server.remove(peer);
                    log::log_peer(
                        peer,
                        format_args!(
                            "Closed: control close generation={generation} transport_removed={transport_removed}"
                        ),
                    );
                    reply(token, format!("close {token} closed {generation}"))
                }
                CloseOutcome::Rejected(reason) => {
                    log::log(format_args!(
                        "control: rejected close instance={instance} generation={generation} reason={}",
                        reason.as_str()
                    ));
                    reply(token, format!("close {token} rejected {}", reason.as_str()))
                }
            })
        }
        ["place", token, instance, generation, x, y] => {
            let token = control_token(token)?;
            let (Some(instance), Some(generation)) =
                (canonical_u64(instance), canonical_u64(generation))
            else {
                return Some(error(token, "invalid"));
            };
            let (Some(x), Some(y)) = (canonical_f32(x), canonical_f32(y)) else {
                return Some(error(token, "invalid"));
            };
            Some(
                match sessions.place_generation(instance, generation, x, y) {
                    PlaceOutcome::Placed { peer } => {
                        log::log_peer(
                            peer,
                            format_args!("control place generation={generation} x={x:.3} y={y:.3}"),
                        );
                        reply(token, format!("place {token} placed {generation}"))
                    }
                    PlaceOutcome::Rejected(reason) => {
                        log::log(format_args!(
                            "control: rejected place instance={instance} generation={generation} reason={}",
                            reason.as_str()
                        ));
                        reply(token, format!("place {token} rejected {}", reason.as_str()))
                    }
                },
            )
        }
        ["creature", token, rest @ ..] => {
            let token = control_token(token)?;
            Some(answer_creature(sessions, token, rest))
        }
        ["session" | "close" | "place" | "error", token, ..] => {
            let token = control_token(token)?;
            Some(error(token, "invalid"))
        }
        _ => None,
    }
}

fn answer_creature(sessions: &mut Sessions, token: &str, fields: &[&str]) -> Answer {
    match fields {
        ["reset"] => {
            if sessions.reset_test_creature() {
                log::log(format_args!("test-creature reset"));
                reply(token, format!("creature {token} reset"))
            } else {
                reply(token, format!("creature {token} rejected no-creature"))
            }
        }
        ["pose", state, sequence] => {
            let (Some(state), Some(sequence)) = (canonical_u16(state), canonical_u16(sequence))
            else {
                return error(token, "invalid");
            };
            if sessions.pose_test_creature(state, Some(sequence)) {
                log::log(format_args!(
                    "test-creature pose state={state} sequence={sequence}"
                ));
                reply(token, format!("creature {token} pose {state} {sequence}"))
            } else {
                reply(token, format!("creature {token} rejected no-creature"))
            }
        }
        ["damage", amount] => {
            let Some(amount) = canonical_u32(amount) else {
                return error(token, "invalid");
            };
            match sessions.damage_test_creature(amount) {
                Some((health, max, dead)) => {
                    log::log(format_args!(
                        "test-creature damage amount={amount} health={health} max={max} dead={dead}"
                    ));
                    reply(
                        token,
                        format!("creature {token} damage {health} {max} {}", u8::from(dead)),
                    )
                }
                None => reply(token, format!("creature {token} rejected no-creature")),
            }
        }
        _ => error(token, "invalid"),
    }
}

fn control_token(text: &str) -> Option<&str> {
    let valid = !text.is_empty()
        && text.len() <= MAX_TOKEN_BYTES
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
    valid.then_some(text)
}

fn canonical_u32(text: &str) -> Option<u32> {
    canonical_u64(text).and_then(|value| u32::try_from(value).ok())
}

fn canonical_u16(text: &str) -> Option<u16> {
    canonical_u64(text).and_then(|value| u16::try_from(value).ok())
}

fn canonical_f32(text: &str) -> Option<f32> {
    if text.is_empty() || text.len() > 32 {
        return None;
    }
    let value: f32 = text.parse().ok()?;
    (value.is_finite() && value.abs() <= 100_000.0).then_some(value)
}

fn canonical_u64(text: &str) -> Option<u64> {
    if text.is_empty() || text.len() > 20 || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if text.len() > 1 && text.starts_with('0') {
        return None;
    }
    text.parse::<u64>().ok()
}

fn reply(token: &str, line: String) -> Answer {
    Answer {
        reply_token: token.to_owned(),
        line,
    }
}

fn error(token: &str, reason: &str) -> Answer {
    reply(token, format!("error {token} {reason}"))
}

fn write_reply(answer: &Answer) {
    if control_token(&answer.reply_token).is_none() {
        return;
    }
    let path = format!("{REPLY_MAILSLOT_PREFIX}{}", answer.reply_token);
    let Ok(mut slot) = OpenOptions::new().write(true).open(path) else {
        return;
    };
    let mut bytes = answer.line.as_bytes().to_vec();
    bytes.push(b'\n');
    let _ = slot.write_all(&bytes);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::InputVerbosity;
    use crate::sessions::TrialConfig;
    use crate::sessions::test_support::{
        CLOCK_MS, CONNECT_REQUEST, answered_replies, hex_bytes, peer, v3_registration,
        walking_record,
    };
    use crate::tick::{TickStats, world_tick};
    use everfall_net::RsaIdentity;
    use std::time::Instant;

    fn test_server() -> Server {
        let identity = RsaIdentity::generate().expect("identity");
        Server::bind("127.0.0.1:0".parse().expect("bind addr"), &identity).expect("bind server")
    }

    fn answer(
        sessions: &mut Sessions,
        server: &mut Server,
        input_logs: &mut HashMap<SocketAddr, InputLog>,
        line: &str,
    ) -> String {
        answer_line(sessions, server, input_logs, line)
            .expect("routable control line")
            .line
    }

    fn parsed_fields(line: &str) -> Vec<&str> {
        line.split(' ').collect()
    }

    fn connect_two_visible() -> (Sessions, SocketAddr, SocketAddr) {
        let actors = [[1; 16], [2; 16]];
        let trial = TrialConfig {
            actors: actors.to_vec(),
            catalog: vec![],
        };
        let mut sessions = Sessions::with_instance(trial, Vec::new(), 0x1111);
        let [a, b] = [27001, 27002].map(peer);
        sessions.connect(a).expect("connect A");
        sessions.connect(b).expect("connect B");
        sessions.observe_inputs(a, &[walking_record(0.0, 0.0)], 0, CLOCK_MS);
        sessions.observe_inputs(b, &[walking_record(1.0, 0.0)], 0, CLOCK_MS);
        sessions.drain_movement(0, CLOCK_MS);
        for (address, instance) in [(a, 1_i64), (b, 2)] {
            answered_replies(sessions.on_app_data(address, &hex_bytes(CONNECT_REQUEST), CLOCK_MS));
            let character = everfall_identity::character_for_instance(Some(instance));
            answered_replies(sessions.on_app_data(
                address,
                &v3_registration(&character),
                CLOCK_MS + 100,
            ));
        }
        sessions.refresh_remote_actors(10.0);
        assert_eq!(sessions.pending_remote_len(b).expect("peer exists"), 1);
        (sessions, a, b)
    }

    #[test]
    fn control_close_retires_only_a_and_b_gets_the_leave_immediately() {
        let (mut sessions, a, b) = connect_two_visible();
        let mut server = test_server();
        let mut input_logs = HashMap::from([
            (a, InputLog::new(InputVerbosity::Summary)),
            (b, InputLog::new(InputVerbosity::Summary)),
        ]);

        let query = answer(
            &mut sessions,
            &mut server,
            &mut input_logs,
            "session q1 27001",
        );
        let fields = parsed_fields(&query);
        assert_eq!(&fields[..3], ["session", "q1", "4369"]);
        let generation: u64 = fields[3].parse().expect("generation");
        assert_eq!(generation, 1);

        let closed = answer(
            &mut sessions,
            &mut server,
            &mut input_logs,
            &format!("close c1 4369 {generation}"),
        );
        assert_eq!(closed, format!("close c1 closed {generation}"));
        assert!(!sessions.contains_peer(a));
        assert!(sessions.contains_peer(b));
        assert!(!input_logs.contains_key(&a));
        assert!(input_logs.contains_key(&b));

        // The normal world tick refreshes remote actors and leaves B active.
        let mut stats = TickStats::new();
        let disconnected = world_tick(1, 0, &mut stats, &mut sessions, 0, CLOCK_MS, None);
        assert!(disconnected.is_empty());
        assert!(sessions.contains_peer(b));
        assert_eq!(sessions.remote_changes(b).expect("peer exists").left, 1);
        assert_eq!(sessions.pending_remote_len(b).expect("peer exists"), 1);
        assert!(!matches!(
            sessions.on_app_data(b, &[], CLOCK_MS),
            crate::sessions::Outgoing::Dropped
        ));

        // A duplicate or old order is rejected and never touches B.
        let duplicate = answer(
            &mut sessions,
            &mut server,
            &mut input_logs,
            &format!("close c2 4369 {generation}"),
        );
        assert_eq!(duplicate, "close c2 rejected unknown-generation");
        assert!(sessions.contains_peer(b));
    }

    #[test]
    fn reused_port_gets_a_new_generation_and_rejects_stale_or_foreign_orders() {
        let mut sessions = Sessions::with_instance(TrialConfig::default(), Vec::new(), 77);
        let mut server = test_server();
        let mut input_logs = HashMap::new();
        let addr = peer(27020);

        sessions.connect(addr).expect("first session");
        let first = sessions.peer_generation(addr).expect("generation");
        assert_eq!(
            answer(
                &mut sessions,
                &mut server,
                &mut input_logs,
                "session first 27020"
            ),
            format!("session first 77 {first}")
        );
        assert_eq!(
            answer(
                &mut sessions,
                &mut server,
                &mut input_logs,
                &format!("close end 77 {first}")
            ),
            format!("close end closed {first}")
        );
        assert!(!sessions.contains_peer(addr));

        sessions
            .connect(addr)
            .expect("replacement session on reused port");
        let second = sessions.peer_generation(addr).expect("new generation");
        assert_ne!(first, second, "generations are never reused");
        assert_eq!(
            answer(
                &mut sessions,
                &mut server,
                &mut input_logs,
                "session second 27020"
            ),
            format!("session second 77 {second}")
        );

        // An old generation (same port, new session) cannot close the replacement.
        assert_eq!(
            answer(
                &mut sessions,
                &mut server,
                &mut input_logs,
                &format!("close stale 77 {first}")
            ),
            "close stale rejected unknown-generation"
        );
        assert!(sessions.contains_peer(addr));
        assert_eq!(
            sessions.peer_generation(addr),
            Some(second),
            "replacement session is untouched"
        );

        // A foreign/old worldd instance cannot close this generation either.
        assert_eq!(
            answer(
                &mut sessions,
                &mut server,
                &mut input_logs,
                &format!("close foreign 78 {second}")
            ),
            "close foreign rejected foreign-instance"
        );
        assert!(sessions.contains_peer(addr));

        assert_eq!(
            answer(
                &mut sessions,
                &mut server,
                &mut input_logs,
                &format!("close current 77 {second}")
            ),
            format!("close current closed {second}")
        );
        assert!(!sessions.contains_peer(addr));
    }

    #[test]
    fn malformed_foreign_and_ambiguous_orders_are_rejected_without_side_effects() {
        let mut sessions = Sessions::with_instance(TrialConfig::default(), Vec::new(), 100);
        let mut server = test_server();
        let mut input_logs = HashMap::new();
        let a = peer(27001);
        let b = peer(27002);
        sessions.connect(a).expect("connect A");
        sessions.connect(b).expect("connect B");

        for line in [
            "shutdown",
            "stop world",
            "admin close 1",
            "session bad! 27001",
            "session q 27001 extra",
            "session q 0x1",
            "session q 27001",
            "close c 100",
            "close c 100 abc",
            "close c 0100 2",
            "close c 100 1 2",
            "error x invalid",
        ] {
            let _ = answer_line(&mut sessions, &mut server, &mut input_logs, line);
        }
        assert!(sessions.contains_peer(a));
        assert!(sessions.contains_peer(b));

        assert_eq!(
            answer(
                &mut sessions,
                &mut server,
                &mut input_logs,
                "session q 27099"
            ),
            "session q none"
        );
        assert_eq!(
            answer(
                &mut sessions,
                &mut server,
                &mut input_logs,
                "session q 27001"
            ),
            "session q 100 1"
        );
        assert_eq!(
            answer(
                &mut sessions,
                &mut server,
                &mut input_logs,
                "close foreign 101 1"
            ),
            "close foreign rejected foreign-instance"
        );
        assert!(sessions.contains_peer(a));

        // Two loopback addresses claiming the same port are ambiguous, not a guess.
        let same_port_a = SocketAddr::from(([127, 0, 0, 1], 27030));
        let same_port_b = SocketAddr::from(([127, 0, 0, 2], 27030));
        sessions.connect(same_port_a).expect("connect loopback 1");
        sessions.connect(same_port_b).expect("connect loopback 2");
        assert_eq!(
            answer(
                &mut sessions,
                &mut server,
                &mut input_logs,
                "session q 27030"
            ),
            "error q ambiguous"
        );
    }

    #[test]
    fn control_place_moves_only_the_named_generation() {
        let (mut sessions, a, b) = connect_two_visible();
        let mut server = test_server();
        let mut input_logs = HashMap::from([
            (a, InputLog::new(InputVerbosity::Summary)),
            (b, InputLog::new(InputVerbosity::Summary)),
        ]);
        let placed = answer(
            &mut sessions,
            &mut server,
            &mut input_logs,
            "place p1 4369 1 1.5 0.5",
        );
        assert_eq!(placed, "place p1 placed 1");
        let lines = sessions.refresh_remote_actors(10.0);
        assert!(
            lines.iter().any(|(peer, line)| *peer == b
                && line.contains("remote-actor move")
                && line.contains("x=1.500 y=0.500")),
            "B should see A at the placed point: {lines:?}"
        );
        assert_eq!(
            answer(
                &mut sessions,
                &mut server,
                &mut input_logs,
                "place p2 4369 9 3 4"
            ),
            "place p2 rejected unknown-generation"
        );
        assert_eq!(
            answer(
                &mut sessions,
                &mut server,
                &mut input_logs,
                "place p3 4369 1 nan 4"
            ),
            "error p3 invalid"
        );
        assert!(sessions.contains_peer(a) && sessions.contains_peer(b));
    }

    #[test]
    fn silence_fallback_still_closes_only_the_silent_peer() {
        let (mut sessions, a, b) = connect_two_visible();
        let mut server = test_server();
        let mut input_logs = HashMap::from([
            (a, InputLog::new(InputVerbosity::Summary)),
            (b, InputLog::new(InputVerbosity::Summary)),
        ]);

        // Standalone/no-control path: the 30 s silence event reaches the same cleanup.
        crate::inbound::handle_events(
            vec![everfall_net::Milestone::Closed {
                peer: a,
                reason: String::from("silent for 10 s"),
            }],
            &mut sessions,
            &mut server,
            &mut input_logs,
            Instant::now(),
            InputVerbosity::Summary,
            None,
        );
        assert!(!sessions.contains_peer(a));
        assert!(sessions.contains_peer(b));

        let mut stats = TickStats::new();
        let disconnected = world_tick(1, 0, &mut stats, &mut sessions, 0, CLOCK_MS, None);
        assert!(disconnected.is_empty());
        assert_eq!(sessions.remote_changes(b).expect("peer exists").left, 1);
    }
}
