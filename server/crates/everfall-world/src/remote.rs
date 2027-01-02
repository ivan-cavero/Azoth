//! Remote-actor state template and presence messages.
//!
//! The record-90 fixture is the measured 16-fragment remote-player record in
//! `research/fixtures/wire/wire-fixtures.json` (`0x8a_T0x8_R.bin`). The
//! template decodes it through the partial remote state codec and puts the look of
//! our own player on it. Each rendered copy then gets the actor GUID, the player's
//! identity and the position. The unresolved fragments stay opaque runs with their measured extents.

use core::fmt;
use std::sync::Arc;

use everfall_sim::PlanarPoint;
use everfall_wire::generated::MsgClientAddEntry;
use everfall_wire::{
    Bundle, BundleError, POSITION_MAX, POSITION_MIN, PackedQuaternion, REMOTE_ACTOR_RECORD_ID,
    RemoteActorState, RemoteLook, SPAWN_BASELINE_EXTENTS, SequenceTime, SlayerLayer,
    SpawnBaselineState, WeaponSlot, WireError, typed_record,
};

use crate::animation::{Playing, Pose};
use crate::outfit::Outfit;

/// `ClientRemoveEntryMsg`, wire 0xa8: the removal counterpart of `0xa4`.
///
/// The body is the 16-byte actor GUID; measured in `research/findings/2026-10-25-complete-rung-map.md`.
pub const CLIENT_REMOVE_ENTRY_WIRE_ID: u32 = 0xa8;

/// A creature's health, name row, category and level for its Vitals state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CreatureVitals {
    /// Current health points, clamped to `max_health` when encoded.
    pub health: u16,
    /// Maximum health points.
    pub max_health: u16,
    /// Character level.
    pub level: u32,
    /// CRC32 of the lowercase vitals row id; selects the localized name.
    pub vitals_row: u32,
    /// CRC32 of the lowercase vitals category id.
    pub category: u32,
    /// Whether the creature died (vitalsData flag bit 0).
    pub dead: bool,
}

/// Who a remote player is and what it wears.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemotePlayer {
    /// Character UUID in RFC byte order.
    pub character_id: [u8; 16],
    /// The name drawn above the player.
    pub name: String,
    /// What it wears, or `None` for the captured clothes.
    pub outfit: Option<Outfit>,
    /// Body slice GUID, or `None` for the captured remote-player slice.
    pub slice_guid: Option<[u8; 16]>,
    /// Creature vitals, or `None` for a player's Vitals.
    pub vitals: Option<CreatureVitals>,
}

/// One presence change an observer needs from the authoritative world state.
#[derive(Debug, Clone, PartialEq)]
pub enum RemoteActorChange {
    /// The actor is visible at `position` (creation or movement update).
    Present {
        /// Actor GUID in wire order.
        actor: [u8; 16],
        /// Who the player is.
        player: Arc<RemotePlayer>,
        /// Where the actor stands.
        position: PlanarPoint,
        /// World height of the actor's feet, from its own client's camera.
        height: f32,
        /// What its body does.
        pose: Pose,
        /// The server time `position` and `pose` belong to.
        at_ms: u32,
    },
    /// The actor left AOI or disconnected; remove it from the observer.
    Absent {
        /// Actor GUID in wire order.
        actor: [u8; 16],
    },
}

impl RemoteActorChange {
    /// The actor this change is about, in wire order.
    #[must_use]
    pub const fn actor(&self) -> [u8; 16] {
        match self {
            Self::Present { actor, .. } | Self::Absent { actor } => *actor,
        }
    }
}

/// How far one layer of a pose has played.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerProgress {
    /// The `index` of the state in which the script state began. It must not change
    /// while that script state lasts: the client would start it again.
    pub state_began_index: u16,
    /// For how long the sequence has played, in seconds.
    pub seconds: f32,
}

/// One state of a remote actor, as one observer must receive it.
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteActorUpdate {
    /// Actor GUID in wire order.
    pub actor: [u8; 16],
    /// The slot of this observer's client that draws the actor. No two actors share one.
    pub interest_id: u16,
    /// Who the player is.
    pub player: Arc<RemotePlayer>,
    /// Authoritative wire-frame position.
    pub position: PlanarPoint,
    /// World height.
    pub height: f32,
    /// What its body does.
    pub pose: Pose,
    /// How many states of this actor the observer was sent before this one.
    pub index: u16,
    /// The layers of `pose`: the full body, the upper body and the aim pose.
    pub layers: [LayerProgress; 3],
    /// When this was so, in microseconds on the observer's own world clock. The client drops
    /// a state whose time is too far behind that clock.
    pub world_time_us: u64,
}

/// The decoded record-90 template used to render remote-actor state bundles.
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteActorTemplate {
    bundle: Bundle<RemoteActorState>,
}

/// Why a remote-actor template could not be loaded or rendered.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RemoteActorError {
    /// Bundle framing or a codec refused the bytes.
    Bundle(BundleError),
    /// The fixture did not contain exactly one record-90 record.
    RecordShape,
    /// The template has no actor-id fragment.
    MissingActor,
    /// The template has no player fragment.
    MissingPlayer,
    /// The template has no movement fragment.
    MissingMovement,
    /// A position was not finite or outside the measured world bounds.
    InvalidPosition,
}

