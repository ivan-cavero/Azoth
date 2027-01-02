//! Per-peer REP sessions and their pacing deadlines.

mod movement;
mod remote;
#[cfg(test)]
pub(crate) mod test_support;
mod trial;
mod verified_cache;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(test)]
use everfall_world::Decision;
use everfall_world::rep::ReliableStall;
use everfall_world::{
    Body, EquipLoad, InventoryDecision, Look, PeerId, PeerMovement, PlanarPoint, PostV3Ladder,
    RemotePlayer, RepAnswer, RepError, RepSession, SequenceTable, Wardrobe, WeaponKind, WorldState,
};

pub(crate) use self::remote::RemoteChanges;
use self::remote::RemoteView;
pub(crate) use self::trial::{TrialConfig, trial_config};
#[cfg(test)]
pub(crate) use self::verified_cache::VERIFIED_CACHE_TTL_MS;
use self::verified_cache::VerifiedCache;
use crate::identity::{IdentityResult, VerifiedCharacter};
use crate::terrain::Terrain;
use crate::wardrobe::Outfits;

fn collect_objectives(ids: impl Iterator<Item = u64>) -> Vec<u64> {
    ids.collect()
}

/// One peer's REP session, local id and movement policy state.
#[derive(Debug)]
struct PeerState {
    id: PeerId,
    /// Process-unique session generation; never reused after this peer leaves.
    generation: u64,
    actor: Option<[u8; 16]>,
    session: RepSession,
    /// Identity bound to the ticket and matched with the V3 declarations, in enforce mode.
    verified: Option<VerifiedCharacter>,
    /// Who other players see, once the client registered.
    player: Option<Arc<RemotePlayer>>,
    /// What each character wears, as it was when this peer connected.
    wardrobe: Arc<Wardrobe>,
    movement: PeerMovement,
    stream_flowing: bool,
    /// Where the client's own spawn state puts its feet.
    spawn: Option<PlanarPoint>,
    /// Where the player stands and what they do, once their client reported it. The
    /// movement policy checks only x and y, so others see the height unchecked.
    body: Option<Body>,
    /// Whether an input that could not be read was already logged.
    unread_logged: bool,
    /// Each remote actor, as last queued for this peer.
    remote_views: BTreeMap<[u8; 16], RemoteView>,
    /// Remote actors this peer has ever been shown, so a rejoin is visible in the log.
    seen_actors: BTreeSet<[u8; 16]>,
    /// Remote views skipped because their character id is the observer's own.
    own_character_skips: u64,
    /// Own-character actors already logged once for this observer.
    own_character_logged: BTreeSet<[u8; 16]>,
    /// Whether the observer's full-actor log line has been emitted for this crowd.
    remote_full_logged: bool,
    /// Remote poses whose action id was invalid and fell back to neutral.
    invalid_action_poses: u64,
    changes: RemoteChanges,
    /// When a step of this player last went out ahead of the world tick.
    shared_at_ms: Option<u64>,
    /// Last actual body place written to the world log, as float bits and moving flag.
    reported_place: Option<([u32; 5], bool)>,
    /// When that line was last written, so a standing body stays fresh in the log.
    reported_at_ms: u64,
}

/// The movement policy keeps every place this far from the feet: it is where the camera
/// was in the captured spawn state it starts from.
const FROM_FEET: (f32, f32) = everfall_world::MOVEMENT_FRAME_OFFSET;

fn feet_from_wire(point: PlanarPoint) -> PlanarPoint {
    PlanarPoint::new(point.x - FROM_FEET.0, point.y - FROM_FEET.1)
}

fn wire_from_feet(feet: PlanarPoint) -> PlanarPoint {
    PlanarPoint::new(feet.x + FROM_FEET.0, feet.y + FROM_FEET.1)
}

/// Who others see for a character. One that is not ours still gets a name, so the
/// player is not invisible to them.
fn remote_player(character_id: [u8; 16], wardrobe: &Wardrobe) -> Arc<RemotePlayer> {
    let name =
        everfall_identity::character_name(character_id).unwrap_or_else(|| "Unknown".to_owned());
    Arc::new(RemotePlayer {
        character_id,
        name,
        outfit: wardrobe.outfit(character_id),
        slice_guid: None,
        vitals: None,
    })
}

impl PeerState {
    fn has_live_position(&self) -> bool {
        self.session.v3_responded() && self.movement.is_ready() && self.movement.adopted() > 0
    }
}

/// Seed a process-unique source for fresh `0x663` level context keys.
///
/// The client caches `level_context_key` across `GameMessagePort::Reset`, so a
/// re-entry needs a key different from the first session's. Mixing wall time into
/// the counter also keeps a restarted server from replaying a key a still-open
/// client cached.
fn level_context_key_seed() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_nanos()).unwrap_or(u64::MAX)
        });
    let seed = nanos.rotate_left(17) ^ 0x9e37_79b9_7f4a_7c15;
    if seed == 0 { 1 } else { seed }
}

/// A registered session that sent a datagram within this window is alive.
///
/// Measured healthy clients were silent at most 275 ms (122 ms while loading);
/// a cut client's automatic return takes at least 2.07 s.
const LIVE_SILENCE_MS: u32 = 1_500;

/// One REP session and movement policy per connected peer, plus the shared ladder.
#[derive(Debug)]
pub(crate) struct Sessions {
    by_peer: HashMap<SocketAddr, PeerState>,
    /// Unique for this worldd process so old control orders from another run cannot match.
    instance: u64,
    /// Next session generation (starts at 1 and never repeats within this process).
    next_generation: u64,
    /// Ladder per actor GUID; `None` means that actor's ladder failed to build.
    ladders: HashMap<[u8; 16], Option<PostV3Ladder>>,
    /// Legacy fallback ladder when the trial has no actor list.
    fallback_ladder: Option<PostV3Ladder>,
    /// First ladder-connected session keeps the captured `0x663` key unchanged.
    first_ladder_keeps_captured_key: bool,
    /// Fresh `level_context_key` source for every later connection.
    next_level_context_key: u64,
    trial: TrialConfig,
    /// Per-peer movement views, keyed by local peer id.
    world: WorldState,
    ground: Terrain,
    outfits: Outfits,
    sequences: SequenceTable,
    /// Next local peer id counter (saturating, collision-checked).
    next_peer: u64,
    /// Next actor index for connection order (cycles modulo actor count).
    next_actor: usize,
    /// Maximum live sessions admitted.
    session_limit: usize,
    /// Random source for generated actor GUIDs; injectable in tests.
    actor_random: fn(&mut [u8; 16]) -> Result<(), String>,
    /// Latest successful verified identity per (world, character), for reconnects.
    verified_cache: VerifiedCache,
    /// Peers currently held by the deliberate force lever.
    forced_peers: BTreeSet<SocketAddr>,
    /// Whether the force lever was engaged on any peer; lets the off path skip
    /// sorting and allocating peer work every tick.
    force_engaged: bool,
    /// Optional server-owned test creature in the spawn zone.
    creature: Option<crate::creature::TestCreatureState>,
}

/// The V3 identity fields kept for one peer, once its registration answered.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct PeerRegistration {
    pub(crate) session_uuid: [u8; 16],
    pub(crate) character_id: [u8; 16],
    pub(crate) world_id: Option<[u8; 16]>,
}

impl std::fmt::Debug for PeerRegistration {
    /// Redacts the session UUID; character and world UUIDs are not secrets here.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PeerRegistration")
            .field("session_uuid", &"<redacted>")
            .field("character_id", &self.character_id)
            .field("world_id", &self.world_id)
            .finish()
    }
}

/// Lookup of the single live session that owns a local loopback game port.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PortLookup {
    /// No session currently uses that port.
    None,
    /// Exactly one session uses that port.
    One { generation: u64 },
    /// More than one loopback peer claims the port; closing either would be a guess.
    Ambiguous,
}

/// Why a generation-conditional control close was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CloseRejection {
    /// The order named a different worldd process.
    ForeignInstance,
    /// No live session has that generation (old, duplicate, unknown or replaced).
    UnknownGeneration,
    /// More than one session claimed that generation.
    Ambiguous,
}

impl CloseRejection {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::ForeignInstance => "foreign-instance",
            Self::UnknownGeneration => "unknown-generation",
            Self::Ambiguous => "ambiguous",
        }
    }
}

/// Result of a generation-conditional control close.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CloseOutcome {
    /// The matching session was removed from `Sessions`; transport cleanup follows.
    Closed { peer: SocketAddr },
    /// Nothing was removed.
    Rejected(CloseRejection),
}

/// Result of a generation-conditional control place order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlaceOutcome {
    /// The matching session's server actor was placed at the point.
    Placed { peer: SocketAddr },
    /// Nothing was moved.
    Rejected(CloseRejection),
}

