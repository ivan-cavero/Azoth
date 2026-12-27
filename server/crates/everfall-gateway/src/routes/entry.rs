//! Loopback identity compare and redeem routes for worldd.
//!
//! When `EVERFALL_IDENTITY_COMPARE` is set the gateway opens a separate
//! loopback listener; the main listener (the one Caddy forwards) never answers
//! these routes. Requests are authenticated by the shared secret header and the
//! custom compare header, must carry the listener's Host, and have a fixed body:
//! `ticket=<32hex>` and optional `worldd=<16hex>`. The response returns the
//! character and world bound to the ticket; worldd compares the V3 declarations
//! itself. Compare is non-consuming; redeem consumes the chain once per worldd
//! process. No ticket or secret is logged.

use std::fmt::Write as _;
use std::io::{self, BufReader, Read, Write as _};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::app::State;
use crate::http::{Headers, ReadOutcome, Response, read_request_head, write_response};
use crate::routes::queue::{LookupOutcome, QueueTickets, RedeemOutcome, TicketIdentityView};
use crate::timefmt::unix_seconds;

pub(crate) const COMPARE_PATH: &str = "/prod/game/local/entry/compare";
pub(crate) const REDEEM_PATH: &str = "/prod/game/local/entry/redeem";
pub(crate) const COMPARE_HEADER: &str = "X-Everfall-Identity-Compare";
pub(crate) const COMPARE_HEADER_VALUE: &str = "1";
pub(crate) const SECRET_HEADER: &str = "X-Everfall-Identity-Secret";
/// Largest request body accepted (two short lines).
const MAX_COMPARE_BODY: usize = 512;
/// Compare connections are short-lived; a stalled client cannot hold the loop.
const COMPARE_READ_TIMEOUT: Duration = Duration::from_millis(250);

#[derive(Clone, PartialEq, Eq)]
struct EntryRequest {
    ticket: String,
    worldd: u64,
}

fn canonical_uuid(value: &str) -> Option<String> {
    let trimmed = value.trim();
    let hex: String = trimmed
        .chars()
        .filter(|character| *character != '-')
        .map(|character| character.to_ascii_lowercase())
        .collect();
    if hex.len() != 32 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    ))
}

fn parse_worldd_hex(value: &str) -> Option<u64> {
    let trimmed = value.trim();
    if trimmed.is_empty()
        || trimmed.len() > 16
        || !trimmed.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return None;
    }
    u64::from_str_radix(trimmed, 16).ok()
}

fn parse_body(body: &[u8]) -> Option<EntryRequest> {
    let text = core::str::from_utf8(body).ok()?;
    let mut ticket = None;
    let mut worldd = None;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let (key, value) = line.split_once('=')?;
        match key {
            "ticket" => {
                if ticket.replace(canonical_uuid(value)?).is_some() {
                    return None;
                }
            }
            "worldd" => {
                if worldd.replace(parse_worldd_hex(value)?).is_some() {
                    return None;
                }
            }
            _ => return None,
        }
    }
    Some(EntryRequest {
        ticket: ticket?,
        worldd: worldd.unwrap_or(0),
    })
}

