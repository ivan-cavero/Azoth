//! The post-registration ladder: the rungs the server SENDS after `0x3`.
//!
//! Once the client accepts the registration response it needs, in the order the
//! capture itself uses:
//!
//! 1. the heartbeat ping (`0x15d`), which the capture sends first (seq `0x02`) and
//!    then repeats about once a second for the rest of the session;
//! 2. `CalendarConnectedMsg` (`0x40a`, seq `0x04`) once;
//! 3. `CoatlicueTimingConfigurationConnectedMsg` (`0x1be`, seq `0x05`) once;
//! 4. the self-identification record (`0x65c`, seq `0x06`);
//! 5. level info (`0x663`); and
//! 6. the replicated-state bundle (`0x08`).
//!
//! This module turns those rungs into the ordered Carrier datagrams a transport
//! sends, at the pacing the reference uses
//! (`services/world/src/azoth_world/rep.py::maybe_send_post_v3`,
//! `::maybe_pump_replay` and `::maybe_heartbeat`).
//!
//! Every rung is assembled from an Atlas card, never a bare byte vector:
//!
//! * the ping, calendar-connected and coatlicue-timing bodies come from
//!   [`FlowWorldEntryRungPing`], [`FlowWorldEntryRungCalendarConnected`] and
//!   [`FlowWorldEntryRungCoatlicueTiming`];
//! * the self-identification and level-info bodies come from
//!   [`FlowWorldEntryRungSelfIdentification`] and [`FlowWorldEntryRungLevelInfo`],
//!   re-encoded by their generated codecs; and
//! * the state rung is the [`Emission`] the emitter authors from typed
//!   components.
//!
//! ## Why the ping repeats outside the plan
//!
//! The heartbeat is not one rung like the others: it is due before the first of
//! them and then again every [`HEARTBEAT_PERIOD_MS`], for as long as the
//! session lasts, which a finite plan cannot express. So the plan holds the
//! once-each rungs and [`PostV3Ladder::heartbeat`] holds the ping, which is due
//! [`HEARTBEAT_OFFSET_MS`] after the registration answer -- one
//! [`MESSAGE_INTERVAL_MS`] before the plan's first record, so the capture's
//! order (ping, calendar, coatlicue, self-ident) and its spacing both hold.
//!
//! The tick the ping carries is AUTHORED, not replayed: the card names the
//! measured 48-bit counter as `tick_high`/`tick_low`, so
//! [`Heartbeat::payload`] can continue the captured series one second
//! ([`HEARTBEAT_TICK_STEP`] nanoseconds) at a time. The client only echoes it.
//!
//! ## Provenance of the values
//!
//! The BYTES here are the server's: the codecs frame them, the emitter authors
//! its fragments, and no emitted fragment is a replayed run. The VALUES are
//! still the capture's: `from_captured` decodes a captured body into a card and
//! re-encodes it, and the emitter's input bundle is a captured one, because the
//! simulation does not own these values yet. That distinction is the honest state
//! of this rung and is why the constructor is named `from_captured`.

use core::fmt;
use std::sync::Arc;

use everfall_sim::{Decision, PlanarPoint};
use everfall_wire::generated::{
    CodecObjectivesReplicatedStateEntry, CodecObjectivesReplicatedStateGroup,
    CodecObjectivesTrackedObjectives, FlowWorldEntryRungCalendarConnected,
    FlowWorldEntryRungCoatlicueTiming, FlowWorldEntryRungLevelInfo, FlowWorldEntryRungPing,
    FlowWorldEntryRungSelfIdentification, MsgClientAddEntry, MsgGridTrackingUpdatePhasing,
    MsgTimeSynch0x14f,
};
use everfall_wire::{
    Bundle, BundleError, CarrierError, Compression, Datagram, Envelope, FragmentExtent, Item,
    ItemStack, LocalPlayerState, MF_CHUNKS, MF_DATA_CHANNEL, MF_RELIABLE, MOVEMENT_FRAME_OFFSET,
    MessageRecord, POSITION_MAX, POSITION_MIN, SPAWN_BASELINE_EXTENTS, SpawnBaselineState,
    StateComponent, WireError, Writer, chunk_ranges, typed_record,
};

use std::collections::BTreeMap;

use crate::emitter::{Emission, EmitError, emit};
use crate::inventory::{CAPTURED_CHANGE, Inventory, Stored};
use crate::outfit::{Wardrobe, with_our_numbers};
use crate::remote::{RemoteActorError, RemoteActorTemplate, RemoteActorUpdate};

/// When the heartbeat is due after the registration answer: at once.
///
/// The working reference arms its replay pump with `replay_next_at = now` when it
/// answers the V3 (`rep.py`), so the capture's first post-registration record, the
/// `0x15d` ping, leaves in the same burst as the `0x3` and its keepalive. Measured
/// 2026-12-03 (`.azoth/logs/runs/run-20261203-python-raw/`): the client takes that
/// ping, answers it, and leaves `WaitingForActorGameConnection` 165 ms after the
/// `0x3`. The 300 ms delay this replaced came from the reference's
/// `POST_V3_ENABLED` flight, which is switched off (`POST_V3_ENABLED = False`).
pub const HEARTBEAT_OFFSET_MS: u32 = 0;

/// The reference's heartbeat period (`HEARTBEAT_PERIOD_S` = 1.0 s).
pub const HEARTBEAT_PERIOD_MS: u32 = 1000;

/// How far the heartbeat's tick advances per period: one second in nanoseconds
/// (`HEARTBEAT_TICK_STEP`), which is what the captured bodies measure.
pub const HEARTBEAT_TICK_STEP: u64 = 1_000_000_000;

/// The tick is 6 bytes wide on the wire, so only its low 48 bits are carried.
const HEARTBEAT_TICK_MASK: u64 = 0xFFFF_FFFF_FFFF;

/// The reference's spacing between two rungs (`REPLAY_INTERVAL_S` = 0.03 s).
pub const MESSAGE_INTERVAL_MS: u32 = 30;

/// The reference's spacing between two chunks of one message
/// (`REPLAY_CHUNK_GAP_MS` = 4 ms): the client's Carrier queue truncates a burst.
pub const CHUNK_GAP_MS: u32 = 4;

/// The largest record payload the reference sends as one record before it
/// chunks (`REPLAY_SINGLE_LIMIT` = 256): an oversized single record is
/// acknowledged and then never delivered upward.
pub const SINGLE_RECORD_LIMIT: usize = 256;

/// The replication counter the state stream starts at.
///
/// The client's unreliable-replication gate accepts a bundle only when its
/// counter is strictly greater than `port+0x78`, and the replay pushes that
/// high-water past the capture's own counters (1..53). Measured in the reference
/// (`rep.py`, `STATE_STREAM_SEQ_FLOOR`): a stream starting below the high-water
/// spends its first sends being discarded, which looks like a silent no-op. 0x80
/// is one past every captured counter, so the plan's state rung and the stream
/// that follows it both pass the gate.
pub const STATE_STREAM_SEQ_FLOOR: u64 = 0x80;

/// How often the local player's own `0x08` bundle is re-sent.
///
/// The reference's `STATE_STREAM_PLAYER_PERIOD_S` (0.25 s). It is faster than the
/// rest of the world state for a measured reason: record 1 is what refreshes the
/// ALC local client's "last response" stamp, which is the HUD's red cable, and
/// that stamp turns amber at about 2 s.
pub const STATE_STREAM_PERIOD_MS: u32 = 250;

/// Number of record-1 state bundle variants, in the reference's stream order:
/// `0x98`, `0x9a`, `0x9c`, `0x9e`.
pub const STATE_BUNDLE_VARIANT_COUNT: usize = 4;

/// The variant the one-shot plan rung carries: the last captured bundle,
/// `0x9e`, as the reference sends it on entry. Only the periodic stream rotates.
const PLAN_STATE_VARIANT: usize = STATE_BUNDLE_VARIANT_COUNT - 1;

/// One Carrier record of a periodic state send: its payload and, when the
/// payload is over the single-record limit, its chunk position.
pub type StateChunk = (Vec<u8>, Option<Chunk>);

