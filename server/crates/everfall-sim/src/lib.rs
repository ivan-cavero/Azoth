//! Objective state, client-reported state, and movement policy.
//!
//! This crate owns the world's objective bookkeeping, the reports the client
//! sends about itself, and the movement rules (plausibility, desync, correction).
//! It reads no file, opens no socket, and encodes no bytes: a change arrives as a
//! domain value and leaves as a [`Decision`]. That is the point of the boundary --
//! the game rules here cannot be welded to a wire layout, because this crate
//! cannot name one.
//!
//! Every bound below is the atlas's, not a guess:
//! `msg.objectives-update-tracked-objectives` states at most 8 tracked ids, and
//! `msg.objectives-set-objective-auto-pinning` states at most 36 pin flags.
//! Both cards are in `research/atlas/ontology/concepts/`. The three
//! client-reported families state no bound, so their rule is a state write.

mod client_state;
mod clock;
mod creature;
mod movement;
mod objectives;
mod world_state;

pub use crate::client_state::{ClientState, ScreenId};
pub use crate::clock::{CAPTURED_ORIGIN_NS, WorldClock};
pub use crate::creature::{
    TEST_CREATURE_SPEED_MPS, TEST_CREATURE_STAND_AGAIN_MS, TEST_CREATURE_STAND_MS,
    TEST_CREATURE_ZONE_RADIUS, TestCreature,
};
pub use crate::movement::{
    Authority, ConfigError, CorrectionAction, CorrectionDecision, CorrectionLimits,
    CorrectionPolicy, DesyncLimits, DesyncReport, DesyncTracker, LoadGate, LoadSignal,
    MovementLimits, MovementSimulator, MovementValidator, PlanarOffset, PlanarPoint,
    SimulationResult, Validation, Verdict,
};
pub use crate::objectives::{
    ActorId, Decision, Dropped, ObjectiveId, ObjectiveRequest, PIN_FLAG_LIMIT, Rejection, Sim,
    TRACKED_LIMIT, TrackedObjectives,
};
pub use crate::world_state::{PeerId, PeerView, WorldState};
