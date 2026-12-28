//! One simulated player on the real DTLS and REP network path.

use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::net::SocketAddr;
use std::thread;
use std::time::{Duration, Instant};

use everfall_wire::{
    BuildTag, CarrierError, Compression, DEFAULT_WELCOME, Datagram, Envelope, InputAction,
    InputActions, InputFrame, Lz4Error, MAX_STOPPED_INTERESTS, MessageRecord, PROLOGUE_HEAD,
    PROLOGUE_TAIL, RECORD_TYPE_MARKER, Reader, SM_CLOCK_SYNC, SM_CONNECT_ACK, SM_CONNECT_REQUEST,
    SM_CT_ACKS, SPAWN_BASELINE_EXTENTS, SYSTEM_CHANNEL, SpawnBaselineState, StateComponent,
    WireError, decode_records, decompress_block, generated::FlowWorldEntryRungRegistration,
};

use crate::ack::{AckSet, ack_datagram};
use crate::client::{DtlsClient, NetError, Received, Traffic};
use crate::config::{ActionStep, Ending, PathMode, RunConfig};
use crate::encode::{encode_action_list_input, encode_registration_request};

/// One input frame is 50 ms on the measured 20 Hz client step.
const INPUT_PERIOD: Duration = Duration::from_millis(50);

/// The real client coalesces its transport ACKs; the measured gap is 50-110 ms.
const ACK_COALESCE: Duration = Duration::from_millis(50);

/// How long the entry ladder may take before the player reports a timeout.
const ENTRY_TIMEOUT: Duration = Duration::from_secs(20);

/// How long the simulated client waits after going silent, past the server's
/// measured 10 s silence timeout, before it ends or reconnects.
const SILENCE_WAIT: Duration = Duration::from_millis(10_500);

/// Time between reconnect attempts for a clean close to reach the server.
const RECONNECT_SETTLE: Duration = Duration::from_millis(50);

/// Connect requests the real client flushes after a delayed DTLS handshake.
///
/// Measured 1 s delayed-handshake trace: 10 connect-request records queued while
/// the first `ClientHello` was lost. The simulator sends them in separate envelopes
/// and waits for all answers before V3, as the client did in the trace.
const DELAYED_CONNECT_BATCH: usize = 10;

/// Measured spawn feet in the client accessor frame (spawn baseline card).
const SPAWN_FEET: (f32, f32) = (9_343.642, 2_786.732_7);

/// Measured W-hold walking speed: 22.9939 u in 4.5 s (run-20261219-f1e-variants).
const WALK_SPEED: f64 = 5.11;

/// Camera stand-off from finding 2026-12-24-input-position-is-the-camera.
const CAMERA_DISTANCE: f32 = 3.0;
const CAMERA_RIGHT: f32 = 0.5;
const CAMERA_HEIGHT: f32 = 87.5;

/// Initial camera angles; the simulated path starts looking along +Y.
const INITIAL_YAW: f32 = 0.0;
const INITIAL_PITCH: f32 = 0.0;

/// Measured 1.460 build tag texts, indexed by their tag 0..=5.
const BUILD_TAGS: [&str; 6] = ["[RETAIL]", "Javelin", "1", "460", "6033", "6024067"];

/// Why a simulated session could not complete.
#[derive(Debug)]
#[non_exhaustive]
pub enum ClientError {
    /// DTLS or UDP failure.
    Net(NetError),
    /// Carrier framing failure.
    Carrier(CarrierError),
    /// Named field codec failure.
    Wire(WireError),
    /// LZ4 body failure.
    Lz4(Lz4Error),
    /// A protocol deadline passed.
    Timeout(&'static str),
}

impl fmt::Display for ClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Net(source) => write!(f, "net: {source}"),
            Self::Carrier(source) => write!(f, "carrier: {source}"),
            Self::Wire(source) => write!(f, "wire: {source}"),
            Self::Lz4(source) => write!(f, "lz4: {source}"),
            Self::Timeout(what) => write!(f, "timed out: {what}"),
        }
    }
}

impl std::error::Error for ClientError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Net(source) => Some(source),
            Self::Carrier(source) => Some(source),
            Self::Wire(source) => Some(source),
            Self::Lz4(source) => Some(source),
            Self::Timeout(_) => None,
        }
    }
}

impl From<NetError> for ClientError {
    fn from(source: NetError) -> Self {
        Self::Net(source)
    }
}

impl From<CarrierError> for ClientError {
    fn from(source: CarrierError) -> Self {
        Self::Carrier(source)
    }
}

impl From<WireError> for ClientError {
    fn from(source: WireError) -> Self {
        Self::Wire(source)
    }
}

impl From<Lz4Error> for ClientError {
    fn from(source: Lz4Error) -> Self {
        Self::Lz4(source)
    }
}

/// Whether a remote actor appeared or disappeared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresenceKind {
    /// Remote actor announced by 0xa4.
    Enter,
    /// Remote actor removed by 0xa8.
    Leave,
}

/// One remote presence event seen while draining after a freeze.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresenceEvent {
    /// Enter or leave.
    pub kind: PresenceKind,
    /// Remote actor GUID.
    pub actor: [u8; 16],
}

/// What was waiting in the socket when a frozen client resumed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FreezeReport {
    /// Carrier application datagrams read while draining.
    pub datagrams_waiting: u64,
    /// Distinct reliable record identities (channel, sequence, reliable sequence).
    pub distinct_reliable_messages: u64,
    /// Reliable copies whose identity was already seen (includes presence copies).
    pub repeated_reliable_copies: u64,
    /// Repeated reliable copies carrying 0xa4 remote create or 0xa8 remote remove.
    pub repeated_presence_copies: u64,
    /// Order of first occurrences of distinct remote enters/leaves in the drain.
    pub presence_order: Vec<PresenceEvent>,
    /// Distinct reliable messages whose first typed payload is state bundle 0x08.
    pub state_bundles_waiting: u64,
    /// Time from resume to all queued datagrams processed and `ACKed`.
    pub time_to_drain: Duration,
}