/// The flag byte of a reliable single-record datagram: `MF_RELIABLE | MF_DATA_CHANNEL`.
const RELIABLE_DATA_CHANNEL: u8 = MF_RELIABLE | MF_DATA_CHANNEL;

/// The flag byte of a reliable chunked datagram, the reference's `0x25`.
const RELIABLE_CHUNKS_DATA_CHANNEL: u8 = MF_RELIABLE | MF_CHUNKS | MF_DATA_CHANNEL;

/// `ReceivePlayerSpawnPointMsg`, wire `0x651`.
///
/// A body-less signal, so there is no Atlas card to encode it through: the
/// record is `00 01` then the prefix varint of 1617, i.e. `00 01 91 19`. That
/// is exactly the four bytes `0x7_T0x651_R.bin` in the committed corpus holds,
/// and the name is the client's own - the registration hook resolves
/// `typeIndex[1617]` to `ReceivePlayerSpawnPointMsg@ClientViewListenerTrait@Javelin`.
/// It sits between the self-identification and the level info in the capture
/// (`research/findings/2026-10-25-first-typed-exchange.md`, "The first typed exchange, measured").
const SPAWN_POINT_WIRE_ID: u32 = 0x651;

/// The spawn baseline bundle body length from the committed `wire_id: 8` fixture.
const SPAWN_BASELINE_BODY_LEN: usize = 46_404;

/// The encoded spawn baseline length: the `00 01 08` marker plus the body.
const SPAWN_BASELINE_LEN: usize = 3 + SPAWN_BASELINE_BODY_LEN;

/// Measured `local_player_uuid` offset in the encoded spawn baseline.
///
/// `research/derived/spawn-fragments.json`: fragment 17 payload offset 33,
/// wire-bodies body offset 11,794, plus the `00 01 08` marker.
const SPAWN_PLAYER_UUID_OFFSET: usize = 3 + 11_794;

/// Measured `actor_id` offset in the encoded spawn baseline.
///
/// `research/derived/spawn-fragments.json`: fragment 23 payload offset 22,
/// wire-bodies body offset 29,742, plus the `00 01 08` marker.
const SPAWN_ACTOR_ID_OFFSET: usize = 3 + 29_742;

/// Length of one GUID identity field in the spawn baseline.
const SPAWN_IDENTITY_LEN: usize = 16;

/// Bytes before the record payload in an encoded state bundle: the 3-byte
/// `00 01 08` marker plus the 11-byte prologue (head, replication counter, tail,
/// payload length) measured on the committed spawn baseline.
const SPAWN_RECORD_PAYLOAD_OFFSET: usize = 14;

/// Measured accessor-frame `position_x` offset in the spawn record payload:
/// fragment 36 (`ALCReplicatedState`, key 16, type 11), payload offset 20, plus
/// record header/prologue offsets. See `research/derived/spawn-fragments.json`
/// and `research/findings/2026-10-26-spawn-fragments-named.md` ("`position_x` BE f32 at 38,332").
const SPAWN_POSITION_X_OFFSET: usize = SPAWN_RECORD_PAYLOAD_OFFSET + 38_332;

/// `position_y` is the next big-endian f32 after `position_x`.
const SPAWN_POSITION_Y_OFFSET: usize = SPAWN_POSITION_X_OFFSET + 4;

/// The first `sequence_counter` instance of `0x18a6` in the capture.
const FIRST_GRID_TRACKING_COUNTER: u8 = 1;

/// Which rung of the post-registration ladder a planned record belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rung {
    /// `CalendarConnectedMsg`, wire `0x40a`.
    CalendarConnected,
    /// `CoatlicueTimingConfigurationConnectedMsg`, wire `0x1be`.
    CoatlicueTiming,
    /// `PlayerManagerSelfIdentificationMsg`, wire `0x65c`.
    SelfIdentification,
    /// `ReceivePlayerSpawnPointMsg`, wire `0x651`.
    ///
    /// A signal with no body: the record is the typed header and nothing else,
    /// so this rung is framed directly from its wire id instead of through a
    /// card. See `spawn_point` below.
    SpawnPoint,
    /// `ClientAddEntryMsg`, wire `0xa4`: the actor GUID registration.
    ClientAddEntry,
    /// `TimeSynchMsg`, wire `0x14f`.
    TimeSynch,
    /// `GridTrackingComponentClientFacet_UpdatePhasing`, wire `0x18a6`.
    GridTracking,
    /// `LevelInfoChangedMsg`, wire `0x663`.
    LevelInfo,
    /// The initial type-`0x08` spawn baseline bundle, sealed with the player's
    /// character UUID and actor GUID.
    Spawn,
    /// The small type-`0x08` replicated-state bundle the emitter authors.
    State,
}

impl Rung {
    /// The wire id of the record this rung carries.
    #[must_use]
    pub const fn wire_id(self) -> u32 {
        match self {
            Self::CalendarConnected => 0x40a,
            Self::CoatlicueTiming => 0x1be,
            Self::SelfIdentification => 0x65c,
            Self::SpawnPoint => SPAWN_POINT_WIRE_ID,
            Self::ClientAddEntry => 0xa4,
            Self::TimeSynch => 0x14f,
            Self::GridTracking => 0x18a6,
            Self::LevelInfo => FlowWorldEntryRungLevelInfo::WIRE_ID,
            Self::Spawn | Self::State => 0x08,
        }
    }
}

/// The captured bodies one ladder is assembled from.
///
/// Grouped in a struct because the ladder is now six bodies and a positional
/// signature of that width says nothing about which is which. Every body is the
/// committed corpus record; [`PostV3Ladder::from_captured`] decodes it into its
/// card and re-encodes it, so the bytes on the wire are the server's.
#[derive(Debug, Clone, Copy)]
pub struct CapturedRungs<'a> {
    /// The `0x15d` ping (`0x2_T0x15d_R.bin`).
    pub ping: &'a [u8],
    /// The `0x40a` calendar-connected record (`0x4_T0x40a_R.bin`).
    pub calendar_connected: &'a [u8],
    /// The `0x1be` coatlicue-timing record (`0x5_T0x1be_R.bin`).
    pub coatlicue_timing: &'a [u8],
    /// The `0x65c` self-identification body (`0x6_T0x65c_R.bin`).
    pub self_identification: &'a [u8],
    /// The `0xa4` client-add-entry body (`0x8_T0xa4_R.bin`).
    pub client_add_entry: &'a [u8],
    /// The `0x14f` time-synch body (`0x27_T0x14f_R.bin`).
    pub time_synch: &'a [u8],
    /// The `0x18a6` grid-tracking-update-phasing body (`0x38_T0x18a6_R.bin`).
    pub grid_tracking: &'a [u8],
    /// The `0x663` level-info body (`0x10_T0x663_R.bin`).
    pub level_info: &'a [u8],
    /// The full `0x08` spawn baseline, `00 01 08` marker included
    /// (`corpus:0x2a_T0x8_R.bin`).
    pub spawn_baseline: &'a [u8],
    /// The four record-1 `0x08` state bundle bodies in stream order:
    /// `0x98_T0x8_R.bin`, `0x9a_T0x8_R.bin`, `0x9c_T0x8_R.bin`, `0x9e_T0x8_R.bin`.
    pub state_bundles: [&'a [u8]; STATE_BUNDLE_VARIANT_COUNT],
    /// The session actor GUID in wire order, the 16 bytes `0xa4` carries.
    pub actor_guid: [u8; 16],
}

/// The repeating `0x15d` ping: the rung that is due before the plan and then
/// once a second, which is why it is not one of the plan's records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heartbeat {
    card: FlowWorldEntryRungPing,
    offset_ms: u32,
    period_ms: u32,
}

impl Heartbeat {
    /// Milliseconds after the registration answer the first ping is due.
    #[must_use]
    pub const fn first_offset_ms(&self) -> u32 {
        self.offset_ms
    }

    /// Milliseconds between two pings.
    #[must_use]
    pub const fn period_ms(&self) -> u32 {
        self.period_ms
    }

