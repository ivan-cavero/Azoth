//! The transport boundary, and the one place wire and domain meet.
//!
//! One inbound channel-0 body comes in: it is decoded by [`everfall_wire`],
//! converted to an [`everfall_sim`] domain value, decided there, and reported as
//! a [`DecisionRecord`]. Nothing is encoded on the way out, because the atlas
//! says there is no reply to encode.

use core::fmt;

use everfall_sim::{ActorId, ClientState, Decision, ObjectiveId, ObjectiveRequest, ScreenId, Sim};
use everfall_wire::WireError;
use everfall_wire::generated::{
    MsgObjectivesNotifyOpenUiScreen, MsgObjectivesSetObjectiveAutoPinning,
    MsgObjectivesUpdateTrackedObjectives, MsgServerEquipItem,
    MsgTerritoryDetectorAttemptTerritoryUnlock,
};

/// The reply wire id for the Objectives family, which has none.
///
/// Both atlas cards state it in their own words --
/// `msg.objectives-update-tracked-objectives` and
/// `msg.objectives-set-objective-auto-pinning` read "The server changes the
/// objectives replicated state; the Objectives family has no reply for this
/// request" -- and `research/findings/2026-10-29-journal-contract-families.md` records the registry check
/// behind it (2026-10-14): the family's only client facets are
/// `OnObjectiveWarning` (0xd6b), `OnMilestoneCorrection` (0xefc),
/// `SetObjectiveInstanceDisabled` (0x1634) and a debug one, and none of them
/// hands state back. So the answer is a state change, never a message.
pub const OBJECTIVES_REPLY_WIRE_ID: Option<u32> = None;

/// Why a record payload did not carry a bounded actor frame.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum FrameError {
    /// The payload carried no bytes.
    Empty,
    /// The client container's length does not equal the bytes after its 8-byte head.
    LengthMismatch {
        /// The length carried in the container.
        declared: u32,
        /// The frame bytes actually present.
        actual: usize,
    },
    /// The client container's CRC-32 does not match the frame.
    CrcMismatch {
        /// The CRC carried in the container.
        declared: u32,
        /// The IEEE 802.3 reflected CRC-32 computed over the frame.
        computed: u32,
    },
    /// A frame's inner layout did not decode.
    Frame(WireError),
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("record payload is empty"),
            Self::LengthMismatch { declared, actual } => {
                write!(f, "container length {declared} != {actual} frame bytes")
            }
            Self::CrcMismatch { declared, computed } => {
                write!(f, "container crc {declared:#010x} != {computed:#010x}")
            }
            Self::Frame(source) => write!(f, "actor frame: {source}"),
        }
    }
}

impl std::error::Error for FrameError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Frame(source) => Some(source),
            Self::Empty | Self::LengthMismatch { .. } | Self::CrcMismatch { .. } => None,
        }
    }
}

/// An inbound record this world cannot turn into a decision.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DispatchError {
    /// The request names a different actor than the server assigned to this session.
    ActorMismatch,
    /// The record payload was not a bounded actor frame.
    InvalidFrame {
        /// Which framing rule failed.
        source: FrameError,
    },
    /// A wire id outside the families this world maps.
    UnsupportedWireId {
        /// The wire id that arrived.
        wire_id: u32,
    },
    /// The body did not match its Atlas card.
    Malformed {
        /// The wire id that arrived.
        wire_id: u32,
        /// Which field of the card the body broke.
        source: WireError,
    },
}

impl fmt::Display for DispatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ActorMismatch => f.write_str("request actor differs from session actor"),
            Self::InvalidFrame { source } => write!(f, "record frame: {source}"),
            Self::UnsupportedWireId { wire_id } => write!(f, "wire id {wire_id:#x} is not mapped"),
            Self::Malformed { wire_id, source } => {
                write!(f, "wire id {wire_id:#x} body: {source}")
            }
        }
    }
}

impl std::error::Error for DispatchError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::ActorMismatch | Self::UnsupportedWireId { .. } => None,
            Self::InvalidFrame { source } => Some(source),
            Self::Malformed { source, .. } => Some(source),
        }
    }
}

/// One decided request: who asked and what the world decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecisionRecord {
    /// The Atlas card that carried the request.
    pub card: &'static str,
    /// The sending facet's local id, kept so a reply could be addressed to it.
    pub facet_id: u64,
    /// The player the request names.
    pub actor: ActorId,
    /// The simulation's decision.
    pub decision: Decision,
}

/// The world process: it decodes, routes, decides, and records.
#[derive(Debug, Clone, Default)]
pub struct World {
    sim: Sim,
    client: ClientState,
}

