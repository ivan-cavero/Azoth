//! The crate that owns the world process: wire in, decision out, state back out.
//!
//! This is the only place where a wire struct and a domain value meet. It
//! depends on [`everfall_sim`] and [`everfall_wire`]; neither depends on it, so
//! the game rules cannot see a byte layout and the codec cannot see a rule.
//!
//! It opens no socket. The atlas states that the Objectives family has no reply
//! message, so [`OBJECTIVES_REPLY_WIRE_ID`] is `None` and this world decides and
//! records instead of sending: the mapping from tracked IDs to replicated
//! state is still unknown. [`emitter`] refuses corrections based on counts alone.
//!
//! [`rep`] is the other direction: it turns one decrypted REP datagram into the
//! datagrams to answer with, which is what carries the client past registration.
//! It opens no socket either -- the DTLS loop owns the transport and hands it
//! bytes.
//!
//! [`ladder`] is what the server SENDS once the registration is accepted: the
//! `0x15d` heartbeat (then once a second), `0x40a`, `0x1be`, the
//! self-identification record, level info and the emitted state bundle, ordered
//! and paced as the capture and the reference send them. It, too, opens no
//! socket.

mod abilities;
mod animation;
mod body;
mod dispatcher;
pub mod emitter;
mod equip_load;
pub mod inventory;
pub mod ladder;
mod movement;
mod outfit;
#[cfg(test)]
mod owner_steps;
pub mod remote;
pub mod rep;
mod stamina;
mod weapon;

pub use crate::abilities::{
    AbilityState, AbilityTable, ActiveAction, CooldownRow, MasteryRank, MasteryTable, Refusal,
};
pub use crate::animation::{Look, Motion, Playing, Pose, SequenceTable, Way, Weapon};
pub use crate::body::Body;
pub use crate::dispatcher::{
    DecisionRecord, DispatchError, FrameError, OBJECTIVES_REPLY_WIRE_ID, World,
};
pub use crate::emitter::{Emission, EmitError, emit};
pub use crate::equip_load::EquipLoad;
pub use crate::inventory::{
    BACKPACK_PLACES, CAPTURED_CHANGE, Inventory, InventoryDecision, InventoryError,
    InventoryRecord, Stored,
};
pub use crate::ladder::{
    CapturedRungs, HEARTBEAT_OFFSET_MS, HEARTBEAT_PERIOD_MS, HEARTBEAT_TICK_STEP, Heartbeat,
    LadderError, PlannedRecord, PostV3Ladder, Rung,
};
pub use crate::movement::{MAX_PENDING_CLAIMS, PeerMovement, SUMMARY_PERIOD_MS};
pub use crate::outfit::{Outfit, Wardrobe};
pub use crate::remote::{
    CLIENT_REMOVE_ENTRY_WIRE_ID, CreatureVitals, LayerProgress, RemoteActorChange,
    RemoteActorError, RemoteActorTemplate, RemoteActorUpdate, RemotePlayer,
    client_remove_entry_record,
};
pub use crate::rep::{
    CONNECT_REPLY_COOLDOWN_MS, ConnectReply, InputObservation, MAX_CONNECT_REPLIES_BEFORE_V3,
    RECORD_HEAD_BYTES, REGISTRATION_REQUEST_WIRE_ID, REMOTE_ACTOR_LIMIT, ReceivedRecord,
    ReceivedVerdict, RepAnswer, RepError, RepParseError, RepRequest, RepSession, SERVER_VERSION,
    ack_window_first, handle_app_data, handle_app_data_reported,
};
pub use crate::weapon::WeaponKind;
pub use everfall_sim::{
    Authority, CorrectionAction, Decision, PeerId, PeerView, PlanarPoint,
    TEST_CREATURE_ZONE_RADIUS, TestCreature, WorldClock, WorldState,
};
pub use everfall_wire::{
    ACTION_LIST_INPUT_WIRE_ID, InputAction, InputActions, InputError, InputFrame, Item, ItemStack,
    MOVEMENT_FRAME_OFFSET, WireError,
};