    /// The captured tick: the 48-bit big-endian nanosecond counter the ping held,
    /// rejoined from the card's `tick_high` and `tick_low`.
    #[must_use]
    pub const fn tick(&self) -> u64 {
        (self.card.tick_high as u64) << 32 | self.card.tick_low as u64
    }

    /// The 8-byte body for `tick`, re-encoded through the card.
    ///
    /// The tick is masked to the 6 bytes the wire carries, so continuing the
    /// series cannot silently widen the field.
    ///
    /// # Errors
    /// Returns [`LadderError`] when the card refuses to encode.
    pub fn payload(&self, tick: u64) -> Result<Vec<u8>, LadderError> {
        let tick = tick & HEARTBEAT_TICK_MASK;
        let card = FlowWorldEntryRungPing {
            unresolved_prefix: self.card.unresolved_prefix.clone(),
            tick_high: (tick >> 32) as u16,
            tick_low: (tick & 0xFFFF_FFFF) as u32,
        };
        let mut body = Vec::new();
        card.encode(&mut body)?;
        Ok(body)
    }
}

/// One chunk of a chunked rung: its index and the record's declared count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chunk {
    index: usize,
    count: usize,
}

impl Chunk {
    /// The zero-based index of this chunk.
    #[must_use]
    pub const fn index(self) -> usize {
        self.index
    }

    /// How many chunks the record declares in total.
    #[must_use]
    pub const fn count(self) -> usize {
        self.count
    }
}

/// One Carrier record the ladder plans to send: a rung, when it is due, the
/// record payload, and its chunk position when it is chunked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedRecord {
    rung: Rung,
    offset_ms: u32,
    payload: Vec<u8>,
    chunk: Option<Chunk>,
}

impl PlannedRecord {
    /// The rung this record belongs to.
    #[must_use]
    pub const fn rung(&self) -> Rung {
        self.rung
    }

    /// Milliseconds after the V3 answer this record becomes due.
    #[must_use]
    pub const fn offset_ms(&self) -> u32 {
        self.offset_ms
    }

    /// The Carrier record payload.
    #[must_use]
    pub fn payload(&self) -> &[u8] {
        &self.payload
    }

    /// The chunk position, or `None` for a single-record rung.
    #[must_use]
    pub const fn chunk(&self) -> Option<Chunk> {
        self.chunk
    }
}

/// The ordered post-registration rungs, paced from the V3 answer.
#[derive(Debug, Clone, PartialEq)]
pub struct PostV3Ladder {
    heartbeat: Heartbeat,
    plan: Vec<PlannedRecord>,
    /// The decoded `0x663` card, kept so a session can replace only its dedup key.
    level_info: FlowWorldEntryRungLevelInfo,
    /// The four typed local-player bundles in stream order (`0x98`, `0x9a`,
    /// `0x9c`, `0x9e`), kept so the stream can rotate and re-emit each with a
    /// fresh replication counter instead of only sending one once as a rung.
    state: Option<[Bundle<LocalPlayerState>; STATE_BUNDLE_VARIANT_COUNT]>,
    /// The next counter the stream will hand a bundle.
    next_state_seq: u64,
    /// Index of the variant the next periodic burst uses; starts at `0x98`.
    next_state_variant: usize,
    /// The decoded spawn baseline, re-encoded with the sealed identity before
    /// any spawn record is sent.
    spawn: Option<Bundle<SpawnBaselineState>>,
    /// Whether the spawn baseline has been sealed with a real character UUID and
    /// actor GUID; an unsealed spawn is never sent.
    spawn_sealed: bool,
    /// What each character wears and carries.
    wardrobe: Arc<Wardrobe>,
    /// The session actor GUID `0xa4` names, used as the no-journal fallback
    /// when sealing the spawn.
    actor_guid: [u8; 16],
    /// The decoded `0xa4` card, kept so a generated actor can update both copies.
    client_add_entry: MsgClientAddEntry,
    /// The decoded `0x18a6` card, kept so a generated actor can update its word.
    grid_tracking: MsgGridTrackingUpdatePhasing,
    /// The world time `TimeSynchMsg` gives this client, which starts its clock.
    world_time_ns: u64,
    /// Optional remote-actor record template; absent in unit ladders that do
    /// not load the fixture.
    remote_actor: Option<RemoteActorTemplate>,
}

impl PostV3Ladder {
    /// Build the ladder from the captured corpus bodies, through the cards.
    ///
    /// The message bodies are the committed corpus records; they are decoded
    /// into their generated cards and re-encoded, so the emitted bytes are the
    /// server's framing, not a copied record. Each of the four record-1 state
    /// bundles is decoded under the same measured extents and re-emitted by
    /// [`emit`], so a body byte is a typed component, not a replay.
    ///
    /// # Errors
    /// Returns [`LadderError`] when a captured body does not match its card, when
    /// any state variant's bundle does not decode under the extents, or when the
    /// emitter refuses the decision.
    pub fn from_captured(
        rungs: &CapturedRungs<'_>,
        state_extents: &[(u64, u64, usize)],
        decision: &Decision,
    ) -> Result<Self, LadderError> {
        let heartbeat = FlowWorldEntryRungPing::decode(rungs.ping)?;
        let calendar_connected =
            FlowWorldEntryRungCalendarConnected::decode(rungs.calendar_connected)?;
        let coatlicue_timing = FlowWorldEntryRungCoatlicueTiming::decode(rungs.coatlicue_timing)?;
        let self_identification =
            FlowWorldEntryRungSelfIdentification::decode(rungs.self_identification)?;
        // Validate the captured rung even when the session supplies a different actor.
        MsgClientAddEntry::decode(rungs.client_add_entry)?;
        let client_add_entry = MsgClientAddEntry::decode(&rungs.actor_guid)?;
        let time_synch = MsgTimeSynch0x14f::decode(rungs.time_synch)?;
        let mut grid_tracking = MsgGridTrackingUpdatePhasing::decode(rungs.grid_tracking)?;
        grid_tracking.local_actor_id_word0 = actor_word0(rungs.actor_guid);
        // The first 0x18a6 of a session opens the measured 1..4 series; the
        // committed 0x38 fixture is its second instance, so only this counter moves.
        grid_tracking.sequence_counter = FIRST_GRID_TRACKING_COUNTER;
        let level_info = FlowWorldEntryRungLevelInfo::decode(rungs.level_info)?;
        let spawn_baseline =
            Bundle::<SpawnBaselineState>::decode(rungs.spawn_baseline, &SPAWN_BASELINE_EXTENTS)?;
        let extents: Vec<FragmentExtent> = state_extents
            .iter()
            .map(|&(key, type_index, payload_len)| FragmentExtent {
                key,
                type_index,
                payload_len,
            })
            .collect();
        let mut states = Vec::with_capacity(STATE_BUNDLE_VARIANT_COUNT);
        for (index, body) in rungs.state_bundles.iter().enumerate() {
            let bundle = Bundle::<LocalPlayerState>::decode(body, &extents)
                .map_err(|source| LadderError::StateBundle { index, source })?;
            let emission = emit(bundle, decision)?;
            states.push(emission.state().clone());
        }
        let states: [Bundle<LocalPlayerState>; STATE_BUNDLE_VARIANT_COUNT] = states
            .try_into()
            .map_err(
                |states: Vec<Bundle<LocalPlayerState>>| LadderError::StateBundleCount {
                    found: states.len(),
                },
            )?;
        Self::from_states(
            &heartbeat,
            &calendar_connected,
            &coatlicue_timing,
            &self_identification,
            &client_add_entry,
            &time_synch,
            &grid_tracking,
            &level_info,
            spawn_baseline,
            rungs.actor_guid,
            states,
        )
    }