/// The outcome of one application datagram for a peer.
#[derive(Debug)]
pub(crate) enum Outgoing {
    /// The datagram came from an address with no session and was dropped.
    Dropped,
    /// The world could not frame one of its own replies.
    Error(RepError),
    /// The world answered and reported what the datagram contained.
    Answered {
        answer: Box<RepAnswer>,
        retained_objectives: Option<Vec<u64>>,
        time_taught: bool,
        time_facet: Option<u64>,
        connect_answered: Option<u32>,
        v3_answered_now: bool,
        /// Prior live session of the same character removed by this registration.
        replaced: Option<SocketAddr>,
        /// The new peer arrived while the existing session was alive and was
        /// removed; the existing session stays and the transport is closed.
        refused: bool,
    },
}

/// One datagram the session pump produced, with the log line it belongs to.
#[derive(Debug)]
pub(crate) enum Pumped {
    Ladder {
        peer: SocketAddr,
        datagram: Vec<u8>,
    },
    Resend {
        peer: SocketAddr,
        datagram: Vec<u8>,
        in_flight: usize,
    },
    LadderError {
        peer: SocketAddr,
        error: RepError,
    },
    ResendError {
        peer: SocketAddr,
        error: RepError,
    },
    Stalled {
        peer: SocketAddr,
        report: ReliableStall,
    },
}

impl Sessions {
    /// Create an empty session map with one ladder per actor and trial config.
    ///
    /// `ladders` is ordered by actor GUID; a missing entry (or `None` ladder)
    /// means sessions for that actor get no post-registration ladder. The first
    /// available ladder is kept as the base retargeted for generated actors.
    pub(crate) fn new(trial: TrialConfig, ladders: Vec<([u8; 16], Option<PostV3Ladder>)>) -> Self {
        Self::with_instance(trial, ladders, new_instance_id())
    }

    pub(crate) fn with_instance(
        trial: TrialConfig,
        ladders: Vec<([u8; 16], Option<PostV3Ladder>)>,
        instance: u64,
    ) -> Self {
        let mut by_actor: HashMap<[u8; 16], Option<PostV3Ladder>> = HashMap::new();
        let mut fallback_ladder = None;
        for (actor, ladder) in ladders {
            if fallback_ladder.is_none() {
                fallback_ladder.clone_from(&ladder);
            }
            by_actor.insert(actor, ladder);
        }
        Self {
            by_peer: HashMap::new(),
            instance,
            next_generation: 1,
            ladders: by_actor,
            fallback_ladder,
            first_ladder_keeps_captured_key: true,
            next_level_context_key: level_context_key_seed(),
            trial,
            world: WorldState::new(),
            ground: Terrain::default(),
            outfits: Outfits::default(),
            sequences: SequenceTable::default(),
            next_peer: 0,
            next_actor: 0,
            session_limit: crate::config::DEFAULT_MAX_SESSIONS,
            actor_random: crate::config::random_actor_bytes,
            verified_cache: VerifiedCache::new(),
            forced_peers: BTreeSet::new(),
            force_engaged: false,
            creature: None,
        }
    }

    /// Identity of this worldd process, included in every control session reference.
    pub(crate) fn instance(&self) -> u64 {
        self.instance
    }

    /// Session generation assigned to `peer`, for the connection log.
    pub(crate) fn peer_generation(&self, peer: SocketAddr) -> Option<u64> {
        self.by_peer.get(&peer).map(|state| state.generation)
    }

    /// The V3 identity fields kept for `peer`, once its registration answered.
    pub(crate) fn peer_registration(&self, peer: SocketAddr) -> Option<PeerRegistration> {
        let session = &self.by_peer.get(&peer)?.session;
        Some(PeerRegistration {
            session_uuid: session.session_uuid()?,
            character_id: session.character_id()?,
            world_id: session.world_id(),
        })
    }

