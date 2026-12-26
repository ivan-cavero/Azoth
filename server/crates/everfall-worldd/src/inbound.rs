//! Transport events in: route them to peer sessions, report and reply.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::net::SocketAddr;
use std::time::Instant;

use everfall_net::{Milestone, Server};
use everfall_world::RepAnswer;

use crate::config::InputVerbosity;
use crate::input_log::InputLog;
use crate::log::{self, actor_guid_hex};
use crate::outbound::answer_time;
use crate::sessions::{Outgoing, Sessions};
use crate::{clock_ms, elapsed_ms};

/// Route one step's transport events to their peer sessions and replies.
pub(crate) fn handle_events(
    events: Vec<Milestone>,
    sessions: &mut Sessions,
    server: &mut Server,
    input_logs: &mut HashMap<SocketAddr, InputLog>,
    start: Instant,
    verbosity: InputVerbosity,
) -> Result<(), String> {
    for event in events {
        match event {
            Milestone::Datagram { from, bytes } => {
                log::log_peer(
                    from,
                    format_args!("datagram received: {bytes} bytes from {from}"),
                );
            }
            Milestone::FlightSent { to, bytes } => {
                log::log_peer(to, format_args!("flight sent: {bytes} bytes to {to}"));
            }
            Milestone::Connected { peer } => {
                log::log_peer(peer, format_args!("Connected"));
                sessions.connect(peer)?;
                match sessions.peer_actor(peer) {
                    Some(actor) => {
                        log::log_peer(
                            peer,
                            format_args!("session actor={}", actor_guid_hex(actor)),
                        );
                    }
                    None => log::log_peer(peer, format_args!("session actor=(none)")),
                }
                if let Some(generation) = sessions.peer_generation(peer) {
                    log::log_peer(peer, format_args!("session generation={generation}"));
                }
                input_logs.insert(peer, InputLog::new(verbosity));
            }
            Milestone::ApplicationData { peer, data } => {
                log::log_peer(peer, format_args!("application data: {} bytes", data.len()));
                let outgoing = sessions.on_app_data(peer, &data, clock_ms(start));
                if !matches!(&outgoing, Outgoing::Dropped) {
                    let input_log = input_logs
                        .entry(peer)
                        .or_insert_with(|| InputLog::new(verbosity));
                    answer(sessions, server, peer, outgoing, start, input_log);
                }
            }
            Milestone::CloseNotify { peer } => {
                sessions.remove(peer);
                input_logs.remove(&peer);
                log::log_peer(peer, format_args!("close_notify"));
            }
            Milestone::Closed { peer, reason } => {
                sessions.remove(peer);
                input_logs.remove(&peer);
                log::log_peer(peer, format_args!("Closed: {reason}"));
            }
        }
    }
    Ok(())
}

/// Log one line per equip/unequip request this datagram carried.
fn log_inventory_results(
    peer: SocketAddr,
    results: &[Result<everfall_world::InventoryRecord, everfall_world::DispatchError>],
) {
    for result in results {
        match result {
            Ok(record) => log::log_peer(
                peer,
                format_args!(
                    "inventory: {} actor={:#x} slot={} place={:?} decision={:?}",
                    record.card,
                    record.actor.word0(),
                    record.slot,
                    record.place,
                    record.decision
                ),
            ),
            Err(error) => {
                log::log_peer(peer, format_args!("inventory: ignored ({error})"));
            }
        }
    }
}

/// Format a 16-byte RFC-order character UUID as canonical lower-case text.
fn character_uuid_string(character_id: [u8; 16]) -> String {
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        character_id[0],
        character_id[1],
        character_id[2],
        character_id[3],
        character_id[4],
        character_id[5],
        character_id[6],
        character_id[7],
        character_id[8],
        character_id[9],
        character_id[10],
        character_id[11],
        character_id[12],
        character_id[13],
        character_id[14],
        character_id[15]
    )
}