    /// Build the ladder from already-decoded card values and one emission.
    ///
    /// The four stream variants are all the supplied emission, so a call site
    /// that holds one bundle keeps working; [`Self::from_captured`] passes the
    /// four distinct captured variants through `from_states`.
    ///
    /// # Errors
    /// Returns [`LadderError`] when a card refuses to encode or the spawn
    /// baseline does not have the measured shape.
    #[expect(
        clippy::too_many_arguments,
        reason = "one argument per ladder rung body"
    )]
    pub fn from_emission(
        heartbeat: &FlowWorldEntryRungPing,
        calendar_connected: &FlowWorldEntryRungCalendarConnected,
        coatlicue_timing: &FlowWorldEntryRungCoatlicueTiming,
        self_identification: &FlowWorldEntryRungSelfIdentification,
        client_add_entry: &MsgClientAddEntry,
        time_synch: &MsgTimeSynch0x14f,
        grid_tracking: &MsgGridTrackingUpdatePhasing,
        level_info: &FlowWorldEntryRungLevelInfo,
        spawn_baseline: Bundle<SpawnBaselineState>,
        actor_guid: [u8; 16],
        state: &Emission,
    ) -> Result<Self, LadderError> {
        Self::from_states(
            heartbeat,
            calendar_connected,
            coatlicue_timing,
            self_identification,
            client_add_entry,
            time_synch,
            grid_tracking,
            level_info,
            spawn_baseline,
            actor_guid,
            std::array::from_fn(|_| state.state().clone()),
        )
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "one argument per ladder rung body"
    )]
    fn from_states(
        heartbeat: &FlowWorldEntryRungPing,
        calendar_connected: &FlowWorldEntryRungCalendarConnected,
        coatlicue_timing: &FlowWorldEntryRungCoatlicueTiming,
        self_identification: &FlowWorldEntryRungSelfIdentification,
        client_add_entry: &MsgClientAddEntry,
        time_synch: &MsgTimeSynch0x14f,
        grid_tracking: &MsgGridTrackingUpdatePhasing,
        level_info: &FlowWorldEntryRungLevelInfo,
        spawn_baseline: Bundle<SpawnBaselineState>,
        actor_guid: [u8; 16],
        states: [Bundle<LocalPlayerState>; STATE_BUNDLE_VARIANT_COUNT],
    ) -> Result<Self, LadderError> {
        let mut body = Vec::new();
        calendar_connected.encode(&mut body)?;
        let calendar = framed(FlowWorldEntryRungCalendarConnected::WIRE_ID, &body)?;

        let mut body = Vec::new();
        coatlicue_timing.encode(&mut body)?;
        let coatlicue = framed(FlowWorldEntryRungCoatlicueTiming::WIRE_ID, &body)?;

        let mut body = Vec::new();
        self_identification.encode(&mut body)?;
        let self_ident = framed(FlowWorldEntryRungSelfIdentification::WIRE_ID, &body)?;

        let spawn_point = framed(SPAWN_POINT_WIRE_ID, &[])?;

        let mut body = Vec::new();
        client_add_entry.encode(&mut body)?;
        let client_add = framed(MsgClientAddEntry::WIRE_ID, &body)?;

        let world_time_ns = time_synch.world_time_ns;
        let mut body = Vec::new();
        time_synch.encode(&mut body)?;
        let time_synch = framed(MsgTimeSynch0x14f::WIRE_ID, &body)?;

        let grid_tracking_card = grid_tracking.clone();
        let mut body = Vec::new();
        grid_tracking.encode(&mut body)?;
        let grid_tracking = framed(MsgGridTrackingUpdatePhasing::WIRE_ID, &body)?;

        let mut body = Vec::new();
        level_info.encode(&mut body)?;
        let level_info_payload = framed(FlowWorldEntryRungLevelInfo::WIRE_ID, &body)?;

        let spawn_inner = spawn_baseline.encode()?;
        if spawn_inner.len() != SPAWN_BASELINE_LEN {
            return Err(LadderError::SpawnIdentity {
                field: "spawn_baseline_len",
            });
        }
        let spawn_payload = bundle_record_payload_from_inner(&spawn_inner)?;

        // The one-shot rung carries the 0x9e variant EXACTLY as captured,
        // counter included: it is the first state the client sees and the
        // reference sends it that way. Only the periodic stream below rotates
        // and re-counters the four variants.
        let state_payload = state_record_payload(&states[PLAN_STATE_VARIANT])?;

        Ok(Self {
            heartbeat: Heartbeat {
                card: heartbeat.clone(),
                offset_ms: HEARTBEAT_OFFSET_MS,
                period_ms: HEARTBEAT_PERIOD_MS,
            },
            plan: plan_rungs([
                (Rung::CalendarConnected, calendar),
                (Rung::CoatlicueTiming, coatlicue),
                (Rung::SelfIdentification, self_ident),
                (Rung::SpawnPoint, spawn_point),
                (Rung::ClientAddEntry, client_add.clone()),
                (Rung::TimeSynch, time_synch),
                (Rung::GridTracking, grid_tracking),
                (Rung::ClientAddEntry, client_add),
                (Rung::LevelInfo, level_info_payload),
                (Rung::Spawn, spawn_payload),
                (Rung::State, state_payload),
            ]),
            level_info: level_info.clone(),
            state: Some(states),
            next_state_seq: STATE_STREAM_SEQ_FLOOR,
            next_state_variant: 0,
            spawn: Some(spawn_baseline),
            spawn_sealed: false,
            wardrobe: Arc::default(),
            actor_guid,
            client_add_entry: client_add_entry.clone(),
            grid_tracking: grid_tracking_card,
            world_time_ns,
            remote_actor: None,
        })
    }

    /// Replace the `0x663` dedup key for this session.
    ///
    /// The client caches `level_context_key` in its message port (build 30fe6461,
    /// `GameMessagePort+0x198`) and `GameMessagePort::Reset` does not clear it, so
    /// a re-entering client ignores a `0x663` whose key equals the cached one. The
    /// server therefore authors a fresh key per session; only that field changes,
    /// while the level name, path, bounds and rung position stay as captured.
    ///
    /// # Errors
    /// Returns [`LadderError`] when the card refuses to encode or the plan has no
    /// `LevelInfo` rung.
    pub fn set_level_context_key(&mut self, key: u64) -> Result<(), LadderError> {
        if self.level_info.level_context_key == key {
            return Ok(());
        }
        let mut updated = self.level_info.clone();
        updated.level_context_key = key;
        let mut body = Vec::new();
        updated.encode(&mut body)?;
        let payload = framed(FlowWorldEntryRungLevelInfo::WIRE_ID, &body)?;
        let record = self
            .plan
            .iter_mut()
            .find(|record| record.rung == Rung::LevelInfo)
            .ok_or(LadderError::MissingRung {
                rung: Rung::LevelInfo,
            })?;
        record.payload = payload;
        self.level_info = updated;
        Ok(())
    }

    /// The `level_context_key` this ladder currently carries in `0x663`.
    #[must_use]
    pub const fn level_context_key(&self) -> u64 {
        self.level_info.level_context_key
    }

    /// Plan every rung again, with this spawn record. Only before the first one is sent.
    fn replace_spawn(&mut self, spawn: &[u8]) {
        let mut rungs: Vec<(Rung, Vec<u8>)> = Vec::new();
        for record in &self.plan {
            match (record.chunk, rungs.last_mut()) {
                (Some(chunk), Some((_, payload))) if chunk.index > 0 => {
                    payload.extend_from_slice(&record.payload);
                }
                _ => rungs.push((record.rung, record.payload.clone())),
            }
        }
        for (rung, payload) in &mut rungs {
            if *rung == Rung::Spawn {
                payload.clear();
                payload.extend_from_slice(spawn);
            }
        }
        self.plan = plan_rungs(rungs);
    }

    /// What the captured player wears, under our client's item numbers.
    ///
    /// # Errors
    /// Returns [`LadderError`] when the spawn baseline has no measured paperdoll.
    pub fn captured_outfit(&self) -> Result<Vec<ItemStack>, LadderError> {
        let spawn = self.spawn.as_ref().ok_or(LadderError::SpawnIdentity {
            field: "spawn_baseline",
        })?;
        Ok(with_our_numbers(spawn.worn()?))
    }

    /// What the captured player carries in the backpack.
    ///
    /// # Errors
    /// Returns [`LadderError`] when the spawn baseline has no measured backpack.
    pub fn captured_backpack(&self) -> Result<Vec<Item>, LadderError> {
        let spawn = self.spawn.as_ref().ok_or(LadderError::SpawnIdentity {
            field: "spawn_baseline",
        })?;
        Ok(spawn.backpack()?)
    }

    /// Dress the characters that enter from now on out of this wardrobe.
    pub fn set_wardrobe(&mut self, wardrobe: Arc<Wardrobe>) {
        self.wardrobe = wardrobe;
    }

    /// This character's live worn items and backpack: the wardrobe's own, or,
    /// when it has none for this character, the captured spawn ones.
    ///
    /// A captured item's fits is its own slot only (worn) or none (backpack):
    /// without a wardrobe there is no item table to ask which other slots it
    /// could equip into, so an equip/unequip of a captured item can still move
    /// it to and from its own slot, but not swap it into another one. A
    /// character with no wardrobe entry is unchanged otherwise: its spawn body
    /// still goes out byte-for-byte.
    ///
    /// # Errors
    /// Returns a `LadderError` when the spawn baseline has no measured paperdoll
    /// or backpack.
    pub fn live_inventory(&self, character_id: [u8; 16]) -> Result<Inventory, LadderError> {
        if let Some(inventory) = self.wardrobe.inventory(character_id) {
            return Ok(inventory.clone());
        }
        let worn = self
            .captured_outfit()?
            .into_iter()
            .map(|stack| {
                (
                    stack.slot,
                    Stored {
                        fits: vec![stack.slot],
                        takes_shield: false,
                        weapon_kind: crate::weapon::WeaponKind::Unarmed,
                        weight_tenths: 0,
                        item: stack.item,
                    },
                )
            })
            .collect::<BTreeMap<_, _>>();
        let backpack = self
            .captured_backpack()?
            .into_iter()
            .enumerate()
            .map(|(index, item)| {
                let place = item.place.unwrap_or(index as u16);
                (
                    place,
                    Stored {
                        fits: Vec::new(),
                        takes_shield: false,
                        weapon_kind: crate::weapon::WeaponKind::Unarmed,
                        weight_tenths: 0,
                        item,
                    },
                )
            })
            .collect::<BTreeMap<_, _>>();
        Ok(Inventory::new(worn, backpack, CAPTURED_CHANGE))
    }

    /// Seal the spawn baseline with the session's character UUID and actor GUID.
    ///
    /// The player UUID is the V3 request's `character_id` in RFC 1014 bytes;
    /// the actor id is the session GUID `0xa4` carries. The character also gets
    /// its outfit here, so the spawn record may change its length.
    ///
    /// # Errors
    /// Returns [`LadderError::SpawnIdentity`] when either identity is all
    /// zeros, a typed fragment is missing, or the re-encoded baseline does not
    /// place the two identities at the measured offsets; returns
    /// [`LadderError::Bundle`] or [`LadderError::Card`] when encoding fails.
    pub fn seal_spawn_identity(
        &mut self,
        character_id: [u8; 16],
        actor_guid: [u8; 16],
    ) -> Result<(), LadderError> {
        if character_id == [0_u8; 16] {
            return Err(LadderError::SpawnIdentity {
                field: "local_player_uuid",
            });
        }
        if actor_guid == [0_u8; 16] {
            return Err(LadderError::SpawnIdentity { field: "actor_id" });
        }
        let Some(source) = self.spawn.as_ref() else {
            return Err(LadderError::SpawnIdentity {
                field: "spawn_baseline",
            });
        };
        let mut sealed = source.clone();
        let mut found_player = false;
        let mut found_gde = false;
        for component in sealed.components_mut() {
            if let Some(player) = component.player_mut() {
                player.set_local_player_uuid(character_id);
                found_player = true;
            }
            if let Some(gde) = component.gde_metadata_mut() {
                gde.set_actor_id(actor_guid);
                found_gde = true;
            }
        }
        if !found_player || !found_gde {
            return Err(LadderError::SpawnIdentity {
                field: "identity_fragments",
            });
        }
        let inner = sealed.encode()?;
        validate_spawn_identity(&inner, character_id, actor_guid)?;
        let inner = match self.wardrobe.inventory(character_id) {
            Some(inventory) => {
                let mut dressed = sealed.clone();
                dressed.set_worn(&inventory.worn_items())?;
                dressed.set_backpack(&inventory.backpack_items())?;
                dressed.encode()?
            }
            None => inner,
        };
        let payload = bundle_record_payload_from_inner(&inner)?;
        self.replace_spawn(&payload);
        self.spawn = Some(sealed);
        self.spawn_sealed = true;
        Ok(())
    }

    /// Re-target an unsealed ladder to another actor GUID, updating the two `0xa4`
    /// bodies and the `0x18a6` actor word; the spawn baseline re-seals with this
    /// ladder's actor when V3 arrives. Every other field stays identical.
    ///
    /// # Errors
    /// Returns a card or framing error if either actor rung cannot re-encode.
    pub fn with_actor_guid(&self, actor_guid: [u8; 16]) -> Result<Self, LadderError> {
        let mut next = self.clone();
        next.actor_guid = actor_guid;
        next.client_add_entry.actor_id = actor_guid;
        next.grid_tracking.local_actor_id_word0 = actor_word0(actor_guid);
        let mut body = Vec::new();
        next.client_add_entry.encode(&mut body)?;
        let add_payload = framed(MsgClientAddEntry::WIRE_ID, &body)?;
        let mut body = Vec::new();
        next.grid_tracking.encode(&mut body)?;
        let grid_payload = framed(MsgGridTrackingUpdatePhasing::WIRE_ID, &body)?;
        for record in &mut next.plan {
            match record.rung {
                Rung::ClientAddEntry => record.payload.clone_from(&add_payload),
                Rung::GridTracking => record.payload.clone_from(&grid_payload),
                _ => {}
            }
        }
        Ok(next)
    }

    /// The actor GUID this ladder encoded into `0xa4`, also the no-journal
    /// fallback for the spawn baseline.
    #[must_use]
    pub const fn actor_guid(&self) -> [u8; 16] {
        self.actor_guid
    }

    /// Whether the spawn baseline has been sealed with a real character UUID.
    #[must_use]
    pub const fn spawn_sealed(&self) -> bool {
        self.spawn_sealed
    }

    /// The captured spawn position converted from the accessor frame to wire.
    ///
    /// Reads the big-endian f32 pair from the loaded (or sealed) spawn baseline
    /// at the measured record-payload offsets 38,332/38,336 (encoded baseline
    /// offsets 38,346/38,350 after the 3-byte `00 01 08` marker and 11-byte
    /// prologue). The captured accessor value `(9343.6416, 2786.7327)` becomes
    /// wire `(9341.4414, 2790.1104)` by adding `MOVEMENT_FRAME_OFFSET`, the
    /// same accessor-to-wire conversion as Python `rep.py:3447-3459`. Sealing
    /// the identity rewrites only the player UUID and actor GUID, so the read
    /// position does not move.
    ///
    /// Both the accessor-frame pair read from the baseline and the converted
    /// wire-frame pair must be finite and inside the measured plausible window
    /// (`POSITION_MIN..=POSITION_MAX`). Returns `None` when the baseline cannot
    /// be encoded, its length moved, or either pair fails that validation;
    /// nothing is guessed.
    #[must_use]
    pub fn spawn_position_wire(&self) -> Option<PlanarPoint> {
        let spawn = self.spawn.as_ref()?;
        let inner = spawn.encode().ok()?;
        if inner.len() != SPAWN_BASELINE_LEN {
            return None;
        }
        let x = read_be_f32(&inner, SPAWN_POSITION_X_OFFSET)?;
        let y = read_be_f32(&inner, SPAWN_POSITION_Y_OFFSET)?;
        if !plausible_spawn_coordinate(x) || !plausible_spawn_coordinate(y) {
            return None;
        }
        let wire_x = x + MOVEMENT_FRAME_OFFSET.0;
        let wire_y = y + MOVEMENT_FRAME_OFFSET.1;
        if !plausible_spawn_coordinate(wire_x) || !plausible_spawn_coordinate(wire_y) {
            return None;
        }
        Some(PlanarPoint::new(wire_x, wire_y))
    }

    /// Replace the journal selection in all four stream variants for subsequent
    /// periodic bursts. Already framed chunks and the entry ladder stay immutable.
    ///
    /// # Errors
    /// Fails if the trial has no player objectives in any variant or the
    /// selection exceeds eight IDs.
    pub fn set_tracked_objectives(&mut self, ids: Vec<u64>) -> Result<(), LadderError> {
        let mut ids = ids;
        if ids.len() > everfall_sim::TRACKED_LIMIT {
            return Err(WireError::OutOfRange {
                field: "objective_ids",
                max: everfall_sim::TRACKED_LIMIT as u64,
                value: ids.len() as u64,
            }
            .into());
        }
        let states = self.state.as_mut().ok_or(EmitError::MissingObjectives)?;
        if states.iter().any(|bundle| {
            bundle
                .components()
                .find_map(LocalPlayerState::objectives)
                .is_none()
        }) {
            return Err(EmitError::MissingObjectives.into());
        }
        let last = states.len().saturating_sub(1);
        for (index, bundle) in states.iter_mut().enumerate() {
            let bundle_ids = if index == last {
                std::mem::take(&mut ids)
            } else {
                ids.clone()
            };
            replace_tracked_objectives(bundle, bundle_ids)?;
        }
        Ok(())
    }

    /// The world time this client's clock starts at when it receives `TimeSynchMsg`.
    #[must_use]
    pub const fn world_time_ns(&self) -> u64 {
        self.world_time_ns
    }

    /// Install the remote-actor record template used by [`Self::remote_actor_chunks`].
    pub fn set_remote_actor_template(&mut self, template: RemoteActorTemplate) {
        self.remote_actor = Some(template);
    }

    /// The chunked records of one remote-actor state send.
    ///
    /// Uses the same session replication counter as the local-player stream so
    /// the client's monotonic high-water stays shared across all state bundles.
    ///
    /// # Errors
    /// Returns an error when no template is installed, the template refuses the
    /// position, or the bundle cannot be framed.
    pub fn remote_actor_chunks(
        &mut self,
        update: &RemoteActorUpdate,
    ) -> Result<Vec<StateChunk>, LadderError> {
        let template = self
            .remote_actor
            .as_ref()
            .ok_or(LadderError::RemoteActor(RemoteActorError::MissingMovement))?;
        let seq = self.next_state_seq;
        self.next_state_seq = self.next_state_seq.wrapping_add(1);
        let bundle = template
            .render(update, seq)
            .map_err(LadderError::RemoteActor)?;
        let payload = state_record_payload(&bundle)?;
        Ok(chunk_state_record(payload))
    }

    /// The chunked records of one owner inventory-change send: a record-1
    /// bundle carrying only the paperdoll and backpack, in full, at `change`.
    ///
    /// Uses the same session replication counter as the local-player stream, for
    /// the same reason `remote_actor_chunks` does: the client's monotonic
    /// high-water stays shared across every state bundle this session sends.
    /// The captured spawn baseline's own paperdoll and backpack fragments
    /// supply the sheathe, attachment and active maps and the weight limit; no
    /// weapon-in-hand state is tracked to source them from instead.
    ///
    /// The client also stops drawing the actors in `stopped_interests`.
    ///
    /// # Errors
    /// Returns a `LadderError` when the spawn baseline has no measured paperdoll
    /// or backpack, or the bundle refuses to encode.
    pub fn inventory_change_chunks(
        &mut self,
        worn: &[ItemStack],
        backpack: &[Item],
        change: u64,
        stopped_interests: Vec<u16>,
    ) -> Result<Vec<StateChunk>, LadderError> {
        let spawn = self.spawn.as_ref().ok_or(LadderError::SpawnIdentity {
            field: "spawn_baseline",
        })?;
        let paperdoll_template = spawn
            .components()
            .find_map(SpawnBaselineState::paperdoll)
            .ok_or(LadderError::SpawnIdentity { field: "paperdoll" })?
            .clone();
        let backpack_template = spawn
            .components()
            .find_map(SpawnBaselineState::backpack)
            .ok_or(LadderError::SpawnIdentity { field: "backpack" })?
            .clone();
        let seq = self.next_state_seq;
        self.next_state_seq = self.next_state_seq.wrapping_add(1);
        let bundle = Bundle::<LocalPlayerState>::inventory_change(
            &paperdoll_template,
            &backpack_template,
            worn,
            backpack,
            change,
            seq,
        )
        .with_stopped_interests(stopped_interests);
        let payload = state_record_payload(&bundle)?;
        Ok(chunk_state_record(payload))
    }

    /// The chunked records of one periodic local-player state send.
    ///
    /// Successive bursts rotate the four captured record-1 variants in the
    /// reference's stream order: `0x98`, `0x9a`, `0x9c`, `0x9e`, then
    /// repeat starting at `0x98`. The selected bundle is re-emitted from its
    /// typed components with a FRESH replication counter, because the client's
    /// unreliable-replication gate drops a bundle whose counter is not strictly
    /// greater than its high-water and the capture's own counters (1..53) are
    /// already behind it. Each variant keeps its own ALC bytes; only the counter
    /// is new.
    ///
    /// Returns one entry per Carrier record, already cut at the measured chunk
    /// size, so a transport sends them 4 ms apart in the order given.
    ///
    /// # Errors
    /// Returns [`LadderError`] when the bundle or the chunk count refuses a value.
    pub fn state_stream_chunks(&mut self) -> Result<Vec<StateChunk>, LadderError> {
        let Some(states) = self.state.as_ref() else {
            return Ok(Vec::new());
        };
        let count = states.len();
        if count == 0 {
            return Ok(Vec::new());
        }
        let variant = self.next_state_variant % count;
        let bundle = states[variant].clone();
        let seq = self.next_state_seq;
        self.next_state_seq = self.next_state_seq.wrapping_add(1);
        self.next_state_variant = (variant + 1) % count;
        let payload = state_record_payload(&bundle.with_replication_seq(seq))?;
        Ok(chunk_state_record(payload))
    }

    /// The repeating `0x15d` ping this ladder opens with.
    #[must_use]
    pub const fn heartbeat(&self) -> &Heartbeat {
        &self.heartbeat
    }

    /// One heartbeat datagram for `tick`, framed like every other rung.
    ///
    /// # Errors
    /// Returns [`LadderError`] when the ping card or the Carrier framing refuses a
    /// value.
    pub fn heartbeat_datagram(
        &self,
        tick: u64,
        envelope_seq: u16,
        message_seq: u16,
        reliable_seq: u16,
    ) -> Result<Vec<u8>, LadderError> {
        let payload = self.heartbeat_payload(tick)?;
        build_datagram(&payload, None, envelope_seq, message_seq, reliable_seq)
    }

    /// The `0x15d` ping for `tick` as a record payload, framed like every rung.
    ///
    /// # Errors
    /// Returns [`LadderError`] when the ping card refuses a value.
    pub fn heartbeat_payload(&self, tick: u64) -> Result<Vec<u8>, LadderError> {
        framed(
            FlowWorldEntryRungPing::WIRE_ID,
            &self.heartbeat.payload(tick)?,
        )
    }

    /// The planned records, in send order.
    #[must_use]
    pub fn records(&self) -> &[PlannedRecord] {
        &self.plan
    }

    /// One rung's whole record payload, its chunks rejoined.
    #[must_use]
    pub fn rung_payload(&self, rung: Rung) -> Vec<u8> {
        self.plan
            .iter()
            .filter(|record| record.rung == rung)
            .flat_map(|record| record.payload.iter().copied())
            .collect()
    }

    /// Build one planned datagram with the caller's Carrier counters.
    ///
    /// # Errors
    /// Returns [`LadderError::NoSuchRecord`] when `index` is past the plan, and
    /// [`LadderError`] when the record cannot be framed.
    pub fn datagram(
        &self,
        index: usize,
        envelope_seq: u16,
        message_seq: u16,
        reliable_seq: u16,
    ) -> Result<Vec<u8>, LadderError> {
        let record = self
            .plan
            .get(index)
            .ok_or(LadderError::NoSuchRecord { index })?;
        if record.rung == Rung::Spawn && !self.spawn_sealed {
            return Err(LadderError::UnsealedSpawn);
        }
        build_datagram(
            record.payload(),
            record.chunk,
            envelope_seq,
            message_seq,
            reliable_seq,
        )
    }
}