    /// The verified character stored for `peer`, if its check succeeded.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "later position and inventory code reads this value"
        )
    )]
    pub(crate) fn verified_character(&self, peer: SocketAddr) -> Option<VerifiedCharacter> {
        self.by_peer.get(&peer)?.verified
    }

    /// Whether another live peer presents the same session UUID.
    pub(crate) fn has_other_live_session_uuid(&self, peer: SocketAddr, uuid: [u8; 16]) -> bool {
        self.by_peer
            .iter()
            .any(|(address, state)| *address != peer && state.session.session_uuid() == Some(uuid))
    }

    /// Drop verified cache entries after their session ends, keeping reconnects
    /// inside the retention limit.
    pub(crate) fn expire_verified_cache(&mut self, now_ms: u64) {
        let by_peer = &self.by_peer;
        self.verified_cache
            .sweep(now_ms, |uuid| live_session_uuid(by_peer, uuid));
    }

    /// Reuse a cached `VerifiedCharacter` on reconnect when no other live peer
    /// holds the UUID and its entry is still the latest within the limit.
    pub(crate) fn apply_cached_identity(
        &mut self,
        peer: SocketAddr,
        uuid: [u8; 16],
        character_id: [u8; 16],
        world_id: Option<[u8; 16]>,
        now_ms: u64,
    ) -> bool {
        let Some(state) = self.by_peer.get(&peer) else {
            return false;
        };
        if state.session.session_uuid() != Some(uuid)
            || state.session.character_id() != Some(character_id)
            || state.session.world_id() != world_id
        {
            return false;
        }
        let by_peer = &self.by_peer;
        let cached = self
            .verified_cache
            .lookup(uuid, character_id, world_id, now_ms, |value| {
                live_session_uuid(by_peer, value)
            });
        let Some(cached) = cached else {
            return false;
        };
        let Some(state) = self.by_peer.get_mut(&peer) else {
            return false;
        };
        state.verified = Some(cached);
        true
    }

    /// Attach a successful enforce result to the same live peer/generation and cache it.
    pub(crate) fn apply_identity_result(&mut self, result: IdentityResult, now_ms: u64) -> bool {
        let Some(state) = self.by_peer.get_mut(&result.peer) else {
            return false;
        };
        if state.generation != result.generation
            || state.session.session_uuid() != Some(result.session_uuid)
            || state.session.character_id() != Some(result.declared_character)
            || state.session.world_id() != result.declared_world
        {
            return false;
        }
        state.verified = Some(result.verified);
        let by_peer = &self.by_peer;
        self.verified_cache.remember(
            result.session_uuid,
            result.verified,
            result.generation,
            now_ms,
            |value| live_session_uuid(by_peer, value),
        );
        true
    }

    /// Find the single live loopback session bound to `port`.
    pub(crate) fn port_lookup(&self, port: u16) -> PortLookup {
        let mut matches = self
            .by_peer
            .iter()
            .filter(|(address, _)| address.port() == port && address.ip().is_loopback());
        let Some((_, first)) = matches.next() else {
            return PortLookup::None;
        };
        if matches.next().is_some() {
            return PortLookup::Ambiguous;
        }
        PortLookup::One {
            generation: first.generation,
        }
    }

    /// Remove the single live session of `generation` from `instance`.
    pub(crate) fn close_generation(&mut self, instance: u64, generation: u64) -> CloseOutcome {
        if instance != self.instance {
            return CloseOutcome::Rejected(CloseRejection::ForeignInstance);
        }
        let mut matches = self
            .by_peer
            .iter()
            .filter(|(_, state)| state.generation == generation)
            .map(|(peer, _)| *peer);
        let Some(peer) = matches.next() else {
            return CloseOutcome::Rejected(CloseRejection::UnknownGeneration);
        };
        if matches.next().is_some() {
            return CloseOutcome::Rejected(CloseRejection::Ambiguous);
        }
        self.remove(peer);
        CloseOutcome::Closed { peer }
    }

    /// Put the single live session of `generation` in `instance` at server feet `x,y`.
    ///
    /// The world log's next tick sees the new body and movement seed; the owner's client
    /// is not sent a correction, so its own next camera frame may move the feet again.
    pub(crate) fn place_generation(
        &mut self,
        instance: u64,
        generation: u64,
        x: f32,
        y: f32,
    ) -> PlaceOutcome {
        if instance != self.instance {
            return PlaceOutcome::Rejected(CloseRejection::ForeignInstance);
        }
        let mut matches = self
            .by_peer
            .iter()
            .filter(|(_, state)| state.generation == generation)
            .map(|(peer, _)| *peer);
        let Some(peer) = matches.next() else {
            return PlaceOutcome::Rejected(CloseRejection::UnknownGeneration);
        };
        if matches.next().is_some() {
            return PlaceOutcome::Rejected(CloseRejection::Ambiguous);
        }
        let feet = PlanarPoint::new(x, y);
        let ground = self.ground.height(feet);
        let Some(state) = self.by_peer.get_mut(&peer) else {
            return PlaceOutcome::Rejected(CloseRejection::UnknownGeneration);
        };
        let look = state.body.as_ref().map_or(
            Look {
                yaw: 0.0,
                pitch: 0.0,
            },
            |body| body.pose().look,
        );
        let now_ms = state.body.as_ref().map_or(0, Body::at_ms);
        let (kinds, shields, load) = state
            .player
            .as_ref()
            .and_then(|player| player.outfit.as_ref())
            .map_or(
                ([WeaponKind::Unarmed; 2], [false; 2], EquipLoad::Fast),
                |outfit| (outfit.weapon_kinds, outfit.takes_shield, outfit.equip_load),
            );
        if let Some(body) = &mut state.body {
            body.place(feet, look, now_ms, ground);
        } else {
            let mut body = Body::new(feet, look, now_ms, kinds, shields, load);
            body.place(feet, look, now_ms, ground);
            state.body = Some(body);
        }
        state.movement.place(wire_from_feet(feet));
        state.spawn = Some(feet);
        self.world.record(state.id, state.movement.view());
        PlaceOutcome::Placed { peer }
    }

    /// The same sessions, with this live-session limit.
    pub(crate) fn with_max_sessions(mut self, limit: usize) -> Self {
        self.session_limit = limit;
        self
    }

    /// The same sessions, with players who stand on this ground.
    pub(crate) fn on_ground(self, ground: Terrain) -> Self {
        Self { ground, ..self }
    }

    /// The same sessions, with the server-owned test creature standing in its zone.
    pub(crate) fn with_test_creature(mut self) -> Self {
        let mut creature = crate::creature::TestCreatureState::new();
        if let Some(height) = self.ground.height(creature.creature.position()) {
            creature.height = height;
        }
        self.creature = Some(creature);
        self
    }

    /// Advance the test creature by one world tick, if it exists.
    pub(crate) fn advance_test_creature(&mut self, now_ms: u64, clock_ms: u32) {
        if let Some(creature) = &mut self.creature {
            creature.step(now_ms, clock_ms, &mut self.ground);
        }
    }

    /// Lower the test creature's health; returns `(health, max, dead)`, or `None` without one.
    pub(crate) fn damage_test_creature(&mut self, amount: u32) -> Option<(u32, u32, bool)> {
        let creature = self.creature.as_mut()?;
        Some(creature.damage(amount))
    }

    /// Force the test creature's full-body pose state and sequence.
    pub(crate) fn pose_test_creature(&mut self, state: u16, sequence: Option<u16>) -> bool {
        let Some(creature) = self.creature.as_mut() else {
            return false;
        };
        creature.set_pose(state, sequence);
        true
    }

    /// Reset the test creature to its origin behind its first stand; same identity.
    pub(crate) fn reset_test_creature(&mut self) -> bool {
        let Some(creature) = &mut self.creature else {
            return false;
        };
        creature.reset(&mut self.ground);
        true
    }

    /// The same sessions, with players who wear these outfits.
    pub(crate) fn dressed_from(self, outfits: Outfits) -> Self {
        Self { outfits, ..self }
    }

    /// The same sessions, playing this table of animation sequence numbers.
    pub(crate) fn animated_with(self, sequences: SequenceTable) -> Self {
        Self { sequences, ..self }
    }

    fn allocate_peer_id(&mut self) -> PeerId {
        let mut candidate = self.next_peer;
        loop {
            let id = PeerId::new(candidate);
            if !self.by_peer.values().any(|state| state.id == id) {
                self.next_peer = candidate.saturating_add(1);
                return id;
            }
            candidate = if candidate == u64::MAX {
                0
            } else {
                candidate + 1
            };
        }
    }

    /// Pick a usable actor GUID for a new session.
    ///
    /// A free configured actor is preferred; when there is no configured list, or
    /// every listed actor is live, generate a fresh retail-form GUID (even first
    /// byte) unique among configured actors, live actors and actors some observer
    /// still shows. With 127 random bits, reusing a long-gone generated GUID is
    /// not a realistic collision, so no unbounded issued set is kept.
    fn assign_actor(&mut self) -> Result<[u8; 16], String> {
        if !self.trial.actors.is_empty() {
            let len = self.trial.actors.len();
            let start = self.next_actor;
            if let Some(index) = (start..len).chain(0..start).find(|&index| {
                let actor = self.trial.actors[index];
                !self
                    .by_peer
                    .values()
                    .any(|state| state.actor == Some(actor))
            }) {
                self.next_actor = (index + 1) % len;
                return Ok(self.trial.actors[index]);
            }
        }
        let live: Vec<[u8; 16]> = self
            .by_peer
            .values()
            .filter_map(|state| state.actor)
            .collect();
        let shown: Vec<[u8; 16]> = self
            .by_peer
            .values()
            .flat_map(|state| {
                state
                    .remote_views
                    .keys()
                    .copied()
                    .chain(state.session.shown_remote_actors())
            })
            .collect();
        crate::config::generate_actor_guid_with(
            |candidate| {
                self.trial.actors.contains(candidate)
                    || live.contains(candidate)
                    || shown.contains(candidate)
            },
            self.actor_random,
        )
    }

    /// Create the peer's fresh REP session and movement state and arm the ladder.
    ///
    /// The movement simulator is seeded with the spawn baseline's wire-frame
    /// position when the shared ladder can read it; otherwise it starts
    /// unseeded and the first movement claim defines the position. Each peer
    /// gets its own independent movement state.
    pub(crate) fn connect(&mut self, peer: SocketAddr) -> Result<(), String> {
        if self.by_peer.len() >= self.session_limit {
            return Err(format!(
                "session limit reached: {} session(s) (EVERFALL_MAX_SESSIONS)",
                self.session_limit
            ));
        }
        let actor = Some(self.assign_actor()?);
        let (mut session, _seeded) = self.trial.new_session(actor)?;
        let ladder = match actor {
            Some(assigned) => {
                if let Some(cached) = self.ladders.get(&assigned) {
                    cached.clone()
                } else if let Some(base) = self.fallback_ladder.as_ref() {
                    Some(
                        base.with_actor_guid(assigned)
                            .map_err(|error| format!("ladder for generated actor: {error}"))?,
                    )
                } else {
                    None
                }
            }
            None => self.fallback_ladder.clone(),
        };
        let mut movement = PeerMovement::new();
        let mut spawn = None;
        let mut wardrobe = Arc::default();
        if let Some(mut ladder) = ladder {
            let captured = ladder
                .captured_outfit()
                .map_err(|error| error.to_string())?;
            wardrobe = self.outfits.wardrobe(&captured);
            ladder.set_wardrobe(Arc::clone(&wardrobe));
            if let Some(position) = ladder.spawn_position_wire() {
                movement = PeerMovement::with_seed(position);
                spawn = Some(feet_from_wire(position));
            }
            if self.first_ladder_keeps_captured_key {
                self.first_ladder_keeps_captured_key = false;
            } else {
                let key = self.next_level_context_key;
                ladder
                    .set_level_context_key(key)
                    .map_err(|error| error.to_string())?;
                self.next_level_context_key = self.next_level_context_key.wrapping_add(1);
            }
            session.set_ladder(ladder);
        }
        let generation = self.next_generation;
        self.next_generation = generation
            .checked_add(1)
            .ok_or_else(|| "session generation exhausted".to_owned())?;
        let id = self.allocate_peer_id();
        let initial_view = movement.view();
        self.world.record(id, initial_view);
        let state = PeerState {
            id,
            generation,
            actor,
            session,
            verified: None,
            player: None,
            wardrobe,
            movement,
            stream_flowing: true,
            spawn,
            body: None,
            unread_logged: false,
            remote_views: BTreeMap::new(),
            seen_actors: BTreeSet::new(),
            own_character_skips: 0,
            own_character_logged: BTreeSet::new(),
            remote_full_logged: false,
            invalid_action_poses: 0,
            shared_at_ms: None,
            reported_place: None,
            reported_at_ms: 0,
            changes: RemoteChanges::default(),
        };
        self.by_peer.insert(peer, state);
        Ok(())
    }

    /// The actor GUID assigned to `peer` at connect.
    #[must_use]
    pub(crate) fn peer_actor(&self, peer: SocketAddr) -> Option<[u8; 16]> {
        self.by_peer.get(&peer).and_then(|state| state.actor)
    }

    /// Retire the peer's session, its world-state entry and its forced flag.
    pub(crate) fn remove(&mut self, peer: SocketAddr) -> bool {
        let Some(state) = self.by_peer.remove(&peer) else {
            return false;
        };
        if state.own_character_skips > 0 {
            crate::log::log_peer(
                peer,
                format_args!(
                    "remote-actor own-character closed count={}",
                    state.own_character_skips
                ),
            );
        }
        self.world.remove(state.id);
        self.forced_peers.remove(&peer);
        self.force_engaged = !self.forced_peers.is_empty();
        true
    }

    /// Smallest session deadline in milliseconds, or `None` when none is armed.
    pub(crate) fn wait_ms(&self, now: u32) -> Option<u32> {
        self.by_peer
            .values()
            .filter_map(|state| state.session.ladder_wait_ms(now))
            .min()
    }

    /// Hand one application datagram to its peer's session.
    pub(crate) fn on_app_data(&mut self, peer: SocketAddr, data: &[u8], now: u32) -> Outgoing {
        let Some(state) = self.by_peer.get_mut(&peer) else {
            return Outgoing::Dropped;
        };
        let session = &mut state.session;
        let was_answered = session.v3_responded();
        let connect_replies_before = session.connect_replies();
        let time_facet_before = session.time_facet();
        let (mut outgoing, new_character) = match session.on_app_data_reported(data, now) {
            Ok(answer) => {
                let retained_objectives = if answer.journal.is_empty() {
                    None
                } else {
                    session.tracked_objectives().map(collect_objectives)
                };
                let time_taught =
                    answer.time_facet.is_some() && answer.time_facet != time_facet_before;
                let time_facet = session.time_facet();
                let connect_replies = session.connect_replies();
                let connect_answered =
                    (connect_replies != connect_replies_before).then_some(connect_replies);
                let v3_answered_now = !was_answered && session.v3_responded();
                let new_character = v3_answered_now.then(|| session.character_id()).flatten();
                if v3_answered_now {
                    state.player = session
                        .character_id()
                        .map(|id| remote_player(id, &state.wardrobe));
                } else if let (Some(player), true) = (
                    &state.player,
                    answer.inventory.iter().any(|result| {
                        matches!(result, Ok(record) if record.decision == InventoryDecision::Accepted)
                    }),
                ) && let Some(outfit) = session.live_outfit()
                {
                    if let Some(body) = &mut state.body {
                        body.wear(outfit.weapon_kinds, outfit.takes_shield, outfit.equip_load);
                    }
                    state.player = Some(Arc::new(RemotePlayer {
                        outfit: Some(outfit),
                slice_guid: None,
                        ..(**player).clone()
                    }));
                }
                (
                    Outgoing::Answered {
                        answer: Box::new(answer),
                        retained_objectives,
                        time_taught,
                        time_facet,
                        connect_answered,
                        v3_answered_now,
                        replaced: None,
                        refused: false,
                    },
                    new_character,
                )
            }
            Err(error) => (Outgoing::Error(error), None),
        };
        if let Some(character_id) = new_character {
            // One worldd serves one simulation, so the key is the character alone;
            // verified_cache keeps its own (world, character) key. A living session
            // stays: a datagram within LIVE_SILENCE_MS makes it alive, and the
            // newcomer is refused. A silent one is dead and is replaced at once.
            let existing = self
                .by_peer
                .iter()
                .find(|(address, state)| {
                    **address != peer && state.session.character_id() == Some(character_id)
                })
                .map(|(address, state)| {
                    let alive = state.session.last_inbound_at_ms().is_some_and(|at| {
                        now.wrapping_sub(at).cast_signed() <= LIVE_SILENCE_MS.cast_signed()
                    });
                    (*address, alive)
                });
            if let Some((owner, alive)) = existing {
                if alive {
                    self.remove(peer);
                    if let Outgoing::Answered { refused, .. } = &mut outgoing {
                        *refused = true;
                    }
                } else {
                    self.remove(owner);
                    if let Outgoing::Answered { replaced, .. } = &mut outgoing {
                        *replaced = Some(owner);
                    }
                }
            }
        }
        outgoing
    }

    /// Answer the peer's time sync with the supplied world clock.
    pub(crate) fn answer_time(
        &mut self,
        peer: SocketAddr,
        fallback_actor_word: u64,
        time_of_day: u64,
        clock_ms: u32,
    ) -> Result<Vec<Vec<u8>>, RepError> {
        let Some(state) = self.by_peer.get_mut(&peer) else {
            return Ok(Vec::new());
        };
        let actor_word = state.session.actor_word().unwrap_or(fallback_actor_word);
        state.session.answer_time(actor_word, time_of_day, clock_ms)
    }

    /// Pump every peer's due ladder datagrams and overdue resends.
    pub(crate) fn pump(&mut self, now: u32) -> Vec<Pumped> {
        let mut addresses: Vec<SocketAddr> = self.by_peer.keys().copied().collect();
        addresses.sort_unstable();
        let mut actions = Vec::new();
        for peer in addresses {
            let Some(state) = self.by_peer.get_mut(&peer) else {
                continue;
            };
            let session = &mut state.session;
            match session.tick(now) {
                Ok(replies) => {
                    for datagram in replies {
                        actions.push(Pumped::Ladder { peer, datagram });
                    }
                }
                Err(error) => actions.push(Pumped::LadderError { peer, error }),
            }
            match session.resend_due(now) {
                Ok(resends) => {
                    let in_flight = session.in_flight();
                    for datagram in resends {
                        actions.push(Pumped::Resend {
                            peer,
                            datagram,
                            in_flight,
                        });
                    }
                }
                Err(error) => actions.push(Pumped::ResendError { peer, error }),
            }
            for report in session.take_stall_reports() {
                actions.push(Pumped::Stalled { peer, report });
            }
        }
        actions
    }
}