impl From<BundleError> for RemoteActorError {
    fn from(source: BundleError) -> Self {
        Self::Bundle(source)
    }
}

impl fmt::Display for RemoteActorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bundle(source) => write!(f, "remote actor bundle: {source}"),
            Self::RecordShape => write!(f, "remote actor fixture is not one record 90"),
            Self::MissingActor => write!(f, "remote actor fixture has no actor id"),
            Self::MissingPlayer => write!(f, "remote actor fixture has no player"),
            Self::MissingMovement => write!(f, "remote actor fixture has no movement body"),
            Self::InvalidPosition => write!(f, "remote actor position is invalid"),
        }
    }
}

impl std::error::Error for RemoteActorError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Bundle(source) => Some(source),
            _ => None,
        }
    }
}

impl RemoteActorTemplate {
    /// Decode the measured record-90 fixture body, with the look of the player
    /// `spawn_baseline` belongs to.
    ///
    /// shortcut: every player has that one's body and level, because every player
    /// still spawns from the same baseline. Their outfits are their own.
    ///
    /// # Errors
    /// Returns an error when the fixture does not decode under the measured
    /// extents, does not carry one record 90, or lacks the actor/movement
    /// fragments.
    pub fn from_captured(body: &[u8], spawn_baseline: &[u8]) -> Result<Self, RemoteActorError> {
        let mut bundle = Bundle::<RemoteActorState>::decode(body, &RemoteActorState::EXTENTS)?;
        if bundle.records().len() != 1 || bundle.records()[0].record_id() != REMOTE_ACTOR_RECORD_ID
        {
            return Err(RemoteActorError::RecordShape);
        }
        let mut has_actor = false;
        let mut has_movement = false;
        for component in bundle.components() {
            has_actor |= component.gde_metadata().is_some();
            has_movement |= component.alc().is_some();
        }
        if !has_actor {
            return Err(RemoteActorError::MissingActor);
        }
        if !has_movement {
            return Err(RemoteActorError::MissingMovement);
        }
        let spawn = Bundle::<SpawnBaselineState>::decode(spawn_baseline, &SPAWN_BASELINE_EXTENTS)?;
        let look = RemoteLook::from_spawn_baseline(&spawn).map_err(BundleError::from)?;
        bundle.set_look(&look).map_err(BundleError::from)?;
        Ok(Self { bundle })
    }

    /// Render one remote-actor bundle with a fresh replication counter.
    ///
    /// State numbers continue from the captured one, because the opaque members
    /// may refer to it.
    ///
    /// # Errors
    /// Refuses an invalid coordinate or a template that lost a required
    /// component.
    pub fn render(
        &self,
        update: &RemoteActorUpdate,
        replication_seq: u64,
    ) -> Result<Bundle<RemoteActorState>, RemoteActorError> {
        let position = update.position;
        if !valid_position(position) || !update.height.is_finite() {
            return Err(RemoteActorError::InvalidPosition);
        }
        let mut bundle = self.bundle.clone().with_replication_seq(replication_seq);
        bundle.set_record_id(u64::from(update.interest_id));
        let custom_slice =
            prepare_custom_slice(&mut bundle, update.player.slice_guid, update.player.vitals);
        let mut has_actor = false;
        let mut has_player = false;
        let mut has_movement = false;
        for component in bundle.components_mut() {
            if let Some(gde) = component.gde_metadata_mut() {
                gde.set_actor_id(update.actor);
                if let Some(slice_guid) = update.player.slice_guid {
                    gde.set_slice_guid(slice_guid);
                }
                has_actor = true;
            }
            if let Some(player) = component.player_mut() {
                player.character_id = update.player.character_id;
                player.character_name.clone_from(&update.player.name);
                // Our players have no platform account. These are the values the
                // client gets for itself in the spawn baseline.
                player.platform_account_id = 0;
                player.platform_type = 1;
                has_player = true;
            }
            if let Some(paperdoll) = component.paperdoll_mut() {
                if let Some(outfit) = &update.player.outfit {
                    paperdoll.set_worn(&outfit.items, outfit.change);
                }
                let mut weapon = update.pose.weapon;
                weapon.with_shield = update.player.outfit.as_ref().is_some_and(|outfit| {
                    let [first, second] = outfit.takes_shield;
                    match weapon.slot {
                        WeaponSlot::First => first,
                        WeaponSlot::Second => second,
                    }
                });
                paperdoll.set_weapon(weapon);
            }
            if let Some(alc) = component.alc_mut() {
                alc.set_position(position.x, position.y, update.height);
                let first_id = alc.state_id();
                alc.set_state_id(first_id.wrapping_add(update.index));
                let pose = update.pose.checked_action().0;
                alc.set_rotation(PackedQuaternion::from_yaw(pose.yaw));
                alc.set_look_dir(PackedQuaternion::from_direction(pose.look.direction()));
                let layer = |playing: Playing, progress: LayerProgress| {
                    (
                        SlayerLayer {
                            state: Some(playing.state),
                            started: first_id.wrapping_add(progress.state_began_index),
                            sequence: playing.sequence,
                        },
                        SequenceTime::from_seconds(progress.seconds),
                    )
                };
                let [full_body, upper_body, aim] = update.layers;
                let (full_body, time) = layer(pose.full_body, full_body);
                alc.set_full_body(full_body, time);
                let (upper_body, time) = layer(pose.upper_body, upper_body);
                alc.set_upper_body(upper_body, time);
                if let Some(Playing {
                    state, sequence, ..
                }) = pose.aim
                {
                    let (aim_layer, time) = layer(
                        Playing {
                            state,
                            sequence,
                            ..pose.upper_body
                        },
                        aim,
                    );
                    alc.set_aim(aim_layer, time);
                } else {
                    alc.set_aim(
                        SlayerLayer {
                            state: None,
                            started: 0,
                            sequence: None,
                        },
                        SequenceTime::from_seconds(0.0),
                    );
                }
                alc.set_world_time_us(update.world_time_us);
                has_movement = true;
            }
        }
        if !has_actor {
            return Err(RemoteActorError::MissingActor);
        }
        if !has_player && !custom_slice {
            return Err(RemoteActorError::MissingPlayer);
        }
        if !has_movement && !custom_slice {
            return Err(RemoteActorError::MissingMovement);
        }
        Ok(bundle)
    }
}