/// Replace the tracked-objectives member in one typed local-player bundle.
fn replace_tracked_objectives(
    bundle: &mut Bundle<LocalPlayerState>,
    ids: Vec<u64>,
) -> Result<(), LadderError> {
    let objectives = bundle
        .components_mut()
        .find_map(LocalPlayerState::objectives_mut)
        .ok_or(EmitError::MissingObjectives)?;
    // Type 3857: group 1, member 1 precedes all other modeled members.
    if objectives.group_mask == 0 {
        objectives.group_mask = 1 << 1;
        objectives.groups.push(CodecObjectivesReplicatedStateGroup {
            entry_mask: 0,
            entries: Vec::new(),
        });
    }
    let group = objectives
        .groups
        .first_mut()
        .ok_or(EmitError::MissingObjectives)?;
    let entry = CodecObjectivesReplicatedStateEntry::TrackedObjectives(
        CodecObjectivesTrackedObjectives::Snapshot { counter: None, ids },
    );
    if group.entry_mask & (1 << 1) == 0 {
        group.entry_mask |= 1 << 1;
        group.entries.insert(0, entry);
    } else {
        *group
            .entries
            .first_mut()
            .ok_or(EmitError::MissingObjectives)? = entry;
    }
    Ok(())
}

/// Cut one framed state record into the records the transport sends: a payload
/// at or below the measured single-record limit stays single; a larger payload
/// is cut at the measured 1100-byte chunk width, declaring its chunk count.
#[must_use]
pub fn chunk_state_record(payload: Vec<u8>) -> Vec<StateChunk> {
    if payload.len() <= SINGLE_RECORD_LIMIT {
        return vec![(payload, None)];
    }
    let ranges = chunk_ranges(payload.len());
    let count = ranges.len();
    ranges
        .into_iter()
        .enumerate()
        .map(|(index, range)| (payload[range].to_vec(), Some(Chunk { index, count })))
        .collect()
}