fn live_session_uuid(by_peer: &HashMap<SocketAddr, PeerState>, uuid: [u8; 16]) -> bool {
    by_peer
        .values()
        .any(|state| state.session.session_uuid() == Some(uuid))
}

#[cfg(test)]
impl Sessions {
    pub(crate) fn contains_peer(&self, peer: SocketAddr) -> bool {
        self.by_peer.contains_key(&peer)
    }

    pub(crate) fn pending_remote_len(&self, peer: SocketAddr) -> Option<usize> {
        self.by_peer
            .get(&peer)
            .map(|state| state.session.pending_remote_len())
    }

    pub(crate) fn remote_changes(&self, peer: SocketAddr) -> Option<&RemoteChanges> {
        self.by_peer.get(&peer).map(|state| &state.changes)
    }

    pub(crate) fn fail_actor_generation(&mut self) {
        self.actor_random = |_| Err("actor GUID random generator failed: test".to_owned());
    }
}

fn new_instance_id() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos() as u64);
    let id = nanos ^ (u64::from(std::process::id()) << 32);
    if id == 0 { 1 } else { id }
}

#[cfg(test)]
mod tests {
    use super::test_support::{
        CLOCK_MS, CONNECT_REQUEST, V3_REGISTRATION, answered_replies, hex_bytes, peer,
        sessions_with_single_ladder, v3_registration, v3_registration_in_world,
    };
    use super::*;
    use crate::corpus::post_v3_ladder;

    #[test]
    fn many_players_get_unique_even_actors_with_no_configured_list() {
        let mut sessions = Sessions::new(TrialConfig::default(), Vec::new());
        let mut actors = std::collections::BTreeSet::new();
        for index in 0..32_u16 {
            let address = peer(28_000 + index);
            sessions.connect(address).expect("connect");
            let actor = sessions.peer_actor(address).expect("generated actor");
            assert_eq!(actor[0] & 1, 0, "retail form even first byte");
            assert_ne!(actor, [0_u8; 16]);
            assert!(actors.insert(actor), "no two sessions share an actor");
        }
        assert_eq!(actors.len(), 32);
    }

    #[test]
    fn configured_list_beyond_sixteen_players_generates_unique_actors() {
        let list: Vec<[u8; 16]> = (0..16_u8)
            .map(|index| {
                let mut actor = [0_u8; 16];
                actor[0] = index * 2;
                actor[15] = index + 1;
                actor
            })
            .collect();
        let trial = TrialConfig {
            actors: list.clone(),
            catalog: vec![],
        };
        let mut sessions = Sessions::new(trial, Vec::new());
        let mut actors = std::collections::BTreeSet::new();
        for index in 0..24_u16 {
            let address = peer(29_000 + index);
            sessions.connect(address).expect("connect");
            let actor = sessions.peer_actor(address).expect("actor");
            assert_eq!(actor[0] & 1, 0);
            assert!(actors.insert(actor));
        }
        assert_eq!(actors.len(), 24, "16 configured plus 8 generated");
        for listed in list {
            assert!(actors.contains(&listed));
        }
    }

    #[test]
    fn reconnect_reuses_the_free_actor_when_the_other_player_stays() {
        let actors = [[1; 16], [2; 16]];
        let trial = TrialConfig {
            actors: actors.to_vec(),
            catalog: vec![],
        };
        let mut sessions = Sessions::new(trial, Vec::new());
        let [a, b, reconnected] = [27001, 27002, 27003].map(peer);
        sessions.connect(a).expect("connect A");
        sessions.connect(b).expect("connect B");
        assert!(sessions.remove(b));
        sessions.connect(reconnected).expect("reconnect B");
        assert_eq!(sessions.peer_actor(reconnected), Some(actors[1]));
        assert_eq!(sessions.peer_actor(a), Some(actors[0]));
    }

