//! Server-initiated datagrams: the time answer and the paced ladder.

use std::net::SocketAddr;
use std::time::Instant;

use everfall_net::Server;
use everfall_world::WorldClock;

use crate::clock_ms;
use crate::log;
use crate::sessions::{Pumped, Sessions};

/// Answer the client's time sync with the world's own clock.
///
/// The world's `time_of_day` is `origin + elapsed`, where the origin is the one the
/// measured capture implies and `elapsed` is this process's own monotonic time, so
/// the value is authored here and not replayed. What the counter's unit is stays
/// unmeasured (see `everfall_sim::WorldClock` and `research/findings/2026-12-03-time-messages-shared-host.md`).
pub(crate) fn answer_time(
    sessions: &mut Sessions,
    server: &mut Server,
    peer: SocketAddr,
    facet: Option<u64>,
    start: Instant,
) {
    let clock = WorldClock::with_captured_origin();
    let time_of_day = clock.time_of_day(start.elapsed());
    let now = clock_ms(start);
    match sessions.answer_time(peer, TIME_ACTOR_WORD0, time_of_day, now) {
        Ok(replies) => {
            if replies.is_empty() {
                log::log_peer(
                    peer,
                    format_args!(
                        "time replies deferred until the chunk burst ends: facet {facet:?}, time_of_day {time_of_day}"
                    ),
                );
                return;
            }
            for reply in replies {
                match server.send_application_data(peer, &reply) {
                    Ok(sent) => {
                        log::log_peer(peer, format_args!("time reply sent: {sent} bytes"));
                    }
                    Err(error) => {
                        log::log_peer(peer, format_args!("time reply failed: {error}"));
                    }
                }
            }
            log::log_peer(
                peer,
                format_args!("time answered: facet {facet:?}, time_of_day {time_of_day}"),
            );
        }
        Err(error) => log::log_peer(peer, format_args!("time reply error: {error}")),
    }
}

/// The actor head word the time replies carry.
///
/// The client's own `0x1098` head names this player; the corner is that the server
/// does not own the actor id yet (it is the value `ClientAddEntryMsg` hands the
/// client), so the captured word is used and the fact is stated rather than hidden.
const TIME_ACTOR_WORD0: u64 = 0xbf85_314b_bc4a_951a;

/// Send each peer's due post-registration datagram, then every reliable record
/// whose ACK is overdue.
pub(crate) fn pump_ladder(sessions: &mut Sessions, server: &mut Server, start: Instant) {
    let now = clock_ms(start);
    for action in sessions.pump(now) {
        match action {
            Pumped::Ladder { peer, datagram } => {
                match server.send_application_data(peer, &datagram) {
                    Ok(sent) => log::log_peer(peer, format_args!("ladder sent: {sent} bytes")),
                    Err(error) => {
                        log::log_peer(peer, format_args!("ladder send failed: {error}"));
                    }
                }
            }
            Pumped::Resend {
                peer,
                datagram,
                in_flight,
            } => match server.send_application_data(peer, &datagram) {
                Ok(sent) => log::log_peer(
                    peer,
                    format_args!("resent: {sent} bytes ({in_flight} reliable record(s) in flight)"),
                ),
                Err(error) => log::log_peer(peer, format_args!("resend failed: {error}")),
            },
            Pumped::LadderError { peer, error } => {
                log::log_peer(peer, format_args!("ladder error: {error}"));
            }
            Pumped::ResendError { peer, error } => {
                log::log_peer(peer, format_args!("resend error: {error}"));
            }
            Pumped::Stalled { peer, report } => {
                let chunk = report.chunk.map_or_else(
                    || "-".to_owned(),
                    |(index, count)| format!("{index}/{count}"),
                );
                let rung = report
                    .rung
                    .map_or_else(|| "-".to_owned(), |rung| format!("{rung:?}"));
                log::log_peer(
                    peer,
                    format_args!(
                        "reliable stalled: wire={:#x} rung={rung} envelope={} message_seq={} reliable_seq={} chunk={chunk} payload={} bytes resends={} in_flight={}",
                        report.wire_id,
                        report.envelope,
                        report.message_seq,
                        report.reliable_seq,
                        report.payload_len,
                        report.resends,
                        report.in_flight
                    ),
                );
            }
        }
    }
}