/// Frame one record payload into the typed envelope: a VLQ32 length, the type
/// marker, the prefix-varint wire type, then the body.
fn framed(wire_id: u32, body: &[u8]) -> Result<Vec<u8>, LadderError> {
    Ok(typed_record(wire_id, body)?)
}

/// Frame the typed state bundle as a record payload: the VLQ32 length and then
/// the bundle's own marker, prologue and records.
///
/// The one-shot state rung and every rotated stream variant go through here, so
/// their framing cannot drift; they differ only in the captured variant and the
/// fresh replication counter.
fn state_record_payload<T: StateComponent>(bundle: &Bundle<T>) -> Result<Vec<u8>, LadderError> {
    let inner = bundle.encode()?;
    bundle_record_payload_from_inner(&inner)
}

/// Frame an already-encoded state bundle as a record payload.
fn bundle_record_payload_from_inner(inner: &[u8]) -> Result<Vec<u8>, LadderError> {
    let mut payload = Vec::new();
    Writer::new(&mut payload).vlq32(inner.len() as u64)?;
    payload.extend_from_slice(inner);
    Ok(payload)
}

/// The session actor's head u64 from its 16-byte GUID in wire order.
fn actor_word0(guid: [u8; 16]) -> u64 {
    let mut word = [0_u8; 8];
    word.copy_from_slice(&guid[..8]);
    u64::from_le_bytes(word)
}