/// Hand one decrypted datagram's answer to the world and send every reply it
/// returns.
///
/// The world's answer also carries what the datagram CONTAINED, which is printed
/// before the replies leave: the inbound side is the measurement, and this
/// function reports it without touching a reply byte.
fn answer(
    sessions: &mut Sessions,
    server: &mut Server,
    peer: SocketAddr,
    outgoing: Outgoing,
    start: Instant,
    input_log: &mut InputLog,
) {
    match outgoing {
        Outgoing::Dropped => {}
        Outgoing::Error(error) => {
            log::log_peer(peer, format_args!("rep error: {error}"));
        }
        Outgoing::Answered {
            answer,
            retained_objectives,
            time_taught,
            time_facet,
            connect_answered,
            v3_answered_now,
        } => {
            report_inbound(peer, &answer, input_log);
            for line in
                sessions.observe_inputs(peer, &answer.records, elapsed_ms(start), clock_ms(start))
            {
                log::log_peer(peer, format_args!("{line}"));
            }
            for (peer, line) in sessions.share_step(peer, elapsed_ms(start), clock_ms(start)) {
                log::log_peer(peer, format_args!("{line}"));
            }
            for result in &answer.journal {
                match result {
                    Ok(record) => log::log_peer(
                        peer,
                        format_args!("journal: {} decision={:?}", record.card, record.decision),
                    ),
                    Err(error) => {
                        log::log_peer(peer, format_args!("journal: ignored ({error})"));
                    }
                }
            }
            log_inventory_results(peer, &answer.inventory);
            if let Some(ids) = retained_objectives {
                log::log_peer(
                    peer,
                    format_args!("journal: retained={ids:x?} application=unverified"),
                );
            }
            if answer.replies.is_empty() {
                log::log_peer(peer, format_args!("no carrier reply"));
            }
            for reply in &answer.replies {
                match server.send_application_data(peer, reply) {
                    Ok(sent) => log::log_peer(peer, format_args!("rep reply sent: {sent} bytes")),
                    Err(error) => log::log_peer(peer, format_args!("rep reply failed: {error}")),
                }
            }
            if time_taught {
                answer_time(sessions, server, peer, time_facet, start);
            }
            if let Some(count) = connect_answered {
                log::log_peer(
                    peer,
                    format_args!(
                        "connect request answered ({count}): acceptance flight sent{}",
                        if count == 1 {
                            ""
                        } else {
                            " again -- the client asked for a Carrier connection after the REP one was accepted"
                        }
                    ),
                );
            }
            if v3_answered_now {
                let character = answer
                    .character_id
                    .map_or_else(|| "(none)".to_owned(), character_uuid_string);
                log::log_peer(
                    peer,
                    format_args!(
                        "registration answered: character_id={character} - the client should now pass WaitingForREPConnection"
                    ),
                );
                log::log_peer(
                    peer,
                    format_args!(
                        "===== ACTOR CONNECTION WINDOW OPEN: every record the client sends from here is logged below, answered or not, until its actor game connection times out ====="
                    ),
                );
            }
        }
    }
}

/// Print one inbound datagram the way the operator reads it: the envelope, then
/// every record the client sent with the verdict the world reached for it.
///
/// The verdict comes from the same pass that decided the replies, so this line
/// cannot disagree with what actually went out. It reports, it never decides.
fn report_inbound(peer: SocketAddr, answer: &RepAnswer, input_log: &mut InputLog) {
    log::log_peer(
        peer,
        format_args!(
            "inbound datagram: envelope {}, {}, {} record(s)",
            answer
                .envelope_sequence
                .map_or_else(|| String::from("(undecoded)"), |seq| seq.to_string()),
            if answer.compressed {
                "lz4"
            } else {
                "plaintext"
            },
            answer.records.len()
        ),
    );
    if let Some(error) = &answer.parse_error {
        log::log_peer(peer, format_args!("inbound datagram NOT PARSED: {error}"));
    }
    for record in &answer.records {
        let system = record
            .system_message_id
            .map_or_else(String::new, |id| format!(" sys {id:#04x}"));
        log::log_peer(
            peer,
            format_args!(
                "    record {}: channel {} flags {:#04x}{system} payload {} bytes head {} -> {}",
                record.index,
                record.channel,
                record.flags,
                record.payload_len,
                hex_head(&record.head),
                record.verdict.as_str()
            ),
        );
        for line in input_log.observe(record) {
            log::log_peer(peer, format_args!("{line}"));
        }
    }
}

/// The first bytes of a payload, lower-case hex, space separated.
fn hex_head(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 3);
    for byte in bytes {
        write!(out, "{byte:02x} ").expect("writing into a String cannot fail");
    }
    out.truncate(out.trim_end().len());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sessions::TrialConfig;
    use everfall_net::RsaIdentity;

    #[test]
    fn closed_event_retires_only_the_failed_peer() {
        let peer_a: SocketAddr = "127.0.0.1:27010".parse().expect("peer A");
        let peer_b: SocketAddr = "127.0.0.1:27011".parse().expect("peer B");
        let mut sessions = Sessions::new(TrialConfig::default(), Vec::new());
        sessions.connect(peer_a).expect("connect A");
        sessions.connect(peer_b).expect("connect B");
        let mut input_logs = HashMap::new();
        input_logs.insert(peer_a, InputLog::default());
        input_logs.insert(peer_b, InputLog::default());
        let identity = RsaIdentity::generate().expect("identity");
        let mut server = Server::bind("127.0.0.1:0".parse().expect("bind addr"), &identity)
            .expect("bind server");

        let result = handle_events(
            vec![Milestone::Closed {
                peer: peer_a,
                reason: String::from("dtls error: test"),
            }],
            &mut sessions,
            &mut server,
            &mut input_logs,
            Instant::now(),
            InputVerbosity::Summary,
        );

        assert!(result.is_ok());
        assert!(!input_logs.contains_key(&peer_a));
        assert!(input_logs.contains_key(&peer_b));
        assert_eq!(input_logs.len(), 1);
        assert!(matches!(
            sessions.on_app_data(peer_a, &[], 0),
            Outgoing::Dropped
        ));
        assert!(!matches!(
            sessions.on_app_data(peer_b, &[], 0),
            Outgoing::Dropped
        ));
    }

    #[test]
    fn character_uuid_formats_as_canonical_lowercase_uuid() {
        assert_eq!(
            character_uuid_string([
                0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee,
                0xff, 0x00,
            ]),
            "11223344-5566-7788-99aa-bbccddeeff00"
        );
    }
}