fn hex32(bytes: [u8; 16]) -> String {
    let mut out = String::with_capacity(32);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn view_body(status: &str, view: Option<TicketIdentityView>) -> String {
    let Some(view) = view else {
        return format!("status={status}\n");
    };
    format!(
        "status=ok\nticket-match={}\ncharacter={}\nworld={}\n",
        view.kind.as_str(),
        hex32(view.character_id),
        hex32(view.world_id)
    )
}

/// Gateway response for the non-consuming compare route.
pub(crate) fn compare_response(tickets: &QueueTickets, body: &[u8]) -> Vec<u8> {
    compare_response_at(tickets, body, unix_seconds())
}

pub(crate) fn compare_response_at(tickets: &QueueTickets, body: &[u8], now: i64) -> Vec<u8> {
    match parse_body(body) {
        None => "status=bad-request\n".to_owned().into_bytes(),
        Some(request) => match tickets.lookup_at(&request.ticket, now) {
            LookupOutcome::Ok(view) => view_body("ok", Some(view)).into_bytes(),
            LookupOutcome::Unknown => view_body("unknown", None).into_bytes(),
            LookupOutcome::Expired => view_body("expired", None).into_bytes(),
        },
    }
}

/// Gateway response for the single-use redeem route.
pub(crate) fn redeem_response(tickets: &QueueTickets, body: &[u8]) -> Vec<u8> {
    redeem_response_at(tickets, body, unix_seconds())
}

pub(crate) fn redeem_response_at(tickets: &QueueTickets, body: &[u8], now: i64) -> Vec<u8> {
    match parse_body(body) {
        None => "status=bad-request\n".to_owned().into_bytes(),
        Some(request) => match tickets.redeem_at(&request.ticket, request.worldd, now) {
            RedeemOutcome::Ok(view) => view_body("ok", Some(view)).into_bytes(),
            RedeemOutcome::Unknown => view_body("unknown", None).into_bytes(),
            RedeemOutcome::Expired => view_body("expired", None).into_bytes(),
            RedeemOutcome::Reused => view_body("reused", None).into_bytes(),
        },
    }
}

/// Accept compare and redeem requests on the separate loopback listener.
pub(crate) fn accept_compare(
    listener: &TcpListener,
    state: &Arc<State>,
    stop: &Arc<AtomicBool>,
) -> io::Result<()> {
    let expected_host = listener.local_addr()?.to_string();
    loop {
        if stop.load(Ordering::SeqCst) {
            return Ok(());
        }
        match listener.accept() {
            Ok((stream, _peer)) => {
                if stop.load(Ordering::SeqCst) {
                    return Ok(());
                }
                handle_compare_connection(stream, state, &expected_host);
            }
            Err(error) => {
                if stop.load(Ordering::SeqCst) {
                    return Ok(());
                }
                if error.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(error);
            }
        }
    }
}

fn text_response(status: u16, content_type: &str, body: Vec<u8>) -> Response {
    let headers = vec![
        ("Content-Type".to_owned(), content_type.to_owned()),
        ("Content-Length".to_owned(), body.len().to_string()),
        ("Connection".to_owned(), "close".to_owned()),
    ];
    let mut response = Response::new(status, headers, body);
    response.reason = match status {
        400 => Some("Bad Request".to_owned()),
        403 => Some("Forbidden".to_owned()),
        404 => Some("Not Found".to_owned()),
        413 => Some("Payload Too Large".to_owned()),
        _ => response.reason,
    };
    response.close_after = true;
    response
}

fn read_body(reader: &mut impl Read, headers: &Headers) -> Option<Vec<u8>> {
    let length = headers
        .get("Content-Length")
        .map_or(Some(0_usize), |value| value.trim().parse::<usize>().ok())?;
    if length > MAX_COMPARE_BODY {
        return None;
    }
    let mut body = vec![0_u8; length];
    reader.read_exact(&mut body).ok()?;
    Some(body)
}

fn secret_matches(provided: Option<&str>, expected: Option<&str>) -> bool {
    let Some(expected) = expected.filter(|secret| !secret.is_empty()) else {
        return false;
    };
    let Some(provided) = provided else {
        return false;
    };
    let a = provided.as_bytes();
    let b = expected.as_bytes();
    if a.len() != b.len() {
        return false;
    }
    let mut difference = 0_u8;
    for (left, right) in a.iter().zip(b) {
        difference |= left ^ right;
    }
    difference == 0
}

fn handle_compare_connection(stream: TcpStream, state: &State, expected_host: &str) {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(COMPARE_READ_TIMEOUT));
    let _ = stream.set_write_timeout(Some(COMPARE_READ_TIMEOUT));
    let Ok(reader_stream) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(reader_stream);
    let mut writer = stream;
    let request = match read_request_head(&mut reader) {
        Ok(ReadOutcome::Request(request)) => request,
        Ok(ReadOutcome::Error(response)) => {
            let _ = write_response(&mut writer, &response, "");
            return;
        }
        Ok(ReadOutcome::Eof) | Err(_) => return,
    };
    let path = request
        .path
        .split_once('?')
        .map_or(request.path.as_str(), |(before, _)| before);
    // Consume a small request body before any response (including auth failures),
    // so close does not reset the connection with unread bytes and hide the reply.
    let body = read_body(&mut reader, &request.headers);
    let response = if request.method != "POST" || (path != COMPARE_PATH && path != REDEEM_PATH) {
        text_response(404, "text/plain", b"identity route not found\n".to_vec())
    } else if request.headers.get("Host") != Some(expected_host) {
        text_response(403, "text/plain", b"forged host\n".to_vec())
    } else if request.headers.get(COMPARE_HEADER) != Some(COMPARE_HEADER_VALUE) {
        text_response(400, "text/plain", b"missing compare header\n".to_vec())
    } else if !secret_matches(
        request.headers.get(SECRET_HEADER),
        state.cfg.identity_secret.as_deref(),
    ) {
        text_response(403, "text/plain", b"missing secret\n".to_vec())
    } else {
        match body {
            Some(body) => {
                let payload = if path == COMPARE_PATH {
                    compare_response(&state.queue_tickets, &body)
                } else {
                    redeem_response(&state.queue_tickets, &body)
                };
                text_response(200, "text/plain", payload)
            }
            None => text_response(413, "text/plain", b"identity body too large\n".to_vec()),
        }
    };
    let _ = write_response(&mut writer, &response, &request.method);
    let _ = writer.flush();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::queue::{TICKET_TTL_SECS, TicketIdentity, TicketKind};
    use serde_json::Value;

    const CHARACTER: &str = "11111111-1111-1111-1111-111111111111";
    const WORLD: &str = "00000000-0000-4000-8000-000000000001";
    const CHARACTER_HEX: &str = "11111111111111111111111111111111";
    const WORLD_HEX: &str = "00000000000040008000000000000001";

    fn identity() -> TicketIdentity {
        TicketIdentity {
            character_id: CHARACTER.to_owned(),
            persona_id: "persona".to_owned(),
            rep: Value::String("127.0.0.1:9000".to_owned()),
            world_id: Value::String(WORLD.to_owned()),
            world_name: Value::String("w".to_owned()),
        }
    }

    fn body(ticket: &str, worldd: Option<u64>) -> Vec<u8> {
        let mut body = format!("ticket={}\n", ticket.replace('-', ""));
        if let Some(worldd) = worldd {
            let _ = writeln!(body, "worldd={worldd:016x}");
        }
        body.into_bytes()
    }

    fn text(bytes: Vec<u8>) -> String {
        String::from_utf8(bytes).expect("utf8")
    }

    #[test]
    fn compare_returns_bound_identity_without_consuming_and_redeem_once() {
        let tickets = QueueTickets::default();
        let initial = tickets
            .issue_at(&identity(), TicketKind::Initial, 100)
            .expect("initial");
        let (refreshed, _) = tickets
            .refresh_at(&initial, 101)
            .expect("refresh")
            .expect("known");
        let expected_refreshed = format!(
            "status=ok\nticket-match=refreshed\ncharacter={CHARACTER_HEX}\nworld={WORLD_HEX}\n"
        );
        assert_eq!(
            text(compare_response_at(&tickets, &body(&refreshed, None), 102)),
            expected_refreshed
        );
        assert_eq!(
            text(compare_response_at(&tickets, &body(&refreshed, None), 102)),
            expected_refreshed,
            "compare never consumes"
        );
        assert_eq!(
            text(redeem_response_at(
                &tickets,
                &body(&refreshed, Some(7)),
                102
            )),
            expected_refreshed
        );
        assert_eq!(
            text(redeem_response_at(
                &tickets,
                &body(&refreshed, Some(7)),
                102
            )),
            "status=reused\n"
        );
        assert_eq!(
            text(redeem_response_at(
                &tickets,
                &body(&refreshed, Some(8)),
                103
            )),
            expected_refreshed
        );
        assert_eq!(
            text(redeem_response_at(&tickets, &body(&initial, Some(8)), 104)),
            "status=reused\n"
        );
    }

    #[test]
    fn compare_and_redeem_report_unknown_expired_and_bad_bodies() {
        let tickets = QueueTickets::default();
        let initial = tickets
            .issue_at(&identity(), TicketKind::Initial, 100)
            .expect("initial");
        assert_eq!(
            text(compare_response_at(
                &tickets,
                &body("99999999-9999-4999-8999-999999999999", None),
                102
            )),
            "status=unknown\n"
        );
        assert_eq!(
            text(compare_response_at(&tickets, b"ticket=nope\n", 102)),
            "status=bad-request\n"
        );
        assert_eq!(
            text(redeem_response_at(
                &tickets,
                &body(&initial, Some(7)),
                100 + TICKET_TTL_SECS
            )),
            "status=expired\n"
        );
        assert_eq!(
            text(redeem_response_at(&tickets, &body(&initial, Some(7)), 104)),
            "status=unknown\n"
        );
    }
}