/// Read a big-endian f32 at `offset` when four bytes are present.
fn read_be_f32(bytes: &[u8], offset: usize) -> Option<f32> {
    let raw: [u8; 4] = bytes.get(offset..offset + 4)?.try_into().ok()?;
    Some(f32::from_be_bytes(raw))
}

/// Measured plausibility window for a spawn coordinate, applied to both the
/// stored accessor pair and the converted wire pair.
fn plausible_spawn_coordinate(value: f32) -> bool {
    value.is_finite() && (POSITION_MIN..=POSITION_MAX).contains(&value)
}

/// Check the sealed spawn baseline carries the two identities at their measured
/// offsets.
fn validate_spawn_identity(
    encoded: &[u8],
    character_id: [u8; 16],
    actor_guid: [u8; 16],
) -> Result<(), LadderError> {
    if encoded.len() != SPAWN_BASELINE_LEN {
        return Err(LadderError::SpawnIdentity {
            field: "spawn_baseline_len",
        });
    }
    let player = encoded
        .get(SPAWN_PLAYER_UUID_OFFSET..SPAWN_PLAYER_UUID_OFFSET + SPAWN_IDENTITY_LEN)
        .ok_or(LadderError::SpawnIdentity {
            field: "local_player_uuid",
        })?;
    if player != character_id.as_slice() {
        return Err(LadderError::SpawnIdentity {
            field: "local_player_uuid",
        });
    }
    let actor = encoded
        .get(SPAWN_ACTOR_ID_OFFSET..SPAWN_ACTOR_ID_OFFSET + SPAWN_IDENTITY_LEN)
        .ok_or(LadderError::SpawnIdentity { field: "actor_id" })?;
    if actor != actor_guid.as_slice() {
        return Err(LadderError::SpawnIdentity { field: "actor_id" });
    }
    Ok(())
}

/// Frame one record payload as a plaintext Carrier datagram.
///
/// # Errors
/// Returns [`LadderError`] when the chunk count does not fit a `u16` or the
/// Carrier framing refuses a value.
pub fn build_datagram(
    payload: &[u8],
    chunk: Option<Chunk>,
    envelope_seq: u16,
    message_seq: u16,
    reliable_seq: u16,
) -> Result<Vec<u8>, LadderError> {
    let mut carrier = MessageRecord::new(0, payload.to_vec())
        .with_reliable()
        .with_sequence(message_seq)
        .with_reliable_sequence(reliable_seq);
    let flags = match chunk {
        None => RELIABLE_DATA_CHANNEL,
        Some(chunk) => {
            let count = u16::try_from(chunk.count)
                .map_err(|_| LadderError::ChunkCount { count: chunk.count })?;
            carrier = carrier.with_num_chunks(count);
            RELIABLE_CHUNKS_DATA_CHANNEL
        }
    };
    carrier = carrier.with_flags_override(flags);
    let datagram = Datagram::new(
        Envelope::new(envelope_seq, Compression::Plaintext),
        vec![carrier],
    );
    Ok(datagram.encode()?)
}

/// Cut each rung into its planned records, paced from the V3 answer.
///
/// The plan starts one [`MESSAGE_INTERVAL_MS`] after the heartbeat, because the
/// heartbeat owns [`HEARTBEAT_OFFSET_MS`]: the capture's spacing has to hold
/// from the first record, and the first record is the ping.
fn plan_rungs(rungs: impl IntoIterator<Item = (Rung, Vec<u8>)>) -> Vec<PlannedRecord> {
    let mut plan = Vec::new();
    let mut at = HEARTBEAT_OFFSET_MS.saturating_add(MESSAGE_INTERVAL_MS);
    for (rung, payload) in rungs {
        if payload.len() <= SINGLE_RECORD_LIMIT {
            plan.push(PlannedRecord {
                rung,
                offset_ms: at,
                payload,
                chunk: None,
            });
        } else {
            let ranges = chunk_ranges(payload.len());
            let count = ranges.len();
            for (index, range) in ranges.into_iter().enumerate() {
                plan.push(PlannedRecord {
                    rung,
                    offset_ms: at,
                    payload: payload[range].to_vec(),
                    chunk: Some(Chunk { index, count }),
                });
                if index + 1 < count {
                    at = at.saturating_add(CHUNK_GAP_MS);
                }
            }
        }
        at = at.saturating_add(MESSAGE_INTERVAL_MS);
    }
    plan
}

