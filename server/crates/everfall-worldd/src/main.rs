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
use std::fmt::Write as _;
use std::net::{Ipv4Addr, SocketAddr};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use everfall_net::{Milestone, RsaIdentity, Server};
use everfall_world::{
    ACTION_LIST_INPUT_WIRE_ID, InputError, InputObservation, PostV3Ladder, ReceivedRecord,
    RepAnswer, WorldClock,
};

mod config;
mod corpus;
mod log;
mod sessions;
mod tick;

use crate::config::{
    InputVerbosity, MovementForceLever, input_verbosity_from_env, peer_actors_from_env,
    port_from_args_or_env, public_certificate_path_from_env, trial_args,
};
use crate::corpus::{hex_bytes, post_v3_ladder};
use crate::sessions::{Outgoing, Pumped, Sessions, TrialConfig};
use crate::tick::{TickSchedule, TickStats, world_tick};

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

fn main() -> ExitCode {
    let start = Instant::now();
    let port = match port_from_args_or_env() {
        Ok(port) => port,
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
    let mut sessions = Sessions::new(trial, ladders);
    let mut input_logs: HashMap<SocketAddr, InputLog> = HashMap::new();
    let mut tick = TickSchedule::new(Instant::now());
    let mut tick_stats = TickStats::new();
    let mut movement_force = MovementForceLever::from_env();

    loop {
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
            Ok(events) => {
                if let Err(error) = handle_events(
                    events,
                    &mut sessions,
                    &mut server,
                    &mut input_logs,
                    start,
                    verbosity,
                ) {
                    log::log(format_args!("fatal Error: {error}"));
                    return ExitCode::FAILURE;
                }
            }
            Err(error) => {
                log::log(format_args!("fatal Error: {error}"));
                return ExitCode::FAILURE;
            }
        }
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

fn actor_guid_hex(actor: [u8; 16]) -> String {
    let mut out = String::with_capacity(32);
    for byte in actor {
        write!(out, "{byte:02x}").expect("writing into a String cannot fail");
    }
    out
}

fn log_ladder_armed(ladder: &PostV3Ladder, actor: Option<[u8; 16]>) {
    let rungs = ladder.records().len();
    let base = format!(
        "post-registration ladder armed: {rungs} record(s) after the 0x15d heartbeat (0x40a calendar, 0x1be coatlicue timing, self-ident 0x65c, spawn point 0x651, 0xa4 client add entry, 0x14f time synch, 0x18a6 grid tracking, 0xa4 client add entry, level info 0x663, spawn baseline 0x08, emitted state 0x08; periodic stream rotates 0x98/0x9a/0x9c/0x9e)"
    );
    match actor {
        Some(actor) => log::log(format_args!("{base} (actor={})", actor_guid_hex(actor))),
        None => log::log(format_args!("{base}")),
    }
}

/// Build one post-registration ladder per configured actor.
fn build_actor_ladders(trial: &TrialConfig) -> Vec<([u8; 16], Option<PostV3Ladder>)> {
    if trial.actors.is_empty() {
        return match post_v3_ladder(None) {
            Ok(ladder) => {
                log_ladder_armed(&ladder, None);
                vec![(ladder.actor_guid(), Some(ladder))]
            }
            Err(error) => {
                log::log(format_args!(
                    "post-registration ladder unavailable, answering registration only: {error}"
                ));
                Vec::new()
            }
        };
    }
    let mut ladders = Vec::with_capacity(trial.actors.len());
    for &actor in &trial.actors {
        match post_v3_ladder(Some(actor)) {
            Ok(ladder) => {
                log_ladder_armed(&ladder, Some(actor));
                ladders.push((actor, Some(ladder)));
            }
            Err(error) => {
                log::log(format_args!(
                    "post-registration ladder unavailable for actor={}: answering registration only: {error}",
                    actor_guid_hex(actor)
                ));
                ladders.push((actor, None));
            }
        }
    }
    ladders
}

/// Run the due 20 ms world tick and retire any peer it disconnected from the
/// transport and input log as well as from `Sessions`.
fn run_world_tick(
    sessions: &mut Sessions,
    server: &mut Server,
    input_logs: &mut HashMap<SocketAddr, InputLog>,
    tick: &mut TickSchedule,
    tick_stats: &mut TickStats,
    movement_force: &mut MovementForceLever,
    start: Instant,
) {
    if let Some(index) = tick.due(Instant::now()) {
        let (forced, notice) = movement_force.read();
        if let Some(notice) = notice {
            log::log(format_args!("{notice}"));
        }
        let disconnected = world_tick(
            index,
            tick.overruns(),
            tick_stats,
            sessions,
            elapsed_ms(start),
            clock_ms(start),
            forced,
        );
        for peer in disconnected {
            input_logs.remove(&peer);
            let removed = server.remove(peer);
            log::log_peer(
                peer,
                format_args!("movement-disconnect: retired from server={removed}"),
            );
        }
    }
}

/// Combine the next world-tick deadline with the session deadline. The socket
/// wait must never be zero (Windows rejects `set_read_timeout(Some(0))`).
fn step_timeout(tick_wait: Duration, session_wait_ms: u64) -> Duration {
    tick_wait
        .min(Duration::from_millis(session_wait_ms))
        .max(Duration::from_millis(1))
}

/// Route one step's transport events to their peer sessions and replies.
fn handle_events(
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

/// Send each peer's due post-registration datagram, then every reliable record
/// whose ACK is overdue.
fn pump_ladder(sessions: &mut Sessions, server: &mut Server, start: Instant) {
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
            for line in sessions.observe_inputs(peer, &answer.records, elapsed_ms(start)) {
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

/// Answer the client's time sync with the world's own clock.
///
/// The world's `time_of_day` is `origin + elapsed`, where the origin is the one the
/// measured capture implies and `elapsed` is this process's own monotonic time, so
/// the value is authored here and not replayed. What the counter's unit is stays
/// unmeasured (see `everfall_sim::WorldClock` and `research/findings/2026-12-03-time-messages-shared-host.md`).
fn answer_time(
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

/// Distance at which an idle anchor change is significant (spawn/teleport-scale).
const INPUT_LOG_IDLE_STEP: f32 = 1.0;

/// Distance at which continued movement logs another line (prevents 20 Hz flood).
const INPUT_LOG_MOVING_STEP: f32 = 25.0;

/// Log every Nth malformed input after the first, so bad input stays visible without flood.
const INPUT_LOG_MALFORMED_EVERY: u64 = 100;

/// Maximum payload bytes captured in the bounded channel-1 hex line.
const INPUT_PAYLOAD_HEX_LIMIT: usize = 1024;

/// Maximum distinct `(len, marker, samples)` shapes that may print payload hex.
const INPUT_PAYLOAD_SHAPE_LIMIT: usize = 128;

/// Position history depth: about one second at the measured 20 Hz input rate.
const INPUT_MOTION_WINDOW_RECORDS: usize = 20;

/// Net displacement over one window that marks walking, in wire units.
/// Walking at about 4.6 u/s yields about 4.6 u net; idle wobble returns to base.
const INPUT_MOTION_ENTER_DISTANCE: f32 = 3.0;

/// Consecutive records above `ENTER_DISTANCE` required to enter `Moving`.
const INPUT_MOTION_ENTER_WINDOWS: usize = 3;

/// Lower net displacement that starts the exit hysteresis, in wire units.
const INPUT_MOTION_EXIT_DISTANCE: f32 = 1.5;

/// Consecutive low-net records (about 0.5 s at 20 Hz) required to leave `Moving`.
const INPUT_MOTION_EXIT_RECORDS: usize = 10;

/// Teleport-scale step that resets the movement window instead of counting as motion.
const INPUT_MOTION_MAX_STEP: f32 = 20.0;

/// Movement state of one channel-1 input observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InputState {
    Idle,
    Moving,
}

impl InputState {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Moving => "moving",
        }
    }
}

/// Movement classification from sustained net displacement over about one second.
///
/// Each record is compared with the position about 20 records earlier (~1 s at
/// 20 Hz). Net displacement >= 3.0 wire units on 3 consecutive records enters
/// `Moving` (walking ~4.6 u/s gives ~4.6 u net, while idle oscillation returns
/// toward its base). Once moving, it exits after 10 consecutive records (~0.5 s)
/// at net <= 1.5 u (hysteresis). Steps above 20 u reset the history and state.
/// Sample count is not used as the driver: identical five-sample buffers stay
/// `Idle`, and single-sample moving records can become `Moving`.
#[derive(Debug)]
struct MotionTracker {
    last_position: Option<(f32, f32)>,
    history: [(f32, f32); INPUT_MOTION_WINDOW_RECORDS],
    history_next: usize,
    history_len: usize,
    high_windows: usize,
    low_records: usize,
    moving: bool,
}

impl Default for MotionTracker {
    fn default() -> Self {
        Self {
            last_position: None,
            history: [(0.0, 0.0); INPUT_MOTION_WINDOW_RECORDS],
            history_next: 0,
            history_len: 0,
            high_windows: 0,
            low_records: 0,
            moving: false,
        }
    }
}

impl MotionTracker {
    fn reset(&mut self) {
        *self = Self::default();
    }

    fn push_position(&mut self, position: (f32, f32)) {
        self.history[self.history_next] = position;
        self.history_next = (self.history_next + 1) % INPUT_MOTION_WINDOW_RECORDS;
        self.history_len = (self.history_len + 1).min(INPUT_MOTION_WINDOW_RECORDS);
    }

    fn observe(&mut self, x: f32, y: f32) -> (Option<f32>, Option<f32>) {
        let delta = self.last_position.map(|(px, py)| (x - px, y - py));
        let teleport = delta.is_some_and(|(dx, dy)| {
            dx * dx + dy * dy > INPUT_MOTION_MAX_STEP * INPUT_MOTION_MAX_STEP
        });
        if teleport {
            self.reset();
        } else if self.history_len == INPUT_MOTION_WINDOW_RECORDS {
            let (ox, oy) = self.history[self.history_next];
            let nx = x - ox;
            let ny = y - oy;
            let net = (nx * nx + ny * ny).sqrt();
            if self.moving {
                if net <= INPUT_MOTION_EXIT_DISTANCE {
                    self.low_records = self.low_records.saturating_add(1);
                } else {
                    self.low_records = 0;
                }
                if self.low_records >= INPUT_MOTION_EXIT_RECORDS {
                    self.moving = false;
                    self.high_windows = 0;
                    self.low_records = 0;
                }
            } else if net >= INPUT_MOTION_ENTER_DISTANCE {
                self.high_windows = self.high_windows.saturating_add(1);
                if self.high_windows >= INPUT_MOTION_ENTER_WINDOWS {
                    self.moving = true;
                    self.low_records = 0;
                }
            } else {
                self.high_windows = 0;
            }
        }
        self.push_position((x, y));
        self.last_position = Some((x, y));
        match delta {
            Some((dx, dy)) => (Some(dx), Some(dy)),
            None => (None, None),
        }
    }

    const fn is_moving(&self) -> bool {
        self.moving
    }
}

/// What changed since the last logged input observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InputChange {
    Quiet,
    State,
    Position,
}

/// State last written to the input operator line.
#[derive(Debug, Clone, Copy, PartialEq)]
struct LoggedInput {
    state: InputState,
    position: Option<(f32, f32)>,
}

/// Shape key for first-time payload hex capture: length, marker offset, sample count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct InputPayloadShape {
    len: usize,
    marker_offset: Option<usize>,
    samples: usize,
}

/// Low-noise read-only reporter for channel-1 `0x635` input records.
#[derive(Debug, Default)]
struct InputLog {
    verbosity: InputVerbosity,
    records: u64,
    parsed: u64,
    malformed: u64,
    last_logged: Option<LoggedInput>,
    malformed_kinds: Vec<&'static str>,
    motion: MotionTracker,
    seen_shapes: Vec<InputPayloadShape>,
    omitted_shapes: u64,
}

/// Movement fields copied out of one observation for the reporter helper.
#[derive(Debug, Clone, Copy)]
struct MovementInput {
    body_len: usize,
    marker_offset: usize,
    yaw: f32,
    pitch: f32,
    x: f32,
    y: f32,
    samples: usize,
}

impl InputLog {
    fn new(verbosity: InputVerbosity) -> Self {
        Self {
            verbosity,
            ..Self::default()
        }
    }

    /// Print payload hex the first time a (len, marker, samples) shape appears.
    /// Once the bounded shape table is full, new shapes are counted and skipped.
    fn payload_line_if_new(
        &mut self,
        state: &str,
        type_label: &str,
        shape: InputPayloadShape,
        payload: Option<&[u8]>,
    ) -> Option<String> {
        if self.seen_shapes.contains(&shape) {
            return None;
        }
        let payload = payload?;
        if self.seen_shapes.len() >= INPUT_PAYLOAD_SHAPE_LIMIT {
            self.omitted_shapes = self.omitted_shapes.saturating_add(1);
            return None;
        }
        let line = format_payload_line(state, type_label, Some(payload))?;
        self.seen_shapes.push(shape);
        Some(line)
    }

    /// Observe one received record and return the lines that are newsworthy.
    fn observe(&mut self, record: &ReceivedRecord) -> Vec<String> {
        let Some(observation) = record.input.as_ref() else {
            return Vec::new();
        };
        self.records = self.records.saturating_add(1);
        match observation {
            InputObservation::Idle { body_len, .. } => self.observe_idle(record, *body_len),
            InputObservation::Movement {
                body_len,
                marker_offset,
                yaw,
                pitch,
                x,
                y,
                samples,
                ..
            } => self.observe_movement(
                record,
                MovementInput {
                    body_len: *body_len,
                    marker_offset: *marker_offset,
                    yaw: *yaw,
                    pitch: *pitch,
                    x: *x,
                    y: *y,
                    samples: *samples,
                },
            ),
            InputObservation::Malformed { error } => self.observe_malformed(record, error),
        }
    }

    fn observe_idle(&mut self, record: &ReceivedRecord, body_len: usize) -> Vec<String> {
        self.parsed = self.parsed.saturating_add(1);
        self.motion.reset();
        let state = InputState::Idle;
        let change = self.due(state, None);
        let mut lines = Vec::new();
        if self.verbosity == InputVerbosity::Verbose {
            lines.push(format_verbose_idle(record.payload_len, body_len));
        }
        if change != InputChange::Quiet {
            lines.push(self.format_line(state.as_str(), 0, None, None, body_len));
        }
        let shape = InputPayloadShape {
            len: record.payload_len,
            marker_offset: None,
            samples: 0,
        };
        if let Some(line) = self.payload_line_if_new(
            state.as_str(),
            "0x635",
            shape,
            record.input_payload.as_deref(),
        ) {
            lines.push(line);
        }
        lines
    }

    fn observe_movement(&mut self, record: &ReceivedRecord, input: MovementInput) -> Vec<String> {
        self.parsed = self.parsed.saturating_add(1);
        let (dx, dy) = self.motion.observe(input.x, input.y);
        let state = if self.motion.is_moving() {
            InputState::Moving
        } else {
            InputState::Idle
        };
        let change = self.due(state, Some((input.x, input.y)));
        let mut lines = Vec::new();
        if self.verbosity == InputVerbosity::Verbose {
            lines.push(format_verbose_movement(
                record.payload_len,
                input.body_len,
                input.marker_offset,
                input.samples,
                input.x,
                input.y,
                input.yaw,
                input.pitch,
                dx,
                dy,
                state,
            ));
        }
        if change != InputChange::Quiet {
            lines.push(self.format_line(
                state.as_str(),
                input.samples,
                Some((input.x, input.y, input.yaw, input.pitch)),
                Some(input.marker_offset),
                input.body_len,
            ));
        }
        let shape = InputPayloadShape {
            len: record.payload_len,
            marker_offset: Some(input.marker_offset),
            samples: input.samples,
        };
        if let Some(line) = self.payload_line_if_new(
            state.as_str(),
            "0x635",
            shape,
            record.input_payload.as_deref(),
        ) {
            lines.push(line);
        }
        lines
    }

    fn observe_malformed(&mut self, record: &ReceivedRecord, error: &InputError) -> Vec<String> {
        self.malformed = self.malformed.saturating_add(1);
        let kind = malformed_kind(error);
        let first_of_kind = !self.malformed_kinds.contains(&kind);
        if first_of_kind {
            self.malformed_kinds.push(kind);
        }
        let periodic =
            self.malformed != 1 && self.malformed.is_multiple_of(INPUT_LOG_MALFORMED_EVERY);
        if !first_of_kind && !periodic {
            return Vec::new();
        }
        let wire_id = ACTION_LIST_INPUT_WIRE_ID;
        let malformed = self.malformed;
        let records = self.records;
        let parsed = self.parsed;
        let mut lines = vec![format!(
            "input: channel=1 type={wire_id:#x} malformed count={malformed} records={records} parsed={parsed} last={error}"
        )];
        if first_of_kind
            && let Some(line) =
                format_payload_line("malformed", "unknown", record.input_payload.as_deref())
        {
            lines.push(line);
        }
        lines
    }

    /// Classify a valid observation as a transition, a significant move, or quiet.
    fn due(&mut self, state: InputState, position: Option<(f32, f32)>) -> InputChange {
        let change = if let Some(last) = self.last_logged {
            if last.state == state {
                match (last.position, position) {
                    (None, None) => InputChange::Quiet,
                    (Some((lx, ly)), Some((x, y))) => {
                        let step = match state {
                            InputState::Moving => INPUT_LOG_MOVING_STEP,
                            InputState::Idle => INPUT_LOG_IDLE_STEP,
                        };
                        let dx = x - lx;
                        let dy = y - ly;
                        if dx * dx + dy * dy < step * step {
                            InputChange::Quiet
                        } else {
                            InputChange::Position
                        }
                    }
                    _ => InputChange::State,
                }
            } else {
                InputChange::State
            }
        } else {
            InputChange::State
        };
        if change != InputChange::Quiet {
            self.last_logged = Some(LoggedInput { state, position });
        }
        change
    }

    fn format_line(
        &self,
        state: &str,
        samples: usize,
        values: Option<(f32, f32, f32, f32)>,
        marker: Option<usize>,
        body_len: usize,
    ) -> String {
        use std::fmt::Write as _;
        let wire_id = ACTION_LIST_INPUT_WIRE_ID;
        let mut out = format!("input: channel=1 type={wire_id:#x} {state} samples={samples}");
        match (values, marker) {
            (Some((x, y, yaw, pitch)), Some(marker)) => {
                write!(
                    out,
                    " x={x:.4} y={y:.4} yaw={yaw:.4} pitch={pitch:.4} marker={marker} body={body_len}"
                )
                .expect("writing into a String cannot fail");
            }
            _ => {
                write!(out, " marker=none body={body_len}")
                    .expect("writing into a String cannot fail");
            }
        }
        write!(
            out,
            " records={} parsed={} malformed={}",
            self.records, self.parsed, self.malformed
        )
        .expect("writing into a String cannot fail");
        out
    }
}

/// Format the bounded full-payload hex line for one channel-1 observation.
fn format_payload_line(state: &str, type_label: &str, payload: Option<&[u8]>) -> Option<String> {
    use std::fmt::Write as _;
    let payload = payload?;
    let len = payload.len();
    let shown_len = len.min(INPUT_PAYLOAD_HEX_LIMIT);
    let mut out = format!("input: payload channel=1 type={type_label} state={state} len={len}");
    if len > INPUT_PAYLOAD_HEX_LIMIT {
        write!(out, " shown={shown_len} truncated=true")
            .expect("writing into a String cannot fail");
    }
    out.push_str(" hex=");
    for byte in &payload[..shown_len] {
        write!(out, "{byte:02x}").expect("writing into a String cannot fail");
    }
    Some(out)
}

/// Short per-record verbose line for a markerless channel-1 input record.
///
/// Carries only lengths, state and numeric fields - never the actor target or payload bytes.
fn format_verbose_idle(len: usize, body_len: usize) -> String {
    let wire_id = ACTION_LIST_INPUT_WIRE_ID;
    format!(
        "input: verbose channel=1 type={wire_id:#x} state=idle len={len} body={body_len} marker=none samples=0 x=none y=none yaw=none pitch=none dx=none dy=none"
    )
}

/// Short per-record verbose line for a channel-1 movement record, without payload hex.
#[expect(
    clippy::too_many_arguments,
    reason = "the verbose operator line exposes each measured movement field"
)]
fn format_verbose_movement(
    len: usize,
    body_len: usize,
    marker_offset: usize,
    samples: usize,
    x: f32,
    y: f32,
    yaw: f32,
    pitch: f32,
    dx: Option<f32>,
    dy: Option<f32>,
    state: InputState,
) -> String {
    use std::fmt::Write as _;
    let wire_id = ACTION_LIST_INPUT_WIRE_ID;
    let mut out = format!(
        "input: verbose channel=1 type={wire_id:#x} state={} len={len} body={body_len} marker={marker_offset} samples={samples} x={x:.4} y={y:.4} yaw={yaw:.4} pitch={pitch:.4}",
        state.as_str()
    );
    match (dx, dy) {
        (Some(dx), Some(dy)) => {
            write!(out, " dx={dx:.4} dy={dy:.4}").expect("writing into a String cannot fail");
        }
        _ => out.push_str(" dx=none dy=none"),
    }
    out
}