impl World {
    /// A world whose objective definitions are `known`.
    pub fn new(known: impl IntoIterator<Item = ObjectiveId>) -> Self {
        Self {
            sim: Sim::new(known),
            client: ClientState::default(),
        }
    }

    /// The simulation this world drives.
    pub fn sim(&self) -> &Sim {
        &self.sim
    }

    /// The simulation this world drives, for a caller inside the process.
    pub fn sim_mut(&mut self) -> &mut Sim {
        &mut self.sim
    }

    /// The client-reported state this world holds.
    pub fn client_state(&self) -> &ClientState {
        &self.client
    }

    /// Route a request using the actor assigned by the server to this session.
    /// The caller must obtain this actor independently of the request body.
    ///
    /// # Errors
    /// Returns [`DispatchError::UnsupportedWireId`] for a family this world does
    /// not map, and [`DispatchError::Malformed`] when the body does not match
    /// its Atlas card. [`DispatchError::ActorMismatch`] leaves both actors unchanged.
    pub fn dispatch(
        &mut self,
        actor: ActorId,
        wire_id: u32,
        body: &[u8],
    ) -> Result<DecisionRecord, DispatchError> {
        match wire_id {
            MsgObjectivesUpdateTrackedObjectives::WIRE_ID => {
                let decoded = MsgObjectivesUpdateTrackedObjectives::decode(body)
                    .map_err(|source| DispatchError::Malformed { wire_id, source })?;
                check_actor(actor, decoded.local_actor_id_word0)?;
                let ids = decoded
                    .tracked_objective_ids
                    .into_iter()
                    .map(ObjectiveId::new)
                    .collect();
                let decision = self
                    .sim
                    .decide(actor, ObjectiveRequest::SetTrackedObjectives(ids));
                Ok(DecisionRecord {
                    card: MsgObjectivesUpdateTrackedObjectives::UID,
                    facet_id: decoded.local_facet_id,
                    actor,
                    decision,
                })
            }
            MsgObjectivesSetObjectiveAutoPinning::WIRE_ID => {
                let decoded = MsgObjectivesSetObjectiveAutoPinning::decode(body)
                    .map_err(|source| DispatchError::Malformed { wire_id, source })?;
                check_actor(actor, decoded.local_actor_id_word0)?;
                let decision = self.sim.decide(
                    actor,
                    ObjectiveRequest::SetAutoPinning(decoded.auto_pinning_flags),
                );
                Ok(DecisionRecord {
                    card: MsgObjectivesSetObjectiveAutoPinning::UID,
                    facet_id: decoded.local_facet_id,
                    actor,
                    decision,
                })
            }
            MsgServerEquipItem::WIRE_ID => {
                let decoded = MsgServerEquipItem::decode(body)
                    .map_err(|source| DispatchError::Malformed { wire_id, source })?;
                check_actor(actor, decoded.local_actor_id_word0)?;
                let decision = self.client.note_equip_request(actor);
                Ok(DecisionRecord {
                    card: MsgServerEquipItem::UID,
                    facet_id: decoded.local_facet_id,
                    actor,
                    decision,
                })
            }
            MsgObjectivesNotifyOpenUiScreen::WIRE_ID => {
                let decoded = MsgObjectivesNotifyOpenUiScreen::decode(body)
                    .map_err(|source| DispatchError::Malformed { wire_id, source })?;
                check_actor(actor, decoded.local_actor_id_word0)?;
                let decision = self
                    .client
                    .note_screen(actor, ScreenId::new(decoded.screen_id));
                Ok(DecisionRecord {
                    card: MsgObjectivesNotifyOpenUiScreen::UID,
                    facet_id: decoded.local_facet_id,
                    actor,
                    decision,
                })
            }
            MsgTerritoryDetectorAttemptTerritoryUnlock::WIRE_ID => {
                let decoded = MsgTerritoryDetectorAttemptTerritoryUnlock::decode(body)
                    .map_err(|source| DispatchError::Malformed { wire_id, source })?;
                check_actor(actor, decoded.local_actor_id_word0)?;
                let decision = self.client.note_unlock_attempt(actor);
                Ok(DecisionRecord {
                    card: MsgTerritoryDetectorAttemptTerritoryUnlock::UID,
                    facet_id: decoded.local_facet_id,
                    actor,
                    decision,
                })
            }
            other => Err(DispatchError::UnsupportedWireId { wire_id: other }),
        }
    }
}

pub(crate) fn check_actor(actor: ActorId, claimed_word0: u64) -> Result<(), DispatchError> {
    if actor.word0() != claimed_word0 {
        return Err(DispatchError::ActorMismatch);
    }
    Ok(())
}