/// The `ClientAddEntryMsg` record payload for one actor (wire `0xa4`).
///
/// Registers a remote actor with the client before its record-90 state bundle,
/// mirroring the local ladder's two `0xa4` rungs. Re-encoded through the card.
///
/// # Errors
/// Returns a wire error if the card or frame cannot be encoded.
pub fn client_add_entry_record(actor: [u8; 16]) -> Result<Vec<u8>, WireError> {
    let card = MsgClientAddEntry::decode(&actor)?;
    let mut body = Vec::new();
    card.encode(&mut body)?;
    typed_record(MsgClientAddEntry::WIRE_ID, &body)
}

/// The `ClientRemoveEntryMsg` record payload for one actor.
///
/// # Errors
/// Returns a wire error if the frame cannot be encoded.
pub fn client_remove_entry_record(actor: [u8; 16]) -> Result<Vec<u8>, WireError> {
    typed_record(CLIENT_REMOVE_ENTRY_WIRE_ID, &actor)
}

/// Group 0 of `VitalsComponentReplicatedState` for a creature: health, stamina, vitals
/// row/category ids and level. `vitalsData` flag 0 is dead; `healthChangeFlags` bit 0
/// updates the health bar over its head.
fn vitals_payload(vitals: &CreatureVitals) -> Vec<u8> {
    let max = vitals.max_health;
    let health = vitals.health.min(max);
    let mut out = Vec::with_capacity(56);
    out.extend_from_slice(&[0x01, 0xff]);
    out.extend_from_slice(&f32::from(health).to_be_bytes());
    out.extend_from_slice(&100.0_f32.to_be_bytes());
    out.extend_from_slice(&[
        u8::from(vitals.dead),
        0x0b,
        0x88,
        0x8b,
        0xd0,
        0x77,
        0x74,
        0x63,
        0xfd,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0xff,
    ]);
    out.push(1);
    out.extend_from_slice(&f32::from(max).to_be_bytes());
    out.extend_from_slice(&0_u16.to_be_bytes());
    out.extend_from_slice(&100.0_f32.to_be_bytes());
    out.push(0x4f);
    out.extend_from_slice(&0x5100_u16.to_be_bytes());
    out.extend_from_slice(&vitals.vitals_row.to_be_bytes());
    out.extend_from_slice(&vitals.category.to_be_bytes());
    out.extend_from_slice(&vitals.level.to_be_bytes());
    out.extend_from_slice(&max.to_be_bytes());
    out
}

/// Keep the slice and ALC state for a creature slice, on the slice's `ActionList` key.
///
/// The turkey slice's `ActionList` is key 2; the captured remote-player record has it at key 16.
fn prepare_custom_slice(
    bundle: &mut Bundle<RemoteActorState>,
    slice_guid: Option<[u8; 16]>,
    vitals: Option<CreatureVitals>,
) -> bool {
    let custom_slice = slice_guid.is_some();
    if custom_slice {
        bundle.retain_types(&[10, 11, 15]);
        bundle.set_key_of_type(11, 2);
        bundle.set_key_of_type(15, 5);
        if let Some(vitals) = vitals {
            bundle.set_run_of_type(15, &vitals_payload(&vitals));
        }
    }
    custom_slice
}

fn valid_position(position: PlanarPoint) -> bool {
    position.x.is_finite()
        && position.y.is_finite()
        && (POSITION_MIN..=POSITION_MAX).contains(&position.x)
        && (POSITION_MIN..=POSITION_MAX).contains(&position.y)
}