/// What one simulated session observed and sent.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionReport {
    /// UDP datagrams sent, DTLS handshake included.
    pub udp_datagrams_sent: u64,
    /// UDP bytes sent, DTLS handshake included.
    pub udp_bytes_sent: u64,
    /// UDP datagrams received, DTLS handshake included.
    pub udp_datagrams_received: u64,
    /// UDP bytes received, DTLS handshake included.
    pub udp_bytes_received: u64,
    /// Carrier application datagrams sent.
    pub carrier_datagrams_sent: u64,
    /// Carrier application bytes sent.
    pub carrier_bytes_sent: u64,
    /// Carrier application datagrams received.
    pub carrier_datagrams_received: u64,
    /// Carrier application bytes received.
    pub carrier_bytes_received: u64,
    /// Carrier records received (including resends).
    pub records_received: u64,
    /// `SM_CT_ACKS` datagrams sent.
    pub acks_sent: u64,
    /// Reliable records seen again with the same channel and sequence pair.
    pub resends_seen: u64,
    /// Remote actors announced by `ClientAddEntryMsg` (0xa4).
    pub remote_actors_entered: u64,
    /// Remote actors removed by `ClientRemoveEntryMsg` (0xa8).
    pub remote_actors_left: u64,
    /// Remote actor GUIDs announced, in arrival order.
    pub remote_entered_actors: Vec<[u8; 16]>,
    /// Remote actor GUIDs removed, in arrival order.
    pub remote_left_actors: Vec<[u8; 16]>,
    /// Local actor GUID learned from the server's own `0xa4` announcement.
    pub own_actor: Option<[u8; 16]>,
    /// The server answered the V3 registration request.
    pub registered: bool,
    /// The spawn baseline (first complete 0x08 message) arrived.
    pub entered: bool,
    /// Time from session start (handshake included) to entry, when it entered.
    pub time_to_enter: Option<Duration>,
    /// Number of 0x635 carrier datagrams sent.
    pub input_packets_sent: u64,
    /// Planar camera displacement from the first input frame to the last.
    pub walked_units: f32,
    /// Yaw of the first input frame, when any input was sent.
    pub initial_yaw: Option<f32>,
    /// Pitch of the first input frame, when any input was sent.
    pub initial_pitch: Option<f32>,
    /// Length of the accepted spawn bundle body, when it was seen.
    pub spawn_body_len: Option<u64>,
    /// Decoded paperdoll fragment length of the spawn bundle, when seen.
    pub spawn_paperdoll_len: Option<u64>,
    /// Decoded backpack fragment length of the spawn bundle, when seen.
    pub spawn_backpack_len: Option<u64>,
    /// Remote actors still present when the report was taken.
    pub remote_present_actors: Vec<[u8; 16]>,
    /// Result of the optional freeze drain, when a freeze happened.
    pub freeze: Option<FreezeReport>,
}

/// Run one simulated player session and return its counts.
///
/// # Errors
/// Returns [`ClientError`] when DTLS, Carrier framing, message encoding or the
/// entry deadline fails.
pub fn run_session(address: SocketAddr, config: &RunConfig) -> Result<SessionReport, ClientError> {
    Session::run(address, config)
}

/// Run a session and reconnect in fresh DTLS sessions `reconnects` times.
///
/// # Errors
/// Returns [`ClientError`] when any session fails.
pub fn run_with_reconnect(
    address: SocketAddr,
    config: &RunConfig,
    reconnects: u32,
) -> Result<Vec<SessionReport>, ClientError> {
    let mut reports = Vec::new();
    for index in 0..=reconnects {
        if index > 0 && config.ending == Ending::CleanLeave {
            thread::sleep(RECONNECT_SETTLE);
        }
        reports.push(run_session(address, config)?);
    }
    Ok(reports)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Connected,
    Accepted,
    RegistrationSent,
    Registered,
    Entered,
}

#[derive(Debug, Clone, Copy)]
struct SpawnShape {
    body: usize,
    paperdoll: usize,
    backpack: usize,
}

#[derive(Debug)]
struct EntryProgress {
    phase: Phase,
    spawn: Option<SpawnShape>,
    entry_time: Option<Instant>,
}

impl EntryProgress {
    const fn new() -> Self {
        Self {
            phase: Phase::Connected,
            spawn: None,
            entry_time: None,
        }
    }

    fn observe_message(&mut self, wire_id: u32, body: &[u8], now: Instant) {
        match wire_id {
            0x03 => {
                if is_successful_registration_answer(body)
                    && matches!(self.phase, Phase::Accepted | Phase::RegistrationSent)
                {
                    self.phase = Phase::Registered;
                }
                self.maybe_enter(now);
            }
            0x08 if self.spawn.is_none() => {
                if let Some(shape) = spawn_shape(body) {
                    self.spawn = Some(shape);
                    self.maybe_enter(now);
                }
            }
            _ => {}
        }
    }

