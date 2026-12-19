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
use everfall_world::{
    ACTION_LIST_INPUT_WIRE_ID, Decision, InputError, InputObservation, PostV3Ladder,
    ReceivedRecord, RepAnswer, RepSession, WorldClock,
};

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
    let mut input_log = InputLog::new(input_verbosity_from_env());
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
                "post-registration ladder armed: {rungs} record(s) after the 0x15d heartbeat (0x40a calendar, 0x1be coatlicue timing, self-ident 0x65c, spawn point 0x651, 0xa4 client add entry, 0x14f time synch, 0x18a6 grid tracking, 0xa4 client add entry, level info 0x663, spawn baseline 0x08, emitted state 0x08; periodic stream rotates 0x98/0x9a/0x9c/0x9e)"
            ));
        }
        Err(error) => log(format_args!(
            "post-registration ladder unavailable, answering registration only: {error}"
        )),
    }

    let mut active_peer: Option<SocketAddr> = None;

    loop {
        // Sleep at most until the next ladder record is due, so the reference's
        // 4 ms chunk gap is honoured instead of being rounded up to the idle
        // poll. The session still refuses an early record, so this only wakes it.
        let wait_ms = if active_peer.is_some_and(|peer| server.is_connected(peer)) {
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
                        Milestone::Connected { peer } => {
                            active_peer = Some(peer);
                            log(format_args!("Connected"));
                        }
                        Milestone::ApplicationData { peer, data } => {
                            log(format_args!("application data: {} bytes", data.len()));
                            answer(
                                &mut session,
                                &mut server,
                                peer,
                                &data,
                                start,
                                &mut input_log,
                            );
                        }
                        Milestone::CloseNotify { peer } => {
                            if active_peer == Some(peer) {
                                active_peer = None;
                            }
                            log(format_args!("close_notify"));
                        }
                    }
                }
            }
            Err(error) => {
                log(format_args!("fatal Error: {error}"));
                return ExitCode::FAILURE;
            }
        }
        if let Some(peer) = active_peer
            && server.is_connected(peer)
        {
            pump_ladder(&mut session, &mut server, peer, start);
        }
    }
}

/// Send the post-registration datagram the session's clock says is due, then
/// every reliable record whose ACK is overdue.
fn pump_ladder(session: &mut RepSession, server: &mut Server, peer: SocketAddr, start: Instant) {
    let now = clock_ms(start);
    match session.tick(now) {
        Ok(replies) => {
            for reply in replies {
                match server.send_application_data(peer, &reply) {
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
                match server.send_application_data(peer, &resend) {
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
fn answer(
    session: &mut RepSession,
    server: &mut Server,
    peer: SocketAddr,
    data: &[u8],
    start: Instant,
    input_log: &mut InputLog,
) {
    let was_answered = session.v3_responded();
    let connect_replies = session.connect_replies();
    let time_facet = session.time_facet();
    match session.on_app_data_reported(data, clock_ms(start)) {
        Ok(answer) => {
            report_inbound(&answer, input_log);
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
                match server.send_application_data(peer, &reply) {
                    Ok(sent) => log(format_args!("rep reply sent: {sent} bytes")),
                    Err(error) => log(format_args!("rep reply failed: {error}")),
                }
            }
            if answer.time_facet.is_some() && answer.time_facet != time_facet {
                answer_time(session, server, peer, start);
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
fn answer_time(session: &mut RepSession, server: &mut Server, peer: SocketAddr, start: Instant) {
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
                match server.send_application_data(peer, &reply) {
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
fn report_inbound(answer: &RepAnswer, input_log: &mut InputLog) {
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
        for line in input_log.observe(record) {
            log(format_args!("{line}"));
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

/// Environment switch for per-record channel-1 verbose lines.
const INPUT_VERBOSE_ENV: &str = "EVERFALL_INPUT_VERBOSE";

/// Logging verbosity for parsed channel-1 input records.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum InputVerbosity {
    /// Only state/position changes and the first payload hex of each shape.
    #[default]
    Summary,
    /// Also one short line for every parsed channel-1 record.
    Verbose,
}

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

/// Read `EVERFALL_INPUT_VERBOSE=1` (or `true`); anything else stays summary.
fn input_verbosity_from_env() -> InputVerbosity {
    match env::var(INPUT_VERBOSE_ENV) {
        Ok(value) if value == "1" || value.eq_ignore_ascii_case("true") => InputVerbosity::Verbose,
        _ => InputVerbosity::Summary,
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

/// One captured `0x08` state bundle body, marker included.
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
/// `SPAWN_BASELINE_EXTENTS` there, and the four record-1 state variants
/// (`0x98`, `0x9a`, `0x9c`, `0x9e`) are re-emitted from typed components, so
/// the bytes are the server's even though the values are still the capture's.
/// Without a trial journal the actor GUID falls back to the captured `0xa4`
/// template.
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
    let state_raw = [
        state_bundle_body(&bundles, "0x98_T0x8_R.bin").ok_or("0x98 bundle absent")?,
        state_bundle_body(&bundles, "0x9a_T0x8_R.bin").ok_or("0x9a bundle absent")?,
        state_bundle_body(&bundles, "0x9c_T0x8_R.bin").ok_or("0x9c bundle absent")?,
        state_bundle_body(&bundles, "0x9e_T0x8_R.bin").ok_or("0x9e bundle absent")?,
    ];
    let state_bundles = [
        &state_raw[0][..],
        &state_raw[1][..],
        &state_raw[2][..],
        &state_raw[3][..],
    ];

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
            state_bundles,
            actor_guid,
        },
        &extents,
        &Decision::Accepted,
    )
    .map_err(|error| error.to_string())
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
}