    #[test]
    fn two_peers_get_independent_envelope_sequences() {
        let ladder = post_v3_ladder(None).expect("all ladder rungs load");
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), Some(ladder));
        let peer_a = peer(27_000);
        let peer_b = peer(27_001);
        sessions.connect(peer_a).expect("connect A");
        sessions.connect(peer_b).expect("connect B");

        for (address, instance) in [(peer_a, 1_i64), (peer_b, 2)] {
            let flight = answered_replies(sessions.on_app_data(
                address,
                &hex_bytes(CONNECT_REQUEST),
                CLOCK_MS,
            ));
            assert_eq!(flight.len(), 1, "connect flight for {address}");
            let character = everfall_identity::character_for_instance(Some(instance));
            let registration = answered_replies(sessions.on_app_data(
                address,
                &v3_registration(&character),
                CLOCK_MS + 100,
            ));
            assert_eq!(
                registration.len(),
                2,
                "registration answer and ACK for {address}"
            );
        }

        let pumped = sessions.pump(CLOCK_MS + 100);
        assert_eq!(pumped.len(), 2, "one due datagram per peer");
        let mut by_peer = Vec::new();
        for action in pumped {
            if let Pumped::Ladder { peer, datagram } = action {
                by_peer.push((peer, datagram));
            }
        }
        assert_eq!(by_peer.len(), 2, "one ladder datagram per peer");
        assert_eq!(by_peer[0].0, peer_a);
        assert_eq!(by_peer[1].0, peer_b);
        assert_eq!(
            by_peer[0].1, by_peer[1].1,
            "each peer starts its own envelope sequence"
        );
    }

    fn outcome(outgoing: &Outgoing) -> (Option<SocketAddr>, bool) {
        match outgoing {
            Outgoing::Answered {
                replaced, refused, ..
            } => (*replaced, *refused),
            Outgoing::Dropped | Outgoing::Error(_) => (None, false),
        }
    }

    fn touch(sessions: &mut Sessions, address: SocketAddr, now: u32) {
        let _ = sessions.on_app_data(address, &[], now);
    }

    fn register_at(
        sessions: &mut Sessions,
        address: SocketAddr,
        character: &str,
        now: u32,
    ) -> (Option<SocketAddr>, bool) {
        sessions.connect(address).expect("connect");
        answered_replies(sessions.on_app_data(address, &hex_bytes(CONNECT_REQUEST), now));
        outcome(&sessions.on_app_data(address, &v3_registration(character), now))
    }

    #[test]
    fn two_living_clients_retrying_every_2_s_keep_the_first_for_60_s() {
        let trial = TrialConfig {
            actors: vec![[1; 16], [2; 16]],
            catalog: vec![],
        };
        let mut sessions = Sessions::new(trial, Vec::new());
        let character = everfall_identity::character_for_instance(Some(1));
        let a = peer(27041);
        assert_eq!(
            register_at(&mut sessions, a, &character, CLOCK_MS),
            (None, false)
        );
        for step in 1..=30_u32 {
            let now = CLOCK_MS + step * 2_000;
            touch(&mut sessions, a, now);
            let retry = peer(27042 + step as u16);
            let (replaced, refused) = register_at(&mut sessions, retry, &character, now + 10);
            assert_eq!(replaced, None, "step {step}");
            assert!(refused, "living first client refuses retry at {step}");
            assert!(!sessions.contains_peer(retry));
            assert!(sessions.contains_peer(a), "first client stays at {step}");
        }
    }

    #[test]
    fn reconnect_2_07_s_after_cut_replaces_the_silent_session() {
        let trial = TrialConfig {
            actors: vec![[1; 16], [2; 16]],
            catalog: vec![],
        };
        let mut sessions = Sessions::new(trial, Vec::new());
        let character = everfall_identity::character_for_instance(Some(1));
        let old = peer(27031);
        assert_eq!(
            register_at(&mut sessions, old, &character, CLOCK_MS),
            (None, false)
        );
        let fresh = peer(27032);
        let (replaced, refused) = register_at(&mut sessions, fresh, &character, CLOCK_MS + 2_070);
        assert_eq!(replaced, Some(old), "2.07 s silence is longer than 1.5 s");
        assert!(!refused);
        assert!(!sessions.contains_peer(old));
        assert!(sessions.contains_peer(fresh));
    }

    #[test]
    fn reconnect_before_1500_ms_is_refused_once_then_enters_on_next_retry() {
        let trial = TrialConfig {
            actors: vec![[1; 16], [2; 16]],
            catalog: vec![],
        };
        let mut sessions = Sessions::new(trial, Vec::new());
        let character = everfall_identity::character_for_instance(Some(1));
        let old = peer(27051);
        assert_eq!(
            register_at(&mut sessions, old, &character, CLOCK_MS),
            (None, false)
        );
        let first_retry = peer(27052);
        let (replaced, refused) =
            register_at(&mut sessions, first_retry, &character, CLOCK_MS + 1_000);
        assert_eq!(replaced, None);
        assert!(refused, "silence 1000 ms is not longer than 1500 ms");
        assert!(sessions.contains_peer(old));
        assert!(!sessions.contains_peer(first_retry));
        let second_retry = peer(27053);
        let (replaced, refused) =
            register_at(&mut sessions, second_retry, &character, CLOCK_MS + 3_000);
        assert_eq!(
            replaced,
            Some(old),
            "at 3.0 s total (2.0 s after the refused try) silence exceeds 1.5 s"
        );
        assert!(!refused);
        assert!(sessions.contains_peer(second_retry));
        assert!(!sessions.contains_peer(old));
    }

    #[test]
    fn clean_close_then_immediate_entry_wins() {
        let trial = TrialConfig {
            actors: vec![[1; 16], [2; 16]],
            catalog: vec![],
        };
        let mut sessions = Sessions::new(trial, Vec::new());
        let character = everfall_identity::character_for_instance(Some(1));
        let a = peer(27061);
        assert_eq!(
            register_at(&mut sessions, a, &character, CLOCK_MS),
            (None, false)
        );
        assert!(sessions.remove(a));
        let b = peer(27062);
        let (replaced, refused) = register_at(&mut sessions, b, &character, CLOCK_MS + 1);
        assert_eq!(replaced, None);
        assert!(!refused);
        assert!(sessions.contains_peer(b));
    }

    #[test]
    fn two_registrations_in_the_same_tick_keep_the_first() {
        let trial = TrialConfig {
            actors: vec![[1; 16], [2; 16]],
            catalog: vec![],
        };
        let mut sessions = Sessions::new(trial, Vec::new());
        let character = everfall_identity::character_for_instance(Some(1));
        let a = peer(27071);
        let b = peer(27072);
        assert_eq!(
            register_at(&mut sessions, a, &character, CLOCK_MS),
            (None, false)
        );
        let (replaced, refused) = register_at(&mut sessions, b, &character, CLOCK_MS);
        assert_eq!(replaced, None);
        assert!(refused, "same tick is 0 ms silence");
        assert!(sessions.contains_peer(a));
        assert!(!sessions.contains_peer(b));
    }

    #[test]
    fn old_session_still_loading_is_alive_and_stays() {
        let trial = TrialConfig {
            actors: vec![[1; 16], [2; 16]],
            catalog: vec![],
        };
        let mut sessions = Sessions::new(trial, Vec::new());
        let character = everfall_identity::character_for_instance(Some(1));
        let a = peer(27081);
        assert_eq!(
            register_at(&mut sessions, a, &character, CLOCK_MS),
            (None, false)
        );
        // No input yet: A is still loading after its V3 answer, as in the 122 ms
        // loading gap, inside the 1500 ms live window.
        let b = peer(27082);
        let (replaced, refused) = register_at(&mut sessions, b, &character, CLOCK_MS + 500);
        assert_eq!(replaced, None);
        assert!(refused);
        assert!(sessions.contains_peer(a));
        assert!(!sessions.contains_peer(b));
    }

    #[test]
    fn frozen_client_silent_2_to_6_s_wakes_refused_without_a_loop() {
        let trial = TrialConfig {
            actors: vec![[1; 16], [2; 16], [3; 16]],
            catalog: vec![],
        };
        let character = everfall_identity::character_for_instance(Some(1));
        for (index, silent_ms) in [2_000_u32, 4_000, 6_000].into_iter().enumerate() {
            let mut sessions = Sessions::new(trial.clone(), Vec::new());
            let base = 27150 + (index as u16) * 10;
            let frozen = peer(base);
            assert_eq!(
                register_at(&mut sessions, frozen, &character, CLOCK_MS),
                (None, false)
            );
            let replacement = peer(base + 1);
            let (replaced, refused) =
                register_at(&mut sessions, replacement, &character, CLOCK_MS + silent_ms);
            assert_eq!(
                replaced,
                Some(frozen),
                "silent {silent_ms} ms is treated as dead"
            );
            assert!(!refused);
            for step in 1..=3_u32 {
                let now = CLOCK_MS + silent_ms + 2_000 * step;
                touch(&mut sessions, replacement, now);
                let wake = peer(base + 2 + step as u16);
                let (replaced, refused) = register_at(&mut sessions, wake, &character, now + 10);
                assert_eq!(replaced, None, "wake retry never displaces the replacement");
                assert!(refused);
                assert!(!sessions.contains_peer(wake));
                assert!(sessions.contains_peer(replacement));
            }
        }
    }

    #[test]
    fn different_declared_worlds_are_one_character_in_one_worldd() {
        let trial = TrialConfig {
            actors: vec![[1; 16], [2; 16]],
            catalog: vec![],
        };
        let character = everfall_identity::character_for_instance(Some(1));
        let world2 = "00000000-0000-4000-8000-000000000002";

        // Living A stays even when B declares another world; with world in the
        // duplicate key B would not be refused at all.
        let mut sessions = Sessions::new(trial.clone(), Vec::new());
        let [a, b] = [27101, 27102].map(peer);
        assert_eq!(
            register_at(&mut sessions, a, &character, CLOCK_MS),
            (None, false)
        );
        sessions.connect(b).expect("connect B");
        answered_replies(sessions.on_app_data(b, &hex_bytes(CONNECT_REQUEST), CLOCK_MS + 300));
        let (replaced, refused) = outcome(&sessions.on_app_data(
            b,
            &v3_registration_in_world(&character, world2),
            CLOCK_MS + 300,
        ));
        assert_eq!((replaced, refused), (None, true));
        assert!(sessions.contains_peer(a));
        assert!(!sessions.contains_peer(b));

        // Silent A is replaced across declared worlds once silence exceeds 1.5 s.
        let mut sessions = Sessions::new(trial, Vec::new());
        let [a, b] = [27103, 27104].map(peer);
        assert_eq!(
            register_at(&mut sessions, a, &character, CLOCK_MS),
            (None, false)
        );
        sessions.connect(b).expect("connect B");
        answered_replies(sessions.on_app_data(b, &hex_bytes(CONNECT_REQUEST), CLOCK_MS + 1_600));
        let (replaced, refused) = outcome(&sessions.on_app_data(
            b,
            &v3_registration_in_world(&character, world2),
            CLOCK_MS + 1_600,
        ));
        assert_eq!(replaced, Some(a));
        assert!(!refused);
        assert!(sessions.contains_peer(b));
    }

    #[test]
    fn live_threshold_is_wrap_safe() {
        let trial = TrialConfig {
            actors: vec![[1; 16], [2; 16]],
            catalog: vec![],
        };
        let character = everfall_identity::character_for_instance(Some(1));
        let last = u32::MAX - 500;

        let mut sessions = Sessions::new(trial.clone(), Vec::new());
        let a = peer(27111);
        assert_eq!(
            register_at(&mut sessions, a, &character, last),
            (None, false)
        );
        let b = peer(27112);
        let (replaced, refused) = register_at(&mut sessions, b, &character, 999);
        assert_eq!(999_u32.wrapping_sub(last), 1_500);
        assert_eq!(
            (replaced, refused),
            (None, true),
            "1500 ms across wrap is alive"
        );

        let mut sessions = Sessions::new(trial, Vec::new());
        let a = peer(27113);
        assert_eq!(
            register_at(&mut sessions, a, &character, last),
            (None, false)
        );
        let b = peer(27114);
        let (replaced, refused) = register_at(&mut sessions, b, &character, 1_000);
        assert_eq!(1_000_u32.wrapping_sub(last), 1_501);
        assert_eq!(replaced, Some(a), "1501 ms across wrap is dead");
        assert!(!refused);
        assert!(sessions.contains_peer(b));
    }

    #[test]
    fn verification_off_stranger_occupies_only_while_owner_is_away() {
        let trial = TrialConfig {
            actors: vec![[1; 16], [2; 16], [3; 16]],
            catalog: vec![],
        };
        let mut sessions = Sessions::new(trial, Vec::new());
        let character = everfall_identity::character_for_instance(Some(1));
        let owner = peer(27121);
        assert_eq!(
            register_at(&mut sessions, owner, &character, CLOCK_MS),
            (None, false)
        );
        let stranger = peer(27122);
        let (replaced, refused) = register_at(&mut sessions, stranger, &character, CLOCK_MS + 100);
        assert_eq!((replaced, refused), (None, true), "owner is alive");
        touch(&mut sessions, owner, CLOCK_MS + 1_500);
        let (replaced, refused) =
            register_at(&mut sessions, stranger, &character, CLOCK_MS + 1_600);
        assert_eq!((replaced, refused), (None, true), "owner spoke at 1.5 s");
        let (replaced, refused) =
            register_at(&mut sessions, stranger, &character, CLOCK_MS + 3_200);
        assert_eq!(replaced, Some(owner), "owner away for 1.7 s");
        assert!(!refused);
        assert!(sessions.contains_peer(stranger));
        let returning = peer(27123);
        touch(&mut sessions, stranger, CLOCK_MS + 4_000);
        let (replaced, refused) =
            register_at(&mut sessions, returning, &character, CLOCK_MS + 4_010);
        assert_eq!((replaced, refused), (None, true), "stranger is live");
        assert!(sessions.contains_peer(stranger));
    }

    #[test]
    fn distinct_characters_keep_the_same_registration_bytes() {
        let trial = TrialConfig {
            actors: vec![[1; 16], [2; 16]],
            catalog: vec![],
        };
        let first = everfall_identity::character_for_instance(Some(1));
        let second = everfall_identity::character_for_instance(Some(2));
        let solo = |character: &str, address: SocketAddr| {
            let mut sessions = Sessions::new(trial.clone(), Vec::new());
            sessions.connect(address).unwrap();
            answered_replies(sessions.on_app_data(address, &hex_bytes(CONNECT_REQUEST), CLOCK_MS));
            answered_replies(sessions.on_app_data(
                address,
                &v3_registration(character),
                CLOCK_MS + 100,
            ))
        };
        let solo_first = solo(&first, peer(27061));
        let solo_second = solo(&second, peer(27061));
        let mut sessions = Sessions::new(trial, Vec::new());
        let [a, b] = [27062, 27063].map(peer);
        sessions.connect(a).unwrap();
        sessions.connect(b).unwrap();
        answered_replies(sessions.on_app_data(a, &hex_bytes(CONNECT_REQUEST), CLOCK_MS));
        answered_replies(sessions.on_app_data(b, &hex_bytes(CONNECT_REQUEST), CLOCK_MS));
        let got_first =
            answered_replies(sessions.on_app_data(a, &v3_registration(&first), CLOCK_MS + 100));
        let got_second =
            answered_replies(sessions.on_app_data(b, &v3_registration(&second), CLOCK_MS + 100));
        assert_eq!(got_first, solo_first);
        assert_eq!(got_second, solo_second);
        assert!(sessions.contains_peer(a) && sessions.contains_peer(b));
    }

    fn identity_result(
        sessions: &Sessions,
        peer: SocketAddr,
        verified: VerifiedCharacter,
    ) -> IdentityResult {
        let registration = sessions.peer_registration(peer).expect("registration");
        IdentityResult {
            peer,
            generation: sessions.peer_generation(peer).expect("generation"),
            session_uuid: registration.session_uuid,
            declared_character: registration.character_id,
            declared_world: registration.world_id,
            verified,
        }
    }

    #[test]
    fn verified_living_session_refuses_an_unverified_newcomer() {
        let trial = TrialConfig {
            actors: vec![[1; 16], [2; 16]],
            catalog: vec![],
        };
        let mut sessions = Sessions::new(trial, Vec::new());
        let [a, b] = [27131, 27132].map(peer);
        let character = everfall_identity::character_for_instance(Some(1));
        assert_eq!(
            register_at(&mut sessions, a, &character, CLOCK_MS),
            (None, false)
        );
        let registration = sessions.peer_registration(a).expect("registration");
        let bound = VerifiedCharacter::for_test(
            registration.character_id,
            registration.world_id.expect("V3 world"),
        );
        let result = identity_result(&sessions, a, bound);
        assert!(sessions.apply_identity_result(result, 0));
        let (replaced, refused) = register_at(&mut sessions, b, &character, CLOCK_MS + 300);
        assert_eq!(replaced, None);
        assert!(refused, "living verified A stays");
        assert!(sessions.contains_peer(a));
        assert!(!sessions.contains_peer(b));
        assert_eq!(sessions.verified_character(a), Some(bound));
        assert_eq!(sessions.verified_character(b), None);
    }

    #[test]
    fn a_menu_reentry_gets_a_fresh_level_context_key_after_the_first_entry() {
        // The client keeps GameMessagePort+0x198 across Reset, so a repeated key
        // makes it ignore 0x663 on re-entry. The first entry stays byte-for-byte
        // captured; the re-entry must carry a different level_context_key.
        const CAPTURED_KEY: u64 = 0x0000_00c1_7f9b_e48f;
        let actor = [0x33; 16];
        let trial = TrialConfig {
            actors: vec![actor],
            catalog: vec![],
        };
        let ladder = post_v3_ladder(Some(actor)).expect("ladder loads");
        let mut sessions = sessions_with_single_ladder(trial, Some(ladder));
        let address = peer(27_012);
        sessions.connect(address).expect("first connect");
        let first = sessions.by_peer[&address]
            .session
            .level_context_key()
            .expect("first ladder key");
        assert_eq!(first, CAPTURED_KEY, "first entry keeps the captured key");
        assert!(sessions.remove(address));
        sessions.connect(address).expect("menu re-entry connect");
        let second = sessions.by_peer[&address]
            .session
            .level_context_key()
            .expect("re-entry ladder key");
        assert_ne!(
            first, second,
            "a re-entering client needs a fresh level_context_key to apply 0x663 again"
        );
    }

    #[test]
    fn unknown_peer_data_is_dropped() {
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), None);
        let outgoing = sessions.on_app_data(peer(27_002), &hex_bytes(CONNECT_REQUEST), CLOCK_MS);
        assert!(matches!(outgoing, Outgoing::Dropped));
        assert!(sessions.by_peer.is_empty());
        assert!(sessions.pump(CLOCK_MS).is_empty());
    }

    #[test]
    fn connect_and_remove_manage_peer_sessions_and_deadlines() {
        let trial = TrialConfig {
            actors: vec![[0x11; 16]],
            catalog: vec![0xaa, 0xbb],
        };
        assert_eq!(
            trial.validate().expect("trial catalog validates"),
            Some(Decision::Accepted)
        );
        let ladder = post_v3_ladder(Some([0x11; 16])).expect("ladder loads");
        let mut sessions = sessions_with_single_ladder(trial, Some(ladder));
        let peer_a = peer(27_003);
        let peer_b = peer(27_004);

        sessions.connect(peer_a).expect("connect A");
        sessions.connect(peer_b).expect("connect B");
        assert_eq!(sessions.by_peer.len(), 2);
        assert_eq!(sessions.wait_ms(CLOCK_MS), None, "nothing armed yet");

        let _ =
            answered_replies(sessions.on_app_data(peer_a, &hex_bytes(CONNECT_REQUEST), CLOCK_MS));
        let _ = answered_replies(sessions.on_app_data(
            peer_a,
            &hex_bytes(V3_REGISTRATION),
            CLOCK_MS + 100,
        ));
        assert!(sessions.wait_ms(CLOCK_MS + 100).is_some());
        let pumped = sessions.pump(CLOCK_MS + 100);
        assert_eq!(pumped.len(), 1, "only the armed peer has a due datagram");
        assert!(matches!(
            &pumped[0],
            Pumped::Ladder { peer, .. } if *peer == peer_a
        ));
        assert!(sessions.remove(peer_a));
        assert!(!sessions.remove(peer_a));
        assert_eq!(sessions.by_peer.len(), 1);
        assert_eq!(
            sessions.wait_ms(CLOCK_MS + 100),
            None,
            "removing one peer retires its deadline"
        );
        assert!(matches!(
            sessions.on_app_data(peer_a, &hex_bytes(CONNECT_REQUEST), CLOCK_MS),
            Outgoing::Dropped
        ));
        assert!(sessions.by_peer.contains_key(&peer_b));
    }

    fn actor_word(actor: [u8; 16]) -> u64 {
        let mut word = [0_u8; 8];
        word.copy_from_slice(&actor[..8]);
        u64::from_le_bytes(word)
    }

    fn tracking_payload(guid: [u8; 16], actor: u64, ids: &[u64]) -> Vec<u8> {
        let mut frame = Vec::new();
        frame.extend_from_slice(&guid);
        frame.extend_from_slice(&[0x00, 0x01, 0xb2, 0x16]);
        frame.extend_from_slice(&7_u64.to_be_bytes());
        frame.extend_from_slice(&actor.to_be_bytes());
        frame.push(u8::try_from(ids.len()).expect("small id list"));
        for id in ids {
            frame.extend_from_slice(&id.to_be_bytes());
        }
        let mut payload = Vec::new();
        payload.extend_from_slice(&crc32_ieee(&frame).to_be_bytes());
        payload.extend_from_slice(
            &u32::try_from(frame.len())
                .expect("frame fits")
                .to_be_bytes(),
        );
        payload.extend_from_slice(&frame);
        payload
    }

    fn crc32_ieee(bytes: &[u8]) -> u32 {
        const POLYNOMIAL: u32 = 0xEDB8_8320;
        let mut crc = 0xFFFF_FFFF_u32;
        for &byte in bytes {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                let lsb = crc & 1;
                crc = (crc >> 1) ^ (POLYNOMIAL & lsb.wrapping_neg());
            }
        }
        !crc
    }

    fn tracking_datagram(envelope: u16, record: u16, payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&[0x80, 0x01]);
        out.extend_from_slice(&envelope.to_be_bytes());
        out.push(0x21);
        out.extend_from_slice(
            &u16::try_from(payload.len())
                .expect("payload fits")
                .to_be_bytes(),
        );
        out.push(0x00);
        out.extend_from_slice(&record.to_be_bytes());
        out.extend_from_slice(&record.to_be_bytes());
        out.extend_from_slice(payload);
        out
    }

    fn tracking_journal(
        sessions: &mut Sessions,
        peer: SocketAddr,
        datagram: &[u8],
        now: u32,
    ) -> Vec<Result<everfall_world::DecisionRecord, everfall_world::DispatchError>> {
        match sessions.on_app_data(peer, datagram, now) {
            Outgoing::Answered { answer, .. } => answer.journal,
            _ => Vec::new(),
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one scenario pins actor rotation, independent journals and 0x5b2 GUID/word authorization across peers"
    )]
    fn sessions_assign_actors_in_order_with_independent_journals_and_tracking_auth() {
        let actor_a: [u8; 16] = [
            0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd,
            0xee, 0xff,
        ];
        let actor_b: [u8; 16] = [
            0xfe, 0xee, 0xdd, 0xcc, 0xbb, 0xaa, 0x99, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22,
            0x11, 0x00,
        ];
        let old_actor: [u8; 16] = [
            0x1a, 0x95, 0x4a, 0xbc, 0x4b, 0x31, 0x85, 0xbf, 0xbe, 0x37, 0xc3, 0xd8, 0x59, 0x26,
            0x18, 0xe0,
        ];
        let trial = TrialConfig {
            actors: vec![actor_a, actor_b],
            catalog: vec![0xaa, 0xbb],
        };
        let ladder_a = post_v3_ladder(Some(actor_a)).expect("ladder A loads");
        let ladder_b = post_v3_ladder(Some(actor_b)).expect("ladder B loads");
        assert_eq!(ladder_a.actor_guid(), actor_a);
        assert_eq!(ladder_b.actor_guid(), actor_b);
        let mut sessions = Sessions::new(
            trial,
            vec![(actor_a, Some(ladder_a)), (actor_b, Some(ladder_b))],
        );
        let peer1 = peer(27_001);
        let peer2 = peer(27_002);
        let peer3 = peer(27_003);
        sessions.connect(peer1).expect("connect 1");
        sessions.connect(peer2).expect("connect 2");
        sessions.connect(peer3).expect("connect 3");
        let actor_3 = sessions
            .peer_actor(peer3)
            .expect("N+1 gets a generated actor");
        assert_eq!(sessions.peer_actor(peer1), Some(actor_a));
        assert_eq!(sessions.peer_actor(peer2), Some(actor_b));
        assert_ne!(
            actor_3, actor_a,
            "N+1 does not reuse a live configured actor"
        );
        assert_ne!(actor_3, actor_b);
        assert_eq!(
            actor_3[0] & 1,
            0,
            "generated actor has retail first-byte parity"
        );
        assert_eq!(sessions.peer_actor(peer(27_099)), None);

        for (peer_addr, actor) in [(peer1, actor_a), (peer2, actor_b), (peer3, actor_3)] {
            let session = &sessions.by_peer[&peer_addr].session;
            assert_eq!(session.actor_guid(), Some(actor));
            assert_eq!(session.actor_word(), Some(actor_word(actor)));
            let tracked: Vec<u64> = session
                .tracked_objectives()
                .map(collect_objectives)
                .expect("catalog seeded");
            assert_eq!(tracked, vec![0xaa, 0xbb]);
        }

        for (peer_addr, instance) in [(peer1, 1_i64), (peer2, 2), (peer3, 3)] {
            let flight = answered_replies(sessions.on_app_data(
                peer_addr,
                &hex_bytes(CONNECT_REQUEST),
                CLOCK_MS,
            ));
            assert_eq!(flight.len(), 1);
            let character = everfall_identity::character_for_instance(Some(instance));
            let registration = answered_replies(sessions.on_app_data(
                peer_addr,
                &v3_registration(&character),
                CLOCK_MS + 100,
            ));
            assert_eq!(registration.len(), 2);
        }

        // 0x5b2 with GUID A / word A: accepted on peer1 (A), rejected on peer2 (B).
        let frame_a = tracking_datagram(
            10,
            10,
            &tracking_payload(actor_a, actor_word(actor_a), &[0xaa]),
        );
        let journal = tracking_journal(&mut sessions, peer1, &frame_a, CLOCK_MS + 200);
        assert!(
            matches!(journal.as_slice(), [Ok(_)]),
            "peer1 accepts GUID A/word A: {journal:?}"
        );
        let journal = tracking_journal(&mut sessions, peer2, &frame_a, CLOCK_MS + 200);
        assert!(
            matches!(
                journal.as_slice(),
                [Err(everfall_world::DispatchError::ActorMismatch)]
            ),
            "peer2 rejects GUID A/word A: {journal:?}"
        );
        // 0x5b2 with GUID B / word B: accepted on peer2, rejected on peer1.
        let frame_b = tracking_datagram(
            11,
            11,
            &tracking_payload(actor_b, actor_word(actor_b), &[0xbb]),
        );
        let journal = tracking_journal(&mut sessions, peer2, &frame_b, CLOCK_MS + 210);
        assert!(
            matches!(journal.as_slice(), [Ok(_)]),
            "peer2 accepts GUID B/word B: {journal:?}"
        );
        let journal = tracking_journal(&mut sessions, peer1, &frame_b, CLOCK_MS + 210);
        assert!(
            matches!(
                journal.as_slice(),
                [Err(everfall_world::DispatchError::ActorMismatch)]
            ),
            "peer1 rejects GUID B/word B: {journal:?}"
        );
        // The old captured GUID/word is rejected by both assigned actors.
        let old_frame = tracking_datagram(
            12,
            12,
            &tracking_payload(old_actor, 0xbf85_314b_bc4a_951a, &[]),
        );
        for peer_addr in [peer1, peer2] {
            let journal = tracking_journal(&mut sessions, peer_addr, &old_frame, CLOCK_MS + 220);
            assert!(
                matches!(
                    journal.as_slice(),
                    [Err(everfall_world::DispatchError::ActorMismatch)]
                ),
                "old captured GUID rejected on {peer_addr}: {journal:?}"
            );
        }
    }
    #[test]
    fn peer_registration_debug_redacts_session_uuid() {
        let registration = PeerRegistration {
            session_uuid: [0x14; 16],
            character_id: [0x11; 16],
            world_id: Some([0x22; 16]),
        };
        let shown = format!("{registration:?}");
        assert!(shown.contains("<redacted>"));
        assert!(!shown.contains("14141414"));
    }

    #[test]
    fn generated_actor_reconnect_before_refresh_avoids_the_shown_actor() {
        let trial = TrialConfig {
            actors: vec![[2; 16]],
            catalog: vec![],
        };
        let mut sessions = Sessions::new(trial, Vec::new());
        let [observer, old, reconnected] = [27001, 27002, 27003].map(peer);
        sessions.connect(observer).expect("connect observer");
        sessions.connect(old).expect("connect old");
        for address in [observer, old] {
            sessions.observe_inputs(
                address,
                &[super::test_support::walking_record(0.0, 0.0)],
                0,
                CLOCK_MS,
            );
        }
        sessions.drain_movement(0, CLOCK_MS);
        for (address, instance) in [(observer, 1_i64), (old, 2)] {
            answered_replies(sessions.on_app_data(address, &hex_bytes(CONNECT_REQUEST), CLOCK_MS));
            let character = everfall_identity::character_for_instance(Some(instance));
            answered_replies(sessions.on_app_data(
                address,
                &v3_registration(&character),
                CLOCK_MS + 100,
            ));
        }
        let old_actor = sessions.peer_actor(old).expect("generated old actor");
        assert_ne!(old_actor, [2; 16]);
        assert_eq!(old_actor[0] & 1, 0);
        sessions.refresh_remote_actors(10.0);
        assert!(
            sessions.by_peer[&observer]
                .remote_views
                .contains_key(&old_actor),
            "observer still shows the old actor"
        );
        assert!(sessions.remove(old));
        sessions
            .connect(reconnected)
            .expect("reconnect before refresh");
        let new_actor = sessions
            .peer_actor(reconnected)
            .expect("generated reconnect actor");
        assert_ne!(new_actor, old_actor, "still-shown actor is avoided");
        assert_ne!(new_actor, [2; 16]);
        assert_eq!(new_actor[0] & 1, 0);
    }

    #[test]
    fn generator_failure_refuses_only_the_new_session() {
        let mut sessions = Sessions::new(TrialConfig::default(), Vec::new());
        let first = peer(31_000);
        sessions.actor_random =
            |_| Err("actor GUID random generator failed: no entropy".to_owned());
        let error = sessions.connect(first).expect_err("generator fails");
        assert!(
            error.contains("actor GUID random generator failed: no entropy"),
            "{error}"
        );
        assert!(sessions.peer_actor(first).is_none());
        sessions.actor_random = crate::config::random_actor_bytes;
        sessions.connect(first).expect("next session works");
        assert!(sessions.peer_actor(first).is_some());
    }

    #[test]
    fn session_limit_refuses_cleanly_and_frees_a_slot_on_remove() {
        let mut sessions = Sessions::new(TrialConfig::default(), Vec::new()).with_max_sessions(2);
        let first = peer(31_100);
        let second = peer(31_101);
        let third = peer(31_102);
        sessions.connect(first).expect("first");
        sessions.connect(second).expect("second");
        let error = sessions.connect(third).expect_err("limit");
        assert_eq!(
            error,
            "session limit reached: 2 session(s) (EVERFALL_MAX_SESSIONS)"
        );
        assert!(sessions.peer_actor(first).is_some());
        assert!(sessions.peer_actor(second).is_some());
        assert!(sessions.peer_actor(third).is_none());
        assert!(sessions.remove(second));
        sessions.connect(third).expect("freed slot admits third");
    }
    #[test]
    fn delayed_connect_batch_answers_all_and_registers_once() {
        use everfall_wire::{
            Compression, DEFAULT_WELCOME, Datagram, Envelope, MessageRecord, SM_CONNECT_REQUEST,
            SYSTEM_CHANNEL,
        };
        let ladder = post_v3_ladder(None).expect("ladder");
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), Some(ladder));
        let address = peer(27_100);
        sessions.connect(address).expect("connect");
        let generation = sessions.peer_generation(address).expect("generation");
        for offset in 0..10_u16 {
            let mut payload = DEFAULT_WELCOME.to_vec();
            payload.resize(4 + usize::from(offset), 1);
            payload.push(SM_CONNECT_REQUEST);
            let record = MessageRecord::new(SYSTEM_CHANNEL, payload)
                .with_connecting()
                .with_sequence(0)
                .with_reliable_sequence(0xFFFF);
            let datagram = Datagram::new(
                Envelope::new(2 + offset, Compression::Plaintext),
                vec![record],
            )
            .encode()
            .expect("connect datagram");
            let outgoing = sessions.on_app_data(address, &datagram, CLOCK_MS);
            assert!(matches!(outgoing, Outgoing::Answered { .. }));
            let Outgoing::Answered {
                answer,
                v3_answered_now,
                ..
            } = outgoing
            else {
                return;
            };
            assert_eq!(answer.replies.len(), 1);
            assert!(!v3_answered_now);
            assert_eq!(sessions.peer_generation(address), Some(generation));
            assert!(sessions.peer_registration(address).is_none());
        }
        let outgoing = sessions.on_app_data(address, &hex_bytes(V3_REGISTRATION), CLOCK_MS + 100);
        assert!(matches!(outgoing, Outgoing::Answered { .. }));
        let Outgoing::Answered {
            answer,
            v3_answered_now,
            ..
        } = outgoing
        else {
            return;
        };
        assert!(v3_answered_now);
        assert_eq!(answer.replies.len(), 2);
        let first = sessions.peer_registration(address).expect("registration");
        assert_eq!(sessions.peer_generation(address), Some(generation));
        let outgoing = sessions.on_app_data(address, &hex_bytes(V3_REGISTRATION), CLOCK_MS + 200);
        assert!(matches!(outgoing, Outgoing::Answered { .. }));
        let Outgoing::Answered {
            v3_answered_now, ..
        } = outgoing
        else {
            return;
        };
        assert!(!v3_answered_now, "V3 answers once");
        assert_eq!(sessions.peer_registration(address), Some(first));
    }
}