    fn maybe_enter(&mut self, now: Instant) {
        if self.phase == Phase::Registered && self.spawn.is_some() {
            self.phase = Phase::Entered;
            self.entry_time = Some(now);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FreezeState {
    Idle,
    Armed(Instant),
    Done,
}

#[derive(Debug)]
struct Session {
    config: RunConfig,
    dtls: DtlsClient,
    address: SocketAddr,
    started: Instant,
    next_envelope_seq: u16,
    input_sequence: u16,
    next_frame_id: u16,
    progress: EntryProgress,
    freeze_state: FreezeState,
    freeze_report: Option<FreezeReport>,
    own_actor: Option<[u8; 16]>,
    remote_present: HashSet<[u8; 16]>,
    remote_entered_actors: Vec<[u8; 16]>,
    remote_left_actors: Vec<[u8; 16]>,
    acks: AckSet,
    seen_reliable: HashSet<(u8, u16, u16)>,
    chunks: ChunkAssembler,
    frames: Vec<InputFrame>,
    input_steps: u32,
    input_packets_sent: u64,
    first_camera: Option<[f32; 2]>,
    walked_units: f32,
    initial_yaw: Option<f32>,
    initial_pitch: Option<f32>,
    expected_connect_acks: usize,
    accepted_connect_envelopes: HashSet<u16>,
    next_retry: Instant,
    next_ack: Instant,
    next_input: Instant,
    input_started: Option<Instant>,
    carrier_datagrams_sent: u64,
    carrier_bytes_sent: u64,
    carrier_datagrams_received: u64,
    carrier_bytes_received: u64,
    records_received: u64,
    acks_sent: u64,
    resends_seen: u64,
}

#[derive(Debug)]
struct ChunkPiece {
    count: u16,
    payload: Vec<u8>,
}

#[derive(Debug)]
struct ActiveChunks {
    count: u16,
    chunks: Vec<Option<Vec<u8>>>,
}

impl ActiveChunks {
    fn new(count: u16) -> Self {
        Self {
            count,
            chunks: vec![None; usize::from(count)],
        }
    }

    fn put(&mut self, index: usize, payload: &[u8]) {
        if let Some(slot) = self.chunks.get_mut(index)
            && slot.is_none()
        {
            *slot = Some(payload.to_vec());
        }
    }

    fn complete(&self) -> bool {
        self.chunks.iter().all(Option::is_some)
    }

    fn assemble(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for bytes in self.chunks.iter().flatten() {
            out.extend_from_slice(bytes);
        }
        out
    }
}

#[derive(Debug, Default)]
struct ChunkAssembler {
    active: BTreeMap<u16, ActiveChunks>,
    orphans: BTreeMap<u16, ChunkPiece>,
}

impl ChunkAssembler {
    /// Feed one chunk of a multi-chunk reliable message.
    ///
    /// A chunk that starts with a typed record header opens its own message at
    /// its sequence (so several messages may be reassembling at once). Other
    /// chunks attach to the open message whose sequence range contains them, or
    /// wait as orphans for their starter. The first payload at each index wins.
    fn feed_chunk(&mut self, sequence: u16, count: u16, payload: &[u8]) -> Option<Vec<u8>> {
        if typed_header_wire_id(payload).is_some() {
            let active = self
                .active
                .entry(sequence)
                .or_insert_with(|| ActiveChunks::new(count));
            if active.count != count {
                *active = ActiveChunks::new(count);
            }
            active.put(0, payload);
            let orphans = std::mem::take(&mut self.orphans);
            for (orphan_sequence, piece) in orphans {
                let delta = orphan_sequence.wrapping_sub(sequence);
                if piece.count == count && delta > 0 && delta < count {
                    if let Some(active) = self.active.get_mut(&sequence) {
                        active.put(usize::from(delta), &piece.payload);
                    }
                } else {
                    self.orphans.insert(orphan_sequence, piece);
                }
            }
            return self.take_complete(sequence);
        }
        if let Some(base) = self.active.iter().find_map(|(&base, active)| {
            (active.count == count && sequence.wrapping_sub(base) < count).then_some(base)
        }) {
            if let Some(active) = self.active.get_mut(&base) {
                active.put(usize::from(sequence.wrapping_sub(base)), payload);
            }
            return self.take_complete(base);
        }
        self.orphans.entry(sequence).or_insert_with(|| ChunkPiece {
            count,
            payload: payload.to_vec(),
        });
        None
    }

    fn take_complete(&mut self, base: u16) -> Option<Vec<u8>> {
        if self.active.get(&base).is_some_and(ActiveChunks::complete) {
            self.active.remove(&base).map(|active| active.assemble())
        } else {
            None
        }
    }
}

#[derive(Debug, Default)]
struct FreezeCounters {
    datagrams_waiting: u64,
    distinct_reliable_messages: u64,
    repeated_reliable_copies: u64,
    repeated_presence_copies: u64,
    presence_order: Vec<PresenceEvent>,
    state_bundles_waiting: u64,
    seen: HashSet<(u8, u16, u16)>,
}

impl FreezeCounters {
    fn observe(&mut self, datagram: &[u8]) {
        let Ok((envelope, body)) = Envelope::decode(datagram) else {
            return;
        };
        let Ok(decoded) = (if envelope.is_compressed() {
            decompress_block(body).map_err(|_| ())
        } else {
            Ok(body.to_vec())
        }) else {
            return;
        };
        let Ok(records) = decode_records(&decoded) else {
            return;
        };
        for record in records {
            if !record.is_reliable() {
                continue;
            }
            let key = (
                record.channel(),
                record.sequence(),
                record.reliable_sequence(),
            );
            let complete = read_complete_typed(record.payload());
            let wire_id = complete
                .map(|(id, _)| id)
                .or_else(|| typed_header_wire_id(record.payload()));
            let presence = complete.and_then(|(id, body)| match id {
                0xa4 | 0xa8 => actor_body(body).map(|actor| (id, actor)),
                _ => None,
            });
            if self.seen.insert(key) {
                self.distinct_reliable_messages += 1;
                if wire_id == Some(0x08) {
                    self.state_bundles_waiting += 1;
                }
                if let Some((id, actor)) = presence {
                    self.presence_order.push(PresenceEvent {
                        kind: if id == 0xa4 {
                            PresenceKind::Enter
                        } else {
                            PresenceKind::Leave
                        },
                        actor,
                    });
                }
            } else {
                self.repeated_reliable_copies += 1;
                if presence.is_some() {
                    self.repeated_presence_copies += 1;
                }
            }
        }
    }

    fn finish(self, time_to_drain: Duration) -> FreezeReport {
        FreezeReport {
            datagrams_waiting: self.datagrams_waiting,
            distinct_reliable_messages: self.distinct_reliable_messages,
            repeated_reliable_copies: self.repeated_reliable_copies,
            repeated_presence_copies: self.repeated_presence_copies,
            presence_order: self.presence_order,
            state_bundles_waiting: self.state_bundles_waiting,
            time_to_drain,
        }
    }
}

impl Session {
    fn run(address: SocketAddr, config: &RunConfig) -> Result<SessionReport, ClientError> {
        let started = Instant::now();
        if let Some(delay) = config.handshake_delay {
            thread::sleep(delay);
        }
        let dtls = DtlsClient::connect(address, &config.trusted_certificate_pem)?;
        let delayed = config.handshake_delay.is_some();
        let mut session = Self {
            config: config.clone(),
            dtls,
            address,
            started,
            next_envelope_seq: 2,
            input_sequence: 0,
            next_frame_id: 0,
            progress: EntryProgress::new(),
            freeze_state: FreezeState::Idle,
            freeze_report: None,
            own_actor: None,
            remote_present: HashSet::new(),
            remote_entered_actors: Vec::new(),
            remote_left_actors: Vec::new(),
            acks: AckSet::default(),
            seen_reliable: HashSet::new(),
            chunks: ChunkAssembler::default(),
            frames: Vec::new(),
            input_steps: 0,
            input_packets_sent: 0,
            first_camera: None,
            walked_units: 0.0,
            initial_yaw: None,
            initial_pitch: None,
            expected_connect_acks: if delayed { DELAYED_CONNECT_BATCH } else { 1 },
            accepted_connect_envelopes: HashSet::new(),
            next_retry: started,
            next_ack: started,
            next_input: started,
            input_started: None,
            carrier_datagrams_sent: 0,
            carrier_bytes_sent: 0,
            carrier_datagrams_received: 0,
            carrier_bytes_received: 0,
            records_received: 0,
            acks_sent: 0,
            resends_seen: 0,
        };
        if delayed {
            for extra in 0..DELAYED_CONNECT_BATCH {
                session.send_connect_request_with_extra(extra)?;
            }
            session.next_retry = started + Duration::from_secs(3600);
        } else {
            session.send_connect_request()?;
            session.next_retry = Instant::now() + Duration::from_secs(1);
        }
        session.drive()?;
        let traffic = session.dtls.traffic();
        Ok(session.report(traffic))
    }

    fn report(&self, traffic: Traffic) -> SessionReport {
        SessionReport {
            udp_datagrams_sent: traffic.datagrams_sent,
            udp_bytes_sent: traffic.bytes_sent,
            udp_datagrams_received: traffic.datagrams_received,
            udp_bytes_received: traffic.bytes_received,
            carrier_datagrams_sent: self.carrier_datagrams_sent,
            carrier_bytes_sent: self.carrier_bytes_sent,
            carrier_datagrams_received: self.carrier_datagrams_received,
            carrier_bytes_received: self.carrier_bytes_received,
            records_received: self.records_received,
            acks_sent: self.acks_sent,
            resends_seen: self.resends_seen,
            remote_actors_entered: self.remote_entered_actors.len() as u64,
            remote_actors_left: self.remote_left_actors.len() as u64,
            remote_entered_actors: self.remote_entered_actors.clone(),
            remote_left_actors: self.remote_left_actors.clone(),
            own_actor: self.own_actor,
            registered: matches!(self.progress.phase, Phase::Registered | Phase::Entered),
            entered: self.progress.phase == Phase::Entered,
            time_to_enter: self
                .progress
                .entry_time
                .map(|at| at.saturating_duration_since(self.started)),
            input_packets_sent: self.input_packets_sent,
            walked_units: self.walked_units,
            initial_yaw: self.initial_yaw,
            initial_pitch: self.initial_pitch,
            spawn_body_len: self.progress.spawn.map(|shape| shape.body as u64),
            spawn_paperdoll_len: self.progress.spawn.map(|shape| shape.paperdoll as u64),
            spawn_backpack_len: self.progress.spawn.map(|shape| shape.backpack as u64),
            remote_present_actors: self.remote_present.iter().copied().collect(),
            freeze: self.freeze_report.clone(),
        }
    }

    fn drive(&mut self) -> Result<(), ClientError> {
        loop {
            let now = Instant::now();
            if let (Some(options), FreezeState::Armed(at)) = (self.config.freeze, self.freeze_state)
                && now >= at
            {
                self.freeze_state = FreezeState::Done;
                thread::sleep(options.duration);
                let report = self.drain_after_freeze()?;
                self.freeze_report = Some(report);
                let resumed = Instant::now();
                self.next_ack = resumed;
                self.next_input = resumed;
                continue;
            }
            if self.progress.phase == Phase::Connected && now >= self.next_retry {
                self.send_connect_request()?;
                self.next_retry = now + Duration::from_secs(1);
            }
            if self.progress.phase == Phase::Accepted {
                self.send_registration_request()?;
                self.progress.phase = Phase::RegistrationSent;
            }
            if self.progress.phase == Phase::Entered && self.input_started.is_none() {
                self.input_started = Some(now);
                self.next_input = now;
            }
            if now >= self.next_ack {
                self.flush_acks()?;
                self.next_ack = now + ACK_COALESCE;
            }
            if self.progress.phase == Phase::Entered {
                while now >= self.next_input {
                    self.send_input()?;
                    self.next_input += INPUT_PERIOD;
                }
                if self.input_started.is_some_and(|start| {
                    now.saturating_duration_since(start) >= self.config.run_for
                }) {
                    break;
                }
            }
            if entry_timed_out(
                self.progress.phase,
                now.saturating_duration_since(self.started),
            ) {
                return Err(ClientError::Timeout("entry ladder"));
            }

            let mut wake = self.next_ack;
            if let FreezeState::Armed(at) = self.freeze_state {
                wake = wake.min(at);
            }
            if self.progress.phase == Phase::Connected {
                wake = wake.min(self.next_retry);
            }
            if self.progress.phase == Phase::Entered {
                wake = wake.min(self.next_input);
            }
            let wait = wake
                .saturating_duration_since(now)
                .clamp(Duration::from_millis(1), Duration::from_millis(20));
            match self.dtls.read_application_data(wait)? {
                Received::Data(data) => self.on_datagram(&data)?,
                Received::Closed => {
                    if self.progress.phase != Phase::Entered {
                        return Err(ClientError::Timeout("server closed before entry"));
                    }
                    break;
                }
                _ => {}
            }
        }
        self.finish()
    }

    fn finish(&mut self) -> Result<(), ClientError> {
        if !self.acks.is_empty() {
            self.flush_acks()?;
        }
        match self.config.ending {
            Ending::CleanLeave => {
                let _ = self.dtls.close_notify()?;
            }
            Ending::Silence => {
                thread::sleep(SILENCE_WAIT);
            }
        }
        Ok(())
    }

    fn next_envelope(&mut self) -> u16 {
        let sequence = self.next_envelope_seq;
        self.next_envelope_seq = self.next_envelope_seq.wrapping_add(1);
        sequence
    }

    fn send_datagram(&mut self, bytes: &[u8]) -> Result<(), ClientError> {
        self.dtls.write_application_data(bytes)?;
        self.carrier_datagrams_sent += 1;
        self.carrier_bytes_sent += bytes.len() as u64;
        Ok(())
    }

    fn send_connect_request(&mut self) -> Result<(), ClientError> {
        self.send_connect_request_with_extra(0)
    }

    fn send_connect_request_with_extra(&mut self, extra: usize) -> Result<(), ClientError> {
        let mut payload = DEFAULT_WELCOME.to_vec();
        payload.resize(4 + extra, 1);
        payload.push(SM_CONNECT_REQUEST);
        let record = MessageRecord::new(SYSTEM_CHANNEL, payload)
            .with_connecting()
            .with_sequence(0)
            .with_reliable_sequence(0xFFFF);
        let sequence = self.next_envelope();
        let datagram = Datagram::new(
            Envelope::new(sequence, Compression::Plaintext),
            vec![record],
        )
        .encode()?;
        self.send_datagram(&datagram)
    }

    fn send_registration_request(&mut self) -> Result<(), ClientError> {
        let tags: Vec<BuildTag> = BUILD_TAGS
            .iter()
            .enumerate()
            .map(|(index, text)| BuildTag {
                tag: index as u32,
                text: (*text).to_owned(),
            })
            .collect();
        let signature = format!("sig:{}", session_uuid());
        let endpoint = self.address.to_string();
        let payload = encode_registration_request(
            &tags,
            &signature,
            &endpoint,
            &self.config.world_id,
            &self.config.character_id,
        )?;
        let record = MessageRecord::new(0, payload)
            .with_reliable()
            .with_sequence(0)
            .with_reliable_sequence(0);
        let sequence = self.next_envelope();
        let datagram = Datagram::new(
            Envelope::new(sequence, Compression::Plaintext),
            vec![record],
        )
        .encode()?;
        self.send_datagram(&datagram)
    }

    fn flush_acks(&mut self) -> Result<(), ClientError> {
        for payload in self.acks.drain_payloads() {
            let sequence = self.next_envelope();
            let bytes = ack_datagram(sequence, payload)?;
            self.send_datagram(&bytes)?;
            self.acks_sent += 1;
        }
        Ok(())
    }

    fn arm_freeze(&mut self, now: Instant) {
        if self.config.freeze.is_some() && self.freeze_state == FreezeState::Idle {
            let Some(options) = self.config.freeze else {
                return;
            };
            self.freeze_state = FreezeState::Armed(now + options.delay);
        }
    }

    fn drain_after_freeze(&mut self) -> Result<FreezeReport, ClientError> {
        let started = Instant::now();
        let mut counters = FreezeCounters::default();
        while let Received::Data(data) = self.dtls.read_application_data(Duration::ZERO)? {
            counters.datagrams_waiting += 1;
            counters.observe(&data);
            self.on_datagram(&data)?;
        }
        self.flush_acks()?;
        Ok(counters.finish(started.elapsed()))
    }

    fn send_input(&mut self) -> Result<(), ClientError> {
        let frame = build_input_frame(
            self.config.path,
            self.input_steps,
            self.next_frame_id,
            &self.config.actions,
        );
        self.initial_yaw.get_or_insert(frame.yaw);
        self.initial_pitch.get_or_insert(frame.pitch);
        let camera = [frame.camera[0], frame.camera[1]];
        if let Some(first) = self.first_camera {
            let dx = camera[0] - first[0];
            let dy = camera[1] - first[1];
            self.walked_units = (dx * dx + dy * dy).sqrt();
        } else {
            self.first_camera = Some(camera);
        }
        self.next_frame_id = self.next_frame_id.wrapping_add(1);
        self.frames.insert(0, frame);
        while self.frames.len() < 5 {
            if let Some(oldest) = self.frames.last().copied() {
                self.frames.push(InputFrame {
                    id: oldest.id.wrapping_sub(1),
                    ..oldest
                });
            } else {
                break;
            }
        }
        self.frames.truncate(5);
        self.input_steps = self.input_steps.wrapping_add(1);

        let actor = self.own_actor.unwrap_or([0_u8; 16]);
        let payload = encode_action_list_input(actor, &self.frames)?;
        let record = MessageRecord::new(1, payload)
            .with_sequence(self.input_sequence)
            .with_reliable_sequence(0);
        self.input_sequence = self.input_sequence.wrapping_add(1);
        let sequence = self.next_envelope();
        let datagram = Datagram::new(
            Envelope::new(sequence, Compression::Plaintext),
            vec![record],
        )
        .encode()?;
        self.send_datagram(&datagram)?;
        self.input_packets_sent = self.input_packets_sent.wrapping_add(1);
        Ok(())
    }

    fn on_datagram(&mut self, data: &[u8]) -> Result<(), ClientError> {
        self.carrier_datagrams_received += 1;
        self.carrier_bytes_received += data.len() as u64;
        let (envelope, body) = Envelope::decode(data)?;
        let decoded_body = if envelope.is_compressed() {
            decompress_block(body)?
        } else {
            body.to_vec()
        };
        let records = decode_records(&decoded_body)?;
        self.records_received += records.len() as u64;
        let mut needs_ack = false;
        let mut connect_ack = false;
        let now = Instant::now();
        for record in &records {
            let duplicate = record.is_reliable()
                && !self.seen_reliable.insert((
                    record.channel(),
                    record.sequence(),
                    record.reliable_sequence(),
                ));
            if duplicate {
                self.resends_seen += 1;
            }
            let system = record.system_message_id();
            if record.channel() == SYSTEM_CHANNEL && system == Some(SM_CONNECT_ACK) {
                connect_ack = true;
            }
            if record.channel() != SYSTEM_CHANNEL
                || !matches!(system, Some(SM_CT_ACKS | SM_CLOCK_SYNC))
            {
                needs_ack = true;
            }
            if record.channel() == 0 && !duplicate {
                self.observe_channel0(record, now);
            }
        }
        if connect_ack && self.progress.phase == Phase::Connected {
            self.accepted_connect_envelopes.insert(envelope.sequence());
            if self.accepted_connect_envelopes.len() >= self.expected_connect_acks {
                self.progress.phase = Phase::Accepted;
            }
        }
        if needs_ack {
            self.acks.receive(envelope.sequence());
        }
        Ok(())
    }

    fn observe_channel0(&mut self, record: &MessageRecord, now: Instant) {
        let count = record.num_chunks();
        if count <= 1 {
            if let Some((wire_id, body)) = read_complete_typed(record.payload()) {
                self.on_message(wire_id, body, now);
            }
            return;
        }
        if let Some(full) = self
            .chunks
            .feed_chunk(record.sequence(), count, record.payload())
            && let Some((wire_id, body)) = read_complete_typed(&full)
        {
            self.on_message(wire_id, body, now);
        }
    }

    fn on_message(&mut self, wire_id: u32, body: &[u8], now: Instant) {
        match wire_id {
            0x03 | 0x08 => self.progress.observe_message(wire_id, body, now),
            0xa4 => {
                if let Some(actor) = actor_body(body) {
                    if self.own_actor.is_none() {
                        self.own_actor = Some(actor);
                    } else if self.own_actor != Some(actor) && self.remote_present.insert(actor) {
                        self.remote_entered_actors.push(actor);
                        self.arm_freeze(now);
                    }
                }
            }
            0xa8 => {
                if let Some(actor) = actor_body(body)
                    && self.own_actor != Some(actor)
                    && self.remote_present.remove(&actor)
                {
                    self.remote_left_actors.push(actor);
                    self.arm_freeze(now);
                }
            }
            _ => {}
        }
    }
}

/// Whether the entry deadline applies; once in the world the run duration wins.
fn entry_timed_out(phase: Phase, elapsed: Duration) -> bool {
    !matches!(phase, Phase::Entered) && elapsed >= ENTRY_TIMEOUT
}

/// Add one step's scripted action bits to `keys`.
fn scripted_keys(keys: &mut Vec<InputAction>, script: &[ActionStep], step: u32) {
    const PERIOD_MS: u128 = 50;
    let elapsed = u128::from(step) * PERIOD_MS;
    let mut start = 0_u128;
    for item in script {
        let hold = item.hold.as_millis().max(1);
        if elapsed >= start && elapsed < start + hold {
            let phase = elapsed - start;
            if item.secondary {
                keys.push(InputAction::Block);
            }
            if item.hold_attack {
                if phase < PERIOD_MS {
                    keys.push(InputAction::AttackPressed);
                }
                keys.push(InputAction::AttackHeld);
            } else if item.press && phase < PERIOD_MS {
                keys.push(InputAction::AttackPressed);
            }
            return;
        }
        start += hold;
    }
}

/// Build one input frame at `step` with zero initial camera angles.
fn build_input_frame(path: PathMode, step: u32, id: u16, script: &[ActionStep]) -> InputFrame {
    let elapsed = INPUT_PERIOD.saturating_mul(step).as_secs_f64();
    let offset = if path == PathMode::Walk {
        (WALK_SPEED * elapsed) as f32
    } else {
        0.0
    };
    let feet_x = SPAWN_FEET.0;
    let feet_y = SPAWN_FEET.1 + offset;
    let yaw = INITIAL_YAW;
    let pitch = INITIAL_PITCH;
    let forward = (-yaw.sin(), yaw.cos());
    let right = (yaw.cos(), yaw.sin());
    let camera = [
        feet_x - CAMERA_DISTANCE * pitch.cos() * forward.0 + CAMERA_RIGHT * right.0,
        feet_y - CAMERA_DISTANCE * pitch.cos() * forward.1 + CAMERA_RIGHT * right.1,
        CAMERA_HEIGHT,
    ];
    let mut keys = Vec::new();
    if path == PathMode::Walk {
        keys.push(InputAction::Forward);
    }
    scripted_keys(&mut keys, script, step);
    let actions = if keys.is_empty() {
        InputActions::NONE
    } else {
        InputActions::of(&keys)
    };
    InputFrame {
        id,
        actions,
        yaw,
        pitch,
        camera,
        velocity: [0.0; 3],
    }
}

/// Read a complete typed record envelope: exact length, marker, wire id and body.
fn read_complete_typed(payload: &[u8]) -> Option<(u32, &[u8])> {
    let mut reader = Reader::new(payload);
    let length = usize::try_from(reader.prefix_varint("length").ok()?).ok()?;
    let frame = reader.take("typed_frame", length).ok()?;
    if !reader.is_empty() {
        return None;
    }
    let mut frame_reader = Reader::new(frame);
    if frame_reader.take("marker", RECORD_TYPE_MARKER.len()).ok()? != RECORD_TYPE_MARKER {
        return None;
    }
    let wire_id = u32::try_from(frame_reader.prefix_varint("wire_id").ok()?).ok()?;
    let body_at = frame_reader.position();
    Some((wire_id, &frame[body_at..]))
}

/// Read a typed record header even when only the first chunk is present.
fn typed_header_wire_id(payload: &[u8]) -> Option<u32> {
    let mut reader = Reader::new(payload);
    reader.prefix_varint("length").ok()?;
    if reader.take("marker", RECORD_TYPE_MARKER.len()).ok()? != RECORD_TYPE_MARKER {
        return None;
    }
    u32::try_from(reader.prefix_varint("wire_id").ok()?).ok()
}

/// Whether `body` is a real successful `0x03` registration answer.
///
/// It must decode as the complete Atlas card, carry the 32-byte session block and
/// a non-empty `[RETAIL].Javelin.` server version. Empty, short or refused bodies
/// do not count.
fn is_successful_registration_answer(body: &[u8]) -> bool {
    let Ok(card) = FlowWorldEntryRungRegistration::decode(body) else {
        return false;
    };
    card.unresolved_block.len() == 32 && card.server_version.starts_with("[RETAIL].Javelin.")
}

/// Identify the complete, coherent, ordered spawn baseline bundle and its shape.
///
/// Fixed fragments must consume their measured extent; variable paperdoll and
/// backpack fragments decode through their own codec, and the next key/type must
/// line up to the end of the single record of 48 fragments.
fn spawn_shape(body: &[u8]) -> Option<SpawnShape> {
    let mut reader = Reader::new(body);
    if reader.u8("prologue_head").ok()? != PROLOGUE_HEAD {
        return None;
    }
    reader.prefix_varint("replication_seq").ok()?;
    if reader.take("prologue_tail", PROLOGUE_TAIL.len()).ok()? != PROLOGUE_TAIL {
        return None;
    }
    let stopped = reader.u8("stopped_interests").ok()?;
    let listed = reader.u8("interest_ids").ok()?;
    if stopped != listed || usize::from(listed) > MAX_STOPPED_INTERESTS {
        return None;
    }
    for _ in 0..listed {
        reader.take("interest", 2).ok()?;
    }
    let declared = reader.prefix_varint("payload_length").ok()?;
    let available = reader.remaining();
    if usize::try_from(declared).ok()? != available {
        return None;
    }
    let payload = reader.take("payload", available).ok()?;
    let mut inner = Reader::new(payload);
    if inner.u8("record_id").ok()? != 1 {
        return None;
    }
    if usize::from(inner.u8("fragment_count").ok()?) != SPAWN_BASELINE_EXTENTS.len() {
        return None;
    }
    let mut paperdoll_len = None;
    let mut backpack_len = None;
    for extent in &SPAWN_BASELINE_EXTENTS {
        let key = inner.prefix_varint("fragment_key").ok()?;
        let type_index = inner.prefix_varint("fragment_type_index").ok()?;
        if key != extent.key || type_index != extent.type_index {
            return None;
        }
        if SpawnBaselineState::recognizes(key, type_index) {
            let before = inner.position();
            <SpawnBaselineState as StateComponent>::read_body(type_index, &mut inner).ok()?;
            let consumed = inner.position() - before;
            let variable = matches!((key, type_index), (62, 3183) | (61, 1755));
            if (key, type_index) == (62, 3183) {
                paperdoll_len = Some(consumed);
            }
            if (key, type_index) == (61, 1755) {
                backpack_len = Some(consumed);
            }
            if !variable && consumed != extent.payload_len {
                return None;
            }
        } else {
            inner.take("fragment_payload", extent.payload_len).ok()?;
        }
    }
    if !inner.is_empty() {
        return None;
    }
    Some(SpawnShape {
        body: body.len(),
        paperdoll: paperdoll_len?,
        backpack: backpack_len?,
    })
}

/// Read the 16-byte actor GUID body of ClientAddEntry/RemoveEntry.
fn actor_body(body: &[u8]) -> Option<[u8; 16]> {
    let raw = body.get(..16)?;
    let mut actor = [0_u8; 16];
    actor.copy_from_slice(raw);
    Some(actor)
}

/// A fresh lower-case RFC-4122-shaped session UUID without an external crate.
fn session_uuid() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let mut bytes = [0_u8; 16];
    bytes[..8].copy_from_slice(&(nanos as u64).to_be_bytes());
    bytes[8..12].copy_from_slice(&(std::process::id()).to_be_bytes());
    let mixed = (nanos >> 64) as u32 ^ 0x9e37_79b9;
    bytes[12..].copy_from_slice(&mixed.to_be_bytes());
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0],
        bytes[1],
        bytes[2],
        bytes[3],
        bytes[4],
        bytes[5],
        bytes[6],
        bytes[7],
        bytes[8],
        bytes[9],
        bytes[10],
        bytes[11],
        bytes[12],
        bytes[13],
        bytes[14],
        bytes[15]
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn hex_bytes(hex: &str) -> Vec<u8> {
        (0..hex.len())
            .step_by(2)
            .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).expect("hex digit pair"))
            .collect()
    }

    fn wire_body(wire_id: u32) -> Vec<u8> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let text = fs::read_to_string(root.join("research/fixtures/wire/wire-bodies.json"))
            .expect("wire body fixture");
        let needle = format!("\"wire_id\": {wire_id},");
        let at = text.find(&needle).expect("wire id in fixture");
        let body_key = "\"body\": \"";
        let start = text[at..].find(body_key).expect("body key") + body_key.len() + at;
        let end = text[start..].find('"').expect("body end") + start;
        hex_bytes(&text[start..end])
    }

    fn spawn_body() -> Vec<u8> {
        wire_body(8)
    }

    fn registration_body() -> Vec<u8> {
        wire_body(3)
    }

    fn registration_body_with_version(version: &str) -> Vec<u8> {
        let mut out = Vec::new();
        let mut writer = everfall_wire::Writer::new(&mut out);
        writer.u32be(0);
        writer.u64be(0);
        writer.prefix_varint(32).expect("block len");
        writer.raw(&[0_u8; 32]);
        writer
            .prefix_varint(version.len() as u64)
            .expect("version len");
        writer.raw(version.as_bytes());
        for _ in 0..4 {
            writer.u8(0);
        }
        out
    }

    fn spawn_payload(body: &[u8]) -> Vec<u8> {
        let mut frame = Vec::with_capacity(body.len() + 3);
        frame.extend_from_slice(&RECORD_TYPE_MARKER);
        frame.push(0x08);
        frame.extend_from_slice(body);
        let mut payload = Vec::new();
        everfall_wire::Writer::new(&mut payload)
            .vlq32(frame.len() as u64)
            .expect("vlq length");
        payload.extend_from_slice(&frame);
        payload
    }

    fn record_header_offset(body: &[u8]) -> usize {
        let mut reader = Reader::new(body);
        assert_eq!(reader.u8("prologue_head").expect("head"), 1);
        reader.prefix_varint("replication_seq").expect("seq");
        reader.take("tail", 4).expect("tail");
        let stopped = usize::from(reader.u8("stopped").expect("stopped"));
        let listed = reader.u8("listed").expect("listed");
        assert_eq!(stopped, usize::from(listed));
        for _ in 0..listed {
            reader.take("interest", 2).expect("interest");
        }
        reader.prefix_varint("payload_length").expect("payload len");
        reader.position()
    }

    #[test]
    fn initial_input_angles_are_zero_and_walking_moves_along_y() {
        let first = build_input_frame(PathMode::Walk, 0, 0, &[]);
        assert_eq!(first.yaw.to_bits(), 0.0_f32.to_bits());
        assert_eq!(first.pitch.to_bits(), 0.0_f32.to_bits());
        let later = build_input_frame(PathMode::Walk, 1, 1, &[]);
        assert_eq!(later.camera[0], first.camera[0]);
        assert!(later.camera[1] > first.camera[1]);
        let still = build_input_frame(PathMode::Stand, 5, 0, &[]);
        assert_eq!(still.camera[0], first.camera[0]);
        assert_eq!(still.camera[1], first.camera[1]);
        assert_eq!(still.actions, InputActions::NONE);
    }

    #[test]
    fn scripted_actions_send_the_measured_bits_and_edges() {
        assert_eq!(scripted_keys_now(&[], 0), InputActions::NONE);
        let light = ActionStep {
            press: true,
            hold_attack: false,
            secondary: false,
            hold: Duration::from_millis(100),
        };
        assert_eq!(
            scripted_keys_now(&[light], 0),
            InputActions::of(&[InputAction::AttackPressed])
        );
        assert_eq!(scripted_keys_now(&[light], 1), InputActions::NONE);
        let heavy = ActionStep {
            press: true,
            hold_attack: true,
            secondary: false,
            hold: Duration::from_millis(300),
        };
        assert_eq!(
            scripted_keys_now(&[heavy], 0),
            InputActions::of(&[InputAction::AttackPressed, InputAction::AttackHeld])
        );
        assert_eq!(
            scripted_keys_now(&[heavy], 1),
            InputActions::of(&[InputAction::AttackHeld])
        );
        let aim_shot = ActionStep {
            press: true,
            hold_attack: false,
            secondary: true,
            hold: Duration::from_millis(100),
        };
        assert_eq!(
            scripted_keys_now(&[aim_shot], 0),
            InputActions::of(&[InputAction::Block, InputAction::AttackPressed])
        );
        assert_eq!(
            scripted_keys_now(&[aim_shot], 1),
            InputActions::of(&[InputAction::Block])
        );
        let block = ActionStep {
            press: false,
            hold_attack: false,
            secondary: true,
            hold: Duration::from_millis(100),
        };
        assert_eq!(
            scripted_keys_now(&[block], 0),
            InputActions::of(&[InputAction::Block])
        );
        let reload = ActionStep {
            press: false,
            hold_attack: false,
            secondary: false,
            hold: Duration::from_millis(1600),
        };
        assert_eq!(scripted_keys_now(&[reload], 0), InputActions::NONE);
    }

    fn scripted_keys_now(script: &[ActionStep], step: u32) -> InputActions {
        let mut keys = Vec::new();
        scripted_keys(&mut keys, script, step);
        if keys.is_empty() {
            InputActions::NONE
        } else {
            InputActions::of(&keys)
        }
    }

    #[test]
    fn entry_timeout_applies_only_before_entering() {
        assert!(entry_timed_out(Phase::Connected, ENTRY_TIMEOUT));
        assert!(entry_timed_out(Phase::Registered, ENTRY_TIMEOUT));
        assert!(!entry_timed_out(
            Phase::Entered,
            ENTRY_TIMEOUT + Duration::from_secs(100)
        ));
        assert!(!entry_timed_out(
            Phase::Connected,
            Duration::from_millis(19_999)
        ));
    }

    #[test]
    fn chunks_duplicate_reorder_wrap_and_do_not_mix_messages() {
        let payload_a = everfall_wire::typed_record(0x03, b"alpha-body").expect("record A");
        let payload_b = everfall_wire::typed_record(0x03, b"beta-body!").expect("record B");
        let split = |payload: &[u8]| -> Vec<Vec<u8>> {
            let middle = payload.len() / 2;
            vec![payload[..middle].to_vec(), payload[middle..].to_vec()]
        };
        let a = split(&payload_a);
        let b = split(&payload_b);

        let mut assembler = ChunkAssembler::default();
        // A chunk 0, then B chunk 1 (orphan), then A chunk 1 completes A.
        assert!(assembler.feed_chunk(10, 2, &a[0]).is_none());
        assert!(assembler.feed_chunk(21, 2, &b[1]).is_none());
        // Duplicate A chunk 0 must be ignored.
        assert!(assembler.feed_chunk(10, 2, &a[0]).is_none());
        assert_eq!(assembler.feed_chunk(11, 2, &a[1]), Some(payload_a.clone()));
        // B chunk 0 applies the stored orphan B chunk 1.
        assert_eq!(assembler.feed_chunk(20, 2, &b[0]), Some(payload_b.clone()));

        // Chunk 0 of B cannot hijack an incomplete A: B completes, then A completes.
        let mut interleaved = ChunkAssembler::default();
        assert!(interleaved.feed_chunk(30, 2, &a[0]).is_none());
        assert!(interleaved.feed_chunk(40, 2, &b[0]).is_none());
        assert_eq!(
            interleaved.feed_chunk(41, 2, &b[1]),
            Some(payload_b.clone())
        );
        assert_eq!(
            interleaved.feed_chunk(31, 2, &a[1]),
            Some(payload_a.clone())
        );

        // Orphan chunk 1 of B waits until B's chunk 0 arrives.
        let mut orphan = ChunkAssembler::default();
        assert!(orphan.feed_chunk(91, 2, &b[1]).is_none());
        assert_eq!(orphan.feed_chunk(90, 2, &b[0]), Some(payload_b.clone()));

        // Out-of-order chunks across u16 wrap complete the same message.
        let msg = everfall_wire::typed_record(0x03, b"wrap-body").expect("wrap record");
        let parts = split(&msg);
        let mut wrap = ChunkAssembler::default();
        assert!(wrap.feed_chunk(0, 2, &parts[1]).is_none());
        assert_eq!(wrap.feed_chunk(0xffff, 2, &parts[0]), Some(msg));
    }

    #[test]
    fn entry_needs_registration_and_a_complete_ordered_spawn() {
        let body = spawn_body();
        let payload = spawn_payload(&body);
        let (wire_id, spawn) = read_complete_typed(&payload).expect("complete fixture");
        assert_eq!(wire_id, 0x08);
        let registration = registration_body();
        let now = Instant::now();
        let later = now + Duration::from_secs(2);

        // Spawn alone before registration does not enter.
        let mut progress = EntryProgress::new();
        progress.phase = Phase::RegistrationSent;
        progress.observe_message(0x08, spawn, now);
        assert_eq!(progress.phase, Phase::RegistrationSent);
        assert!(progress.entry_time.is_none());
        // Registration confirms; the already complete spawn enters at the confirmation.
        progress.observe_message(0x03, &registration, later);
        assert_eq!(progress.phase, Phase::Entered);
        assert_eq!(progress.entry_time, Some(later));

        // Registration alone does not enter; a random 0x08 is not the spawn.
        let mut other = EntryProgress::new();
        other.phase = Phase::RegistrationSent;
        other.observe_message(0x03, &registration, now);
        assert_eq!(other.phase, Phase::Registered);
        other.observe_message(0x08, b"not a state bundle", later);
        assert_eq!(other.phase, Phase::Registered);
        assert!(other.entry_time.is_none());

        // A valid spawn enters once; a duplicate keeps the first time.
        other.observe_message(0x08, spawn, later);
        assert_eq!(other.phase, Phase::Entered);
        assert_eq!(other.entry_time, Some(later));
        other.observe_message(0x08, spawn, later + Duration::from_secs(5));
        assert_eq!(other.entry_time, Some(later));

        // Wrong record id, truncated, or moved prologue does not enter.
        let mut wrong_id = body.clone();
        let record_at = record_header_offset(&wrong_id);
        wrong_id[record_at] = 2;
        let mut truncated = body.clone();
        truncated.pop();
        let mut moved_prologue = body.clone();
        moved_prologue[0] = 2;
        for bad in [wrong_id, truncated, moved_prologue] {
            let mut p = EntryProgress::new();
            p.phase = Phase::RegistrationSent;
            p.observe_message(0x03, &registration, now);
            p.observe_message(0x08, &bad, later);
            assert_eq!(p.phase, Phase::Registered, "bad spawn entered: {bad:?}");
        }
    }

    #[test]
    fn registration_needs_a_real_successful_0x03() {
        let valid = registration_body();
        assert!(is_successful_registration_answer(&valid));
        let short = valid[..10].to_vec();
        let refused_version = registration_body_with_version("REFUSED");
        let empty_version = registration_body_with_version("");
        for body in [Vec::new(), short, refused_version, empty_version] {
            let mut progress = EntryProgress::new();
            progress.phase = Phase::RegistrationSent;
            progress.observe_message(0x03, &body, Instant::now());
            assert_eq!(
                progress.phase,
                Phase::RegistrationSent,
                "bad 0x03 registered: {body:?}"
            );
            assert!(!matches!(
                progress.phase,
                Phase::Registered | Phase::Entered
            ));
        }
        let mut progress = EntryProgress::new();
        progress.phase = Phase::RegistrationSent;
        progress.observe_message(0x03, &valid, Instant::now());
        assert_eq!(progress.phase, Phase::Registered);
    }
}
