//! `everfall-netd` -- the DTLS spike server and REP carrier driver.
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

use std::env;
use std::fmt::Arguments;
use std::fmt::Write as _;
use std::fs;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use everfall_net::{Milestone, RsaIdentity, Server};
use everfall_world::ladder::CapturedRungs;
use everfall_world::{Decision, PostV3Ladder, RepAnswer, RepSession, WorldClock};

/// Default port: the client's measured REP address.
const DEFAULT_PORT: u16 = 9000;

/// The idle poll when no ladder record is imminent (~50 Hz).
const IDLE_STEP_MS: u64 = 20;

/// Print one timestamped line.
fn log(args: Arguments<'_>) {
    println!("[{}] {args}", stamp());
}

/// Timestamp for every log line.
fn stamp() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_else(|_| String::from("(no-clock)"))
}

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

fn main() -> ExitCode {
    let start = Instant::now();
    let port = match port_from_args_or_env() {
        Ok(port) => port,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    let mut session = match trial_session(env::args().skip(2)) {
        Ok(session) => session,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    let bind = SocketAddr::from((Ipv4Addr::LOCALHOST, port));

    let certificate = match RsaIdentity::generate() {
        Ok(identity) => identity,
        Err(error) => {
            log(format_args!("{error}"));
            return ExitCode::FAILURE;
        }
    };

    let mut server = match Server::bind(bind, &certificate) {
        Ok(server) => server,
        Err(error) => {
            log(format_args!("bind failed: {error}"));
            return ExitCode::FAILURE;
        }
    };

    log(format_args!(
        "everfall-netd listening on {bind} (DTLS 1.2, RSA 2048 self-signed CN=New World, minted in memory)"
    ));

    match post_v3_ladder(session.actor_guid()) {
        Ok(ladder) => {
            let rungs = ladder.records().len();
            session.set_ladder(ladder);
            log(format_args!(
                "post-registration ladder armed: {rungs} record(s) after the 0x15d heartbeat (0x40a calendar, 0x1be coatlicue timing, self-ident 0x65c, spawn point 0x651, 0xa4 client add entry, 0x14f time synch, 0x18a6 grid tracking, 0xa4 client add entry, level info 0x663, spawn baseline 0x08, emitted state 0x08)"
            ));
        }
        Err(error) => log(format_args!(
            "post-registration ladder unavailable, answering registration only: {error}"
        )),
    }

    loop {
        // Sleep at most until the next ladder record is due, so the reference's
        // 4 ms chunk gap is honoured instead of being rounded up to the idle
        // poll. The session still refuses an early record, so this only wakes it.
        let wait_ms = if server.is_connected() {
            session
                .ladder_wait_ms(clock_ms(start))
                .map_or(IDLE_STEP_MS, |ms| u64::from(ms).min(IDLE_STEP_MS))
        } else {
            IDLE_STEP_MS
        };
        match server.step(Duration::from_millis(wait_ms.max(1))) {
            Ok(events) => {
                for event in events {
                    match event {
                        Milestone::Datagram { from, bytes } => {
                            log(format_args!("datagram received: {bytes} bytes from {from}"));
                        }
                        Milestone::FlightSent { to, bytes } => {
                            log(format_args!("flight sent: {bytes} bytes to {to}"));
                        }
                        Milestone::Connected => log(format_args!("Connected")),
                        Milestone::ApplicationData(data) => {
                            log(format_args!("application data: {} bytes", data.len()));
                            answer(&mut session, &mut server, &data, start);
                        }
                        Milestone::CloseNotify => log(format_args!("close_notify")),
                    }
                }
            }
            Err(error) => {
                log(format_args!("fatal Error: {error}"));
                return ExitCode::FAILURE;
            }
        }
        if server.is_connected() {
            pump_ladder(&mut session, &mut server, start);
        }
    }
}

/// Send the post-registration datagram the session's clock says is due, then
/// every reliable record whose ACK is overdue.
fn pump_ladder(session: &mut RepSession, server: &mut Server, start: Instant) {
    let now = clock_ms(start);
    match session.tick(now) {
        Ok(replies) => {
            for reply in replies {
                match server.send_application_data(&reply) {
                    Ok(sent) => log(format_args!("ladder sent: {sent} bytes")),
                    Err(error) => log(format_args!("ladder send failed: {error}")),
                }
            }
        }
        Err(error) => log(format_args!("ladder error: {error}")),
    }
    match session.resend_due(now) {
        Ok(resends) => {
            for resend in resends {
                match server.send_application_data(&resend) {
                    Ok(sent) => log(format_args!(
                        "resent: {sent} bytes ({} reliable record(s) in flight)",
                        session.in_flight()
                    )),
                    Err(error) => log(format_args!("resend failed: {error}")),
                }
            }
        }
        Err(error) => log(format_args!("resend error: {error}")),
    }
}

/// Hand one decrypted datagram to the world and send every reply it returns.
///
/// The world's answer also carries what the datagram CONTAINED, which is printed
/// before the replies leave: the inbound side is the measurement, and this
/// function reports it without touching a reply byte.
fn answer(session: &mut RepSession, server: &mut Server, data: &[u8], start: Instant) {
    let was_answered = session.v3_responded();
    let connect_replies = session.connect_replies();
    let time_facet = session.time_facet();
    match session.on_app_data_reported(data, clock_ms(start)) {
        Ok(answer) => {
            report_inbound(&answer);
            for result in &answer.journal {
                match result {
                    Ok(record) => log(format_args!(
                        "journal: {} decision={:?}",
                        record.card, record.decision
                    )),
                    Err(error) => log(format_args!("journal: ignored ({error})")),
                }
            }
            if !answer.journal.is_empty()
                && let Some(ids) = session.tracked_objectives()
            {
                log(format_args!(
                    "journal: retained={:x?} application=unverified",
                    ids.collect::<Vec<_>>()
                ));
            }
            if answer.replies.is_empty() {
                log(format_args!("no carrier reply"));
            }
            for reply in answer.replies {
                match server.send_application_data(&reply) {
                    Ok(sent) => log(format_args!("rep reply sent: {sent} bytes")),
                    Err(error) => log(format_args!("rep reply failed: {error}")),
                }
            }
            if answer.time_facet.is_some() && answer.time_facet != time_facet {
                answer_time(session, server, start);
            }
        }
        Err(error) => log(format_args!("rep error: {error}")),
    }
    if session.connect_replies() != connect_replies {
        // The FIRST answer opens the REP Carrier connection. Any later one is the
        // client asking for a second, or asking again for the same one: that is the
        // measurement that decides whether `WaitingForActorGameConnection` is a
        // Carrier handshake this server owes an answer to, or a condition the client
        // owns. Report it by name so the live attempt says which one it saw.
        log(format_args!(
            "connect request answered ({}): acceptance flight sent{}",
            session.connect_replies(),
            if session.connect_replies() == 1 {
                ""
            } else {
                " again -- the client asked for a Carrier connection after the REP one was accepted"
            }
        ));
    }
    if !was_answered && session.v3_responded() {
        log(format_args!(
            "registration answered: the client should now pass WaitingForREPConnection"
        ));
        log(format_args!(
            "===== ACTOR CONNECTION WINDOW OPEN: every record the client sends from here is logged below, answered or not, until its actor game connection times out ====="
        ));
    }
}

/// Answer the client's time sync with the world's own clock.
///
/// The world's `time_of_day` is `origin + elapsed`, where the origin is the one the
/// measured capture implies and `elapsed` is this process's own monotonic time, so
/// the value is authored here and not replayed. What the counter's unit is stays
/// unmeasured (see `everfall_sim::WorldClock` and `research/atlas/meanings.md`).
fn answer_time(session: &mut RepSession, server: &mut Server, start: Instant) {
    let clock = WorldClock::with_captured_origin();
    let now = clock.time_of_day(start.elapsed());
    let facet = session.time_facet();
    match session.answer_time(
        session.actor_word().unwrap_or(TIME_ACTOR_WORD0),
        now,
        clock_ms(start),
    ) {
        Ok(replies) => {
            if replies.is_empty() {
                log(format_args!(
                    "time replies deferred until the chunk burst ends: facet {facet:?}, time_of_day {now}"
                ));
                return;
            }
            for reply in replies {
                match server.send_application_data(&reply) {
                    Ok(sent) => log(format_args!("time reply sent: {sent} bytes")),
                    Err(error) => log(format_args!("time reply failed: {error}")),
                }
            }
            log(format_args!(
                "time answered: facet {facet:?}, time_of_day {now}"
            ));
        }
        Err(error) => log(format_args!("time reply error: {error}")),
    }
}

/// The actor head word the time replies carry.
///
/// The client's own `0x1098` head names this player; the corner is that the server
/// does not own the actor id yet (it is the value `ClientAddEntryMsg` hands the
/// client), so the captured word is used and the fact is stated rather than hidden.
const TIME_ACTOR_WORD0: u64 = 0xbf85_314b_bc4a_951a;

/// Print one inbound datagram the way the operator reads it: the envelope, then
/// every record the client sent with the verdict the world reached for it.
///
/// The verdict comes from the same pass that decided the replies, so this line
/// cannot disagree with what actually went out. It reports, it never decides.
fn report_inbound(answer: &RepAnswer) {
    log(format_args!(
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
    ));
    if let Some(error) = &answer.parse_error {
        log(format_args!("inbound datagram NOT PARSED: {error}"));
    }
    for record in &answer.records {
        let system = record
            .system_message_id
            .map_or_else(String::new, |id| format!(" sys {id:#04x}"));
        log(format_args!(
            "    record {}: channel {} flags {:#04x}{system} payload {} bytes head {} -> {}",
            record.index,
            record.channel,
            record.flags,
            record.payload_len,
            hex_head(&record.head),
            record.verdict.as_str()
        ));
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

fn trial_session(mut args: impl Iterator<Item = String>) -> Result<RepSession, String> {
    let Some(actor) = args.next() else {
        return Ok(RepSession::new());
    };
    let invalid = "expected a 16-byte actor GUID in hex after the port";
    if actor.len() != 32 || !actor.is_ascii() {
        return Err(invalid.into());
    }
    let guid: [u8; 16] = hex_bytes(&actor)?.try_into().map_err(|_| invalid)?;
    let catalog = args
        .map(|id| {
            u64::from_str_radix(id.trim_start_matches("0x"), 16)
                .map_err(|_| "expected hexadecimal objective IDs".to_owned())
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut session = RepSession::with_journal(guid, catalog.clone());
    if !catalog.is_empty() {
        match session.seed_tracked_objectives(catalog) {
            Some(Decision::Rejected(rejection)) => {
                return Err(format!("initial tracked selection rejected: {rejection:?}"));
            }
            Some(decision) => log(format_args!(
                "initial tracked objectives seeded by the server: {decision:?}"
            )),
            None => return Err("trial session has no player journal".into()),
        }
    }
    Ok(session)
}

/// Resolve the bind port from `argv[1]`, else `EVERFALL_NET_PORT`, else 9000.
fn port_from_args_or_env() -> Result<u16, String> {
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

/// The repository root, from this crate's compile-time manifest directory.
fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn read_text(relative: &str) -> Result<String, String> {
    fs::read_to_string(repo_root().join(relative)).map_err(|error| format!("{relative}: {error}"))
}

/// Decode a `"<hex>"` string into bytes.
fn hex_bytes(hex: &str) -> Result<Vec<u8>, String> {
    if !hex.len().is_multiple_of(2) {
        return Err(format!("odd hex length: {}", hex.len()));
    }
    (0..hex.len() / 2)
        .map(|index| {
            u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16)
                .map_err(|error| format!("hex digit pair: {error}"))
        })
        .collect()
}

/// One committed body for a wire id from `wire-bodies.json`.
fn wire_body(text: &str, wire_id: u32) -> Option<Vec<u8>> {
    let needle = format!("\"wire_id\": {wire_id},");
    let at = text.find(&needle)?;
    let body_key = "\"body\": \"";
    let body_at = text[at..].find(body_key)? + body_key.len() + at;
    let rest = &text[body_at..];
    let end = rest.find('"')?;
    hex_bytes(&rest[..end]).ok()
}

/// The captured `0x9e` state bundle body, marker included.
fn state_bundle_body(text: &str, source: &str) -> Option<Vec<u8>> {
    let needle = format!("\"source\": \"{source}\"");
    let at = text.find(&needle)?;
    let body_key = "\"body\": \"";
    let body_at = text[..at].rfind(body_key)? + body_key.len();
    let rest = &text[body_at..];
    let end = rest.find('"')?;
    hex_bytes(&rest[..end]).ok()
}

/// The measured `(key, type_index, payload_len)` extents of the bundle.
fn fragment_extents(text: &str) -> Vec<(u64, u64, usize)> {
    let mut out = Vec::new();
    let mut current: Option<(u64, u64, usize)> = None;
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("\"key\": ") {
            if let Some(done) = current.take() {
                out.push(done);
            }
            current = Some((number(rest), 0, 0));
        } else if let (Some(rest), Some(slot)) =
            (line.strip_prefix("\"type_index\": "), current.as_mut())
        {
            slot.1 = number(rest);
        } else if let (Some(rest), Some(slot)) =
            (line.strip_prefix("\"payload_length\": "), current.as_mut())
        {
            slot.2 = number(rest) as usize;
        }
    }
    if let Some(done) = current {
        out.push(done);
    }
    out
}

fn number(field: &str) -> u64 {
    field.trim_end_matches(',').parse().unwrap_or(0)
}

/// Load and re-encode the post-registration rungs from the committed corpus.
///
/// The message bodies are decoded into their Atlas cards by
/// [`PostV3Ladder::from_captured`], the spawn baseline is decoded with
/// `SPAWN_BASELINE_EXTENTS` there, and the small state rung is re-emitted from
/// typed components, so the bytes are the server's even though the values are
/// still the capture's. Without a trial journal the actor GUID falls back to
/// the captured `0xa4` template.
fn post_v3_ladder(actor_guid: Option<[u8; 16]>) -> Result<PostV3Ladder, String> {
    let bodies = read_text("research/fixtures/wire/wire-bodies.json")?;
    let ping = wire_body(&bodies, 0x15d).ok_or("0x15d body absent")?;
    let calendar_connected = wire_body(&bodies, 0x40a).ok_or("0x40a body absent")?;
    let coatlicue_timing = wire_body(&bodies, 0x1be).ok_or("0x1be body absent")?;
    let self_identification = wire_body(&bodies, 0x65c).ok_or("0x65c body absent")?;
    let client_add_entry = wire_body(&bodies, 0xa4).ok_or("0xa4 body absent")?;
    let time_synch = wire_body(&bodies, 0x14f).ok_or("0x14f body absent")?;
    let grid_tracking = wire_body(&bodies, 0x18a6).ok_or("0x18a6 body absent")?;
    let level_info = wire_body(&bodies, 0x663).ok_or("0x663 body absent")?;
    let spawn_body = wire_body(&bodies, 8).ok_or("0x08 spawn body absent")?;
    let mut spawn_baseline = Vec::with_capacity(3 + spawn_body.len());
    spawn_baseline.extend_from_slice(&[0x00, 0x01, 0x08]);
    spawn_baseline.extend_from_slice(&spawn_body);
    let captured_actor: [u8; 16] = client_add_entry
        .as_slice()
        .try_into()
        .map_err(|_| format!("0xa4 body is not 16 bytes: {}", client_add_entry.len()))?;
    let actor_guid = actor_guid.unwrap_or(captured_actor);

    let bundles = read_text("research/fixtures/wire/wire-fixtures.json")?;
    let state = state_bundle_body(&bundles, "0x9e_T0x8_R.bin").ok_or("0x9e bundle absent")?;

    let fragments = read_text("research/derived/state-bundle-fragments.json")?;
    let extents = fragment_extents(&fragments);
    if extents.len() != 9 {
        return Err(format!(
            "expected 9 bundle extents, found {}",
            extents.len()
        ));
    }

    PostV3Ladder::from_captured(
        &CapturedRungs {
            ping: &ping,
            calendar_connected: &calendar_connected,
            coatlicue_timing: &coatlicue_timing,
            self_identification: &self_identification,
            client_add_entry: &client_add_entry,
            time_synch: &time_synch,
            grid_tracking: &grid_tracking,
            level_info: &level_info,
            spawn_baseline: &spawn_baseline,
            state_bundle: &state,
            actor_guid,
        },
        &extents,
        &Decision::Accepted,
    )
    .map_err(|error| error.to_string())
}