/// Why a post-registration rung could not be assembled or framed.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum LadderError {
    /// A captured body did not match its Atlas card.
    Card(WireError),
    /// The state bundle's framing refused a value.
    Bundle(BundleError),
    /// The emitter refused the decision.
    Emission(EmitError),
    /// A reply's Carrier framing refused a value.
    Carrier(CarrierError),
    /// A chunked record declares more chunks than a `u16` holds.
    ChunkCount {
        /// The declared chunk count.
        count: usize,
    },
    /// A planned record was requested past the end of the plan.
    NoSuchRecord {
        /// The index that was requested.
        index: usize,
    },
    /// The ladder has no record for the rung that was addressed.
    MissingRung {
        /// The rung that was not planned.
        rung: Rung,
    },
    /// The spawn baseline was about to be sent before its identity was sealed.
    UnsealedSpawn,
    /// The spawn baseline identity or shape failed validation.
    SpawnIdentity {
        /// The field or shape that failed.
        field: &'static str,
    },
    /// A captured state variant did not decode under the measured extents.
    StateBundle {
        /// Zero-based variant index in stream order (0x98, 0x9a, 0x9c, 0x9e).
        index: usize,
        /// The bundle framing error.
        source: BundleError,
    },
    /// The ladder did not receive one state bundle per stream variant.
    StateBundleCount {
        /// How many bundles were supplied.
        found: usize,
    },
    /// The remote-actor template refused to render or frame a state bundle.
    RemoteActor(RemoteActorError),
}

impl From<WireError> for LadderError {
    fn from(source: WireError) -> Self {
        Self::Card(source)
    }
}

impl From<BundleError> for LadderError {
    fn from(source: BundleError) -> Self {
        Self::Bundle(source)
    }
}

impl From<EmitError> for LadderError {
    fn from(source: EmitError) -> Self {
        Self::Emission(source)
    }
}

impl From<CarrierError> for LadderError {
    fn from(source: CarrierError) -> Self {
        Self::Carrier(source)
    }
}

impl fmt::Display for LadderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Card(source) => write!(f, "ladder card body: {source}"),
            Self::Bundle(source) => write!(f, "ladder state bundle: {source}"),
            Self::Emission(source) => write!(f, "ladder emission: {source}"),
            Self::Carrier(source) => write!(f, "ladder framing: {source}"),
            Self::ChunkCount { count } => {
                write!(f, "a chunked record declares {count} chunks, over a u16")
            }
            Self::NoSuchRecord { index } => write!(f, "no planned record at index {index}"),
            Self::MissingRung { rung } => write!(f, "the ladder has no {rung:?} record"),
            Self::UnsealedSpawn => write!(f, "the spawn baseline identity is not sealed"),
            Self::SpawnIdentity { field } => write!(f, "spawn baseline identity: {field}"),
            Self::StateBundle { index, source } => {
                write!(f, "state bundle variant {index}: {source}")
            }
            Self::StateBundleCount { found } => {
                write!(
                    f,
                    "state bundles: expected {STATE_BUNDLE_VARIANT_COUNT} variants, found {found}"
                )
            }
            Self::RemoteActor(source) => write!(f, "remote actor state: {source}"),
        }
    }
}

impl std::error::Error for LadderError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Card(source) => Some(source),
            Self::Bundle(source) | Self::StateBundle { source, .. } => Some(source),
            Self::Emission(source) => Some(source),
            Self::Carrier(source) => Some(source),
            Self::RemoteActor(source) => Some(source),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The key the captured `0x663` body carries (wire-bodies fixture).
    const CAPTURED_LEVEL_CONTEXT_KEY: u64 = 0x0000_00c1_7f9b_e48f;

    fn ladder_with_captured_level_info() -> PostV3Ladder {
        let mut body = Vec::new();
        body.push(20);
        body.extend_from_slice(b"NewWorld_VitaeEterna");
        body.push(30);
        body.extend_from_slice(b"coatlicue/NewWorld_VitaeEterna");
        for bound in [2048.0_f32, 16.0, 12_272.0, 10_250.0] {
            body.extend_from_slice(&bound.to_be_bytes());
        }
        body.extend_from_slice(&0_u64.to_be_bytes());
        body.extend_from_slice(&0x0101_0000_u32.to_be_bytes());
        body.extend_from_slice(&0x9cfa_5861_7814_69f2_u64.to_be_bytes());
        body.extend_from_slice(&[0x65, 0x03, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01, 0x01, 0x00]);
        body.extend_from_slice(&CAPTURED_LEVEL_CONTEXT_KEY.to_be_bytes());
        let level_info = FlowWorldEntryRungLevelInfo::decode(&body).expect("level info body");
        let payload =
            framed(FlowWorldEntryRungLevelInfo::WIRE_ID, &body).expect("level info record frames");
        let ping = FlowWorldEntryRungPing::decode(&[0; 8]).expect("ping body");
        PostV3Ladder {
            heartbeat: Heartbeat {
                card: ping,
                offset_ms: HEARTBEAT_OFFSET_MS,
                period_ms: HEARTBEAT_PERIOD_MS,
            },
            plan: vec![PlannedRecord {
                rung: Rung::LevelInfo,
                offset_ms: MESSAGE_INTERVAL_MS,
                payload,
                chunk: None,
            }],
            level_info,
            state: None,
            next_state_seq: STATE_STREAM_SEQ_FLOOR,
            next_state_variant: 0,
            spawn: None,
            spawn_sealed: false,
            wardrobe: Arc::default(),
            actor_guid: [0; 16],
            client_add_entry: MsgClientAddEntry { actor_id: [0; 16] },
            grid_tracking: MsgGridTrackingUpdatePhasing::decode(&[0; 36]).expect("zero grid body"),
            world_time_ns: 0,
            remote_actor: None,
        }
    }

    #[test]
    fn a_fresh_level_context_key_changes_only_the_dedup_key_so_reentry_is_not_ignored() {
        // The client caches level_context_key and Reset does not clear it; matching
        // key makes it ignore 0x663 on re-entry. The server changes that key alone
        // so the first entry's level, bounds and rung position stay identical.
        let mut ladder = ladder_with_captured_level_info();
        let original = ladder.records()[0].payload().to_vec();
        let original_offset = ladder.records()[0].offset_ms();
        let fresh_key = 0x1122_3344_5566_7788;

        ladder
            .set_level_context_key(fresh_key)
            .expect("the 0x663 rung re-encodes with a fresh key");

        let updated = ladder.records()[0].payload();
        let mut expected = ladder.level_info.clone();
        expected.level_context_key = fresh_key;
        let mut body = Vec::new();
        expected.encode(&mut body).expect("expected body encodes");
        let expected_payload =
            framed(FlowWorldEntryRungLevelInfo::WIRE_ID, &body).expect("expected record frames");
        assert_eq!(updated, expected_payload.as_slice());
        assert_eq!(
            &updated[..updated.len() - 8],
            &original[..original.len() - 8],
            "everything before level_context_key is byte-identical"
        );
        assert_eq!(
            &updated[updated.len() - 8..],
            &fresh_key.to_be_bytes(),
            "only the 8-byte level_context_key changes"
        );
        assert_eq!(
            ladder.records().len(),
            1,
            "the rung count and position stay unchanged"
        );
        assert_eq!(ladder.records()[0].offset_ms(), original_offset);
        assert_eq!(ladder.records()[0].rung(), Rung::LevelInfo);
        assert_eq!(ladder.level_context_key(), fresh_key);

        let decoded = FlowWorldEntryRungLevelInfo::decode(&body).expect("body decodes");
        assert_eq!(decoded.level_name, "NewWorld_VitaeEterna");
        assert_eq!(decoded.level_path, "coatlicue/NewWorld_VitaeEterna");
        assert_eq!(decoded.level_bounds, [2048.0, 16.0, 12_272.0, 10_250.0]);
    }

    #[test]
    fn the_first_entry_keeps_the_captured_level_context_key_unchanged() {
        let mut ladder = ladder_with_captured_level_info();
        let original = ladder.records()[0].payload().to_vec();
        assert_eq!(ladder.level_context_key(), CAPTURED_LEVEL_CONTEXT_KEY);
        ladder
            .set_level_context_key(CAPTURED_LEVEL_CONTEXT_KEY)
            .expect("the same key is a no-op");
        assert_eq!(ladder.records()[0].payload(), original.as_slice());
    }
}