/// Stable short name for a malformed-input error variant.
fn malformed_kind(error: &InputError) -> &'static str {
    match error {
        InputError::TruncatedContainer { .. } => "truncated-container",
        InputError::LengthMismatch { .. } => "length-mismatch",
        InputError::CrcMismatch { .. } => "crc-mismatch",
        InputError::Frame(_) => "frame",
        InputError::MarkerMismatch => "marker-mismatch",
        InputError::WrongWireId { .. } => "wrong-wire-id",
        InputError::BodyTooShort { .. } => "body-too-short",
        InputError::AmbiguousMovementMarker => "ambiguous-marker",
        InputError::TruncatedMovementBlock { .. } => "truncated-movement-block",
        InputError::InvalidCoordinate { .. } => "invalid-coordinate",
        _ => "other",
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

fn trial_config(mut args: impl Iterator<Item = String>) -> Result<TrialConfig, String> {
    let invalid = "expected a 16-byte actor GUID in hex after the port";
    let cli_actor = match args.next() {
        Some(actor) => {
            if actor.len() != 32 || !actor.is_ascii() {
                return Err(invalid.into());
            }
            let guid: [u8; 16] = hex_bytes(&actor)?.try_into().map_err(|_| invalid)?;
            Some(guid)
        }
        None => None,
    };
    let actors = peer_actors_from_env(cli_actor)?;
    let catalog = args
        .map(|id| {
            u64::from_str_radix(id.trim_start_matches("0x"), 16)
                .map_err(|_| "expected hexadecimal objective IDs".to_owned())
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(TrialConfig { actors, catalog })
}

#[cfg(test)]
mod tests {
    use super::*;
    use everfall_world::{InputError, ReceivedVerdict};

    fn input_record(input: InputObservation, payload: Option<Vec<u8>>) -> ReceivedRecord {
        ReceivedRecord {
            index: 0,
            channel: 1,
            flags: 0x20,
            system_message_id: None,
            payload_len: payload.as_ref().map_or(0, Vec::len),
            head: Vec::new(),
            verdict: ReceivedVerdict::NoAnswerNeeded,
            input: Some(input),
            input_payload: payload,
        }
    }

    fn movement_record(
        x: f32,
        y: f32,
        marker_offset: usize,
        samples: usize,
        payload: Option<Vec<u8>>,
    ) -> ReceivedRecord {
        input_record(
            InputObservation::Movement {
                target: [0xab; 16],
                body_len: 283,
                marker_offset,
                yaw: -2.6885,
                pitch: -0.0,
                x,
                y,
                samples,
            },
            payload,
        )
    }

    #[test]
    fn input_log_reports_state_transitions_without_flooding_at_sample_rate() {
        let mut log = InputLog::default();
        let idle = input_record(
            InputObservation::Idle {
                target: [0; 16],
                body_len: 93,
            },
            None,
        );
        let first = log.observe(&idle);
        assert_eq!(first.len(), 1, "first idle line");
        assert!(first[0].contains("channel=1 type=0x635 idle samples=0"));
        assert!(first[0].contains("marker=none"));
        assert!(log.observe(&idle).is_empty(), "repeat idle is silent");

        let anchor = movement_record(9_341.0, 2_790.0, 101, 5, None);
        let entered = log.observe(&anchor);
        assert_eq!(entered.len(), 1, "first position logged as idle");
        assert!(entered[0].contains("idle samples=5 x=9341.0000 y=2790.0000"));
        assert!(entered[0].contains("marker=101"));
        assert!(log.observe(&anchor).is_empty(), "repeat sample is silent");

        let mut x = 9_341.0_f32;
        let mut moving_at = None;
        for index in 1..=50u8 {
            x += 0.23;
            let moved = movement_record(x, 2_790.0, 101, 5, None);
            let lines = log.observe(&moved);
            if lines.iter().any(|line| line.contains("moving")) {
                assert_eq!(lines.len(), 1, "moving transition is one summary line");
                assert!(lines[0].contains("moving samples=5"));
                assert!(lines[0].contains("marker=101"));
                moving_at = Some(index);
            } else if moving_at.is_some() {
                assert!(lines.is_empty(), "quiet walking after transition");
            }
        }
        assert_eq!(
            moving_at,
            Some(21),
            "repeat anchor plus 20-record net window and 3 high windows enters moving"
        );

        let mut stopped_idle = false;
        for _ in 0..50 {
            let stopped = movement_record(x, 2_790.0, 101, 1, None);
            let lines = log.observe(&stopped);
            if !lines.is_empty() {
                assert_eq!(lines.len(), 1, "idle transition is one summary line");
                assert!(lines[0].contains("idle samples=1"));
                stopped_idle = true;
                break;
            }
        }
        assert!(
            stopped_idle,
            "stopping the walk must return the state to idle"
        );
    }

    #[test]
    fn a_stationary_five_sample_buffer_stays_idle() {
        let mut log = InputLog::default();
        let fixed = movement_record(9_342.627, 2_784.514, 100, 5, None);
        let first = log.observe(&fixed);
        assert_eq!(first.len(), 1);
        assert!(first[0].contains("idle samples=5"));
        for _ in 0..5 {
            assert!(
                log.observe(&fixed).is_empty(),
                "identical five-sample buffers never flip to moving"
            );
        }
    }

    #[test]
    fn an_isolated_anchor_is_idle() {
        let mut log = InputLog::default();
        let anchor = movement_record(9_341.441, 2_790.110_4, 63, 1, None);
        let lines = log.observe(&anchor);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("idle samples=1"));
        assert!(log.observe(&anchor).is_empty());
    }

    #[test]
    fn sustained_single_sample_walk_becomes_moving_and_stop_returns_idle() {
        let mut log = InputLog::default();
        let mut x = 9_341.441;
        let first = log.observe(&movement_record(x, 2_790.110_4, 63, 1, None));
        assert_eq!(first.len(), 1);
        assert!(first[0].contains("idle samples=1"));

        let mut moving_at = None;
        for index in 1..=50u8 {
            x += 0.23;
            let lines = log.observe(&movement_record(x, 2_790.110_4, 63, 1, None));
            if lines.iter().any(|line| line.contains("moving")) {
                assert!(lines[0].contains("moving samples=1"));
                moving_at = Some(index);
            }
        }
        assert_eq!(moving_at, Some(22), "single-sample walk enters moving");

        let mut stopped_idle = false;
        for _ in 0..50 {
            let lines = log.observe(&movement_record(x, 2_790.110_4, 63, 1, None));
            if lines.iter().any(|line| line.contains("idle")) {
                assert!(lines[0].contains("idle samples=1"));
                stopped_idle = true;
                break;
            }
        }
        assert!(stopped_idle, "stopped single-sample walk returns idle");
    }

    #[test]
    fn f1b_idle_oscillation_stays_idle() {
        let mut log = InputLog::default();
        let idle_sequence = [
            (9_341.434, 2_790.102_5),
            (9_342.609, 2_790.616_7),
            (9_343.903, 2_790.744_1),
            (9_341.104, 2_789.857),
            (9_340.318, 2_789.016_6),
            (9_339.757, 2_787.817_9),
            (9_340.179, 2_788.787_4),
            (9_341.086, 2_789.846),
            (9_340.33, 2_789.033),
            (9_341.104, 2_789.857),
            (9_341.562_5, 2_790.177_2),
            (9_341.0, 2_790.0),
        ];
        let mut saw_idle = false;
        for index in 0..120usize {
            let (x, y) = idle_sequence[index % idle_sequence.len()];
            let lines = log.observe(&movement_record(x, y, 65, 1, None));
            assert!(
                lines.iter().all(|line| !line.contains("moving")),
                "F1b record {index} at ({x}, {y}) must not log moving"
            );
            if lines.iter().any(|line| line.contains("idle")) {
                saw_idle = true;
            }
        }
        assert!(saw_idle);
        assert!(!log.motion.is_moving(), "F1b idle wobble stays idle");
    }

    #[test]
    fn payload_hex_line_is_exact_and_truncates_at_1024_bytes() {
        let short = format_payload_line("idle", "0x635", Some(&[0xde, 0xad, 0xbe, 0xef]))
            .expect("short payload line");
        assert_eq!(
            short,
            "input: payload channel=1 type=0x635 state=idle len=4 hex=deadbeef"
        );

        let big = vec![0xab; 1025];
        let truncated =
            format_payload_line("moving", "0x635", Some(&big)).expect("truncated payload line");
        let expected = format!(
            "input: payload channel=1 type=0x635 state=moving len=1025 shown=1024 truncated=true hex={}",
            "ab".repeat(1024)
        );
        assert_eq!(truncated, expected);
        assert!(format_payload_line("idle", "0x635", None).is_none());
    }

    #[test]
    fn payload_hex_dedupes_by_payload_length_marker_and_samples() {
        let mut log = InputLog::default();
        let idle = input_record(
            InputObservation::Idle {
                target: [0; 16],
                body_len: 93,
            },
            Some(vec![0x11; 121]),
        );
        let first = log.observe(&idle);
        assert_eq!(first.len(), 2, "state line plus payload hex");
        assert!(first[0].contains("idle samples=0"));
        assert!(first[1].contains("type=0x635 state=idle len=121 hex="));
        assert!(!first[1].contains("truncated"));
        assert!(
            log.observe(&idle).is_empty(),
            "same shape does not repeat payload hex"
        );

        let moving = movement_record(9_344.765, 2_783.276_4, 101, 5, Some(vec![0xab; 410]));
        let entered = log.observe(&moving);
        assert_eq!(
            entered.len(),
            2,
            "new shape logs state line plus payload hex"
        );
        assert!(entered[0].contains("idle samples=5"));
        assert!(entered[1].contains("type=0x635 state=idle len=410 hex="));
        assert!(!entered[1].contains("truncated"));
        assert!(
            log.observe(&moving).is_empty(),
            "repeated moving shape is silent"
        );

        let new_marker = movement_record(9_344.765, 2_783.276_4, 102, 5, Some(vec![0xcd; 410]));
        let marker_lines = log.observe(&new_marker);
        assert_eq!(
            marker_lines.len(),
            1,
            "new marker offset logs payload hex even with quiet state"
        );
        assert!(marker_lines[0].contains("len=410 hex=cdcd"));

        let new_samples = movement_record(9_344.765, 2_783.276_4, 101, 4, Some(vec![0xef; 410]));
        let sample_lines = log.observe(&new_samples);
        assert_eq!(sample_lines.len(), 1, "new sample count logs payload hex");
        assert!(sample_lines[0].contains("len=410 hex=efef"));
    }

    #[test]
    fn seen_shapes_are_bounded_and_verbose_survives_the_cap() {
        let mut log = InputLog::new(InputVerbosity::Verbose);
        for index in 0..INPUT_PAYLOAD_SHAPE_LIMIT {
            let record = movement_record(9_000.0, 2_000.0, 63, 1, Some(vec![0x11; 10 + index]));
            let lines = log.observe(&record);
            assert_eq!(
                lines
                    .iter()
                    .filter(|line| line.starts_with("input: payload"))
                    .count(),
                1,
                "shape {index} logs payload hex below the cap"
            );
        }
        assert_eq!(log.seen_shapes.len(), INPUT_PAYLOAD_SHAPE_LIMIT);
        assert_eq!(log.omitted_shapes, 0);

        let over = movement_record(
            9_000.0,
            2_000.0,
            63,
            1,
            Some(vec![0xaa; 10 + INPUT_PAYLOAD_SHAPE_LIMIT]),
        );
        let over_lines = log.observe(&over);
        assert_eq!(over_lines.len(), 1, "over-cap shape keeps verbose only");
        assert!(over_lines[0].starts_with("input: verbose"));
        assert!(!over_lines[0].contains("hex="));
        assert_eq!(log.seen_shapes.len(), INPUT_PAYLOAD_SHAPE_LIMIT);
        assert_eq!(log.omitted_shapes, 1);

        let known = movement_record(9_000.0, 2_000.0, 63, 1, Some(vec![0x11; 10]));
        let known_lines = log.observe(&known);
        assert_eq!(known_lines.len(), 1);
        assert!(known_lines[0].starts_with("input: verbose"));
        assert!(!known_lines[0].contains("hex="));
        assert_eq!(log.omitted_shapes, 1, "known shapes do not count omitted");
    }

    #[test]
    fn verbose_logs_one_short_line_per_record_without_hex_or_target() {
        let mut log = InputLog::new(InputVerbosity::Verbose);
        let idle = input_record(
            InputObservation::Idle {
                target: [0xab; 16],
                body_len: 91,
            },
            Some(vec![0x11; 119]),
        );
        let first = log.observe(&idle);
        assert_eq!(first.len(), 3, "verbose line, state line, payload hex");
        assert_eq!(
            first[0],
            "input: verbose channel=1 type=0x635 state=idle len=119 body=91 marker=none samples=0 x=none y=none yaw=none pitch=none dx=none dy=none"
        );
        assert!(!first[0].contains("hex="));
        assert!(!first[0].contains("abab"));
        let second = log.observe(&idle);
        assert_eq!(second.len(), 1, "verbose keeps one line per record");
        assert!(second[0].starts_with("input: verbose"));
        assert!(!second[0].contains("hex="));

        let anchor = movement_record(9_341.441, 2_790.110_4, 63, 1, None);
        let lines = log.observe(&anchor);
        assert_eq!(lines.len(), 2, "verbose line plus state transition line");
        assert!(lines[0].starts_with("input: verbose channel=1 type=0x635 state=idle"));
        assert!(lines[0].contains("len=0 body=283 marker=63 samples=1"));
        assert!(lines[0].contains("x=9341.4414 y=2790.1104"));
        assert!(lines[0].contains("yaw=-2.6885 pitch=-0.0000"));
        assert!(lines[0].contains("dx=none dy=none"));
        assert!(!lines[0].contains("hex="));

        let next = movement_record(9_341.741, 2_790.110_4, 63, 1, None);
        let next_lines = log.observe(&next);
        assert_eq!(next_lines.len(), 1, "quiet step only verbose");
        assert!(next_lines[0].contains("dx=0.2998 dy=0.0000"));
        assert!(!next_lines[0].contains("hex="));
    }

    #[test]
    fn malformed_channel_one_records_are_counted_without_flooding() {
        let mut log = InputLog::default();
        let bad = input_record(
            InputObservation::Malformed {
                error: InputError::CrcMismatch {
                    declared: 1,
                    computed: 2,
                },
            },
            Some(vec![0xaa; 64]),
        );
        let first = log.observe(&bad);
        assert_eq!(first.len(), 2, "first malformed kind logs payload hex once");
        assert!(first[0].contains("malformed count=1"));
        assert!(first[1].contains("state=malformed len=64 hex="));
        for _ in 2..INPUT_LOG_MALFORMED_EVERY {
            assert!(log.observe(&bad).is_empty(), "malformed repeats are silent");
        }
        let hundredth = log.observe(&bad);
        assert_eq!(hundredth.len(), 1, "periodic summary has no payload hex");
        assert!(hundredth[0].contains("malformed count=100"));
        assert!(hundredth[0].contains("records=100"));

        let other_kind = input_record(
            InputObservation::Malformed {
                error: InputError::LengthMismatch {
                    declared: 5,
                    actual: 4,
                },
            },
            Some(vec![0xbb; 10]),
        );
        let new_kind = log.observe(&other_kind);
        assert_eq!(new_kind.len(), 2, "first malformed of a new kind logs hex");
        assert!(new_kind[0].contains("malformed count=101"));
        assert!(new_kind[1].contains("state=malformed len=10 hex=bbbbbbbbbbbbbbbbbbbb"));
    }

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
    fn step_timeout_combines_tick_and_session_deadlines_without_zero() {
        assert_eq!(
            step_timeout(Duration::from_millis(19), 4),
            Duration::from_millis(4)
        );
        assert_eq!(
            step_timeout(Duration::from_millis(7), 20),
            Duration::from_millis(7)
        );
        assert_eq!(step_timeout(Duration::ZERO, 20), Duration::from_millis(1));
        assert_eq!(
            step_timeout(Duration::from_millis(19), 0),
            Duration::from_millis(1)
        );
        assert_eq!(
            step_timeout(Duration::from_millis(20), 0),
            Duration::from_millis(1)
        );
        assert_eq!(
            step_timeout(Duration::from_millis(20), 20),
            Duration::from_millis(20)
        );
    }

    #[test]
    fn actor_guid_formats_as_lowercase_32_hex() {
        assert_eq!(
            actor_guid_hex([
                0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd,
                0xee, 0xff,
            ]),
            "00112233445566778899aabbccddeeff"
        );
    }

    #[test]
    fn trial_config_requires_a_guid_before_objective_ids() {
        assert_eq!(
            trial_config(std::iter::empty()).expect("no trial"),
            TrialConfig::default()
        );
        let parsed = trial_config(
            ["00112233445566778899aabbccddeeff", "0xaa", "bb"]
                .into_iter()
                .map(String::from),
        )
        .expect("trial config");
        assert_eq!(
            parsed.actors,
            vec![[
                0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd,
                0xee, 0xff,
            ]]
        );
        assert_eq!(parsed.catalog, vec![0xaa, 0xbb]);
        assert!(trial_config(["abc"].into_iter().map(String::from)).is_err());
    }

    #[test]
    fn post_v3_ladder_loads_the_four_rotating_state_variants() {
        let mut plan = post_v3_ladder(None).expect("all four state variants load");
        for burst in 0..4 {
            let chunks = plan.state_stream_chunks().expect("burst");
            assert_eq!(chunks.len(), 7, "variant {burst} stays seven chunks");
            assert_eq!(
                chunks.last().expect("last chunk").0.len(),
                570,
                "variant {burst} keeps the same geometry"
            );
        }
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
