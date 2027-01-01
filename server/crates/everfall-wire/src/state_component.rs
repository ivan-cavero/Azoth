//! Which generated card owns which state type index.
//!
//! The bundle framing is generic: it asks [`StateComponent`] for its type indices
//! and its body, and never names a card itself. This module is the one place that
//! binds a recovered card to the number the client's registry resolves, so the
//! binding is stated once instead of being threaded through the framing.
//!
//! Each binding is the Atlas card's own, not a guess. The dispatcher
//! (`FUN_146af38c0`) reads the type-index varint, maps it to a 16-byte AZ id
//! through the flat table at `registry+0x40`, hashes that id through
//! `FUN_146166220` to the type's descriptor, and calls the descriptor facet's own
//! object at `+0x88` (writer) and `+0x90` (reader). For a replicated-state class
//! those two slots are the two-level presence-mask pair, so every binding here
//! resolves to a card whose body is `[group mask][member mask][members]`.
//!
//! Nine fragments of the local-player record are typed today:
//!
//! | key | type | card | writer / reader |
//! | --- | --- | --- | --- |
//! | 22 | 3857 | `codec.objectives-replicated-state` | `0x141728b30` / `0x1417b5080` |
//! | 19 | 3133 | `codec.entitlement-replicated-state` | `0x141728b30` / `0x1417b5080` |
//! | 74 | 5691 | `codec.transmog-replicated-state` | `0x141728b30` / `0x1417b5080` |
//! | 9 | 3935 | `codec.player-component-replicated-state` | `0x141728b30` / `0x1417b5080` |
//! | 55 | 4176 | `codec.social-replicated-state` | `0x141728b30` / `0x1417b5080` |
//! | 44 | 4236 | `codec.status-effects-component-replicated-state` | `0x141728b30` / `0x1417b5080` |
//! | 73 | 5606 | `codec.seasons-rewards-tracked-stat-replicated-state` | `0x141728b30` / `0x1417b5080` |
//! | 72 | 5485 | `codec.seasons-rewards-replicated-state` | `0x141728b30` / `0x1417b5080` |
//! | 16 | 11 | `codec.alc-replicated-state` | `0x142a3f120` / `0x142a44650` |
//!
//! The eight shared classes use the generic mask pair because the pair belongs to
//! the replicated-state container base, not to a specific component. What differs
//! per component is the registered member list its constructor builds. ALC uses its
//! OWN pair because its member mask is a wide prefix-varint bitmask, not the shared
//! seven-bit continuation sequence.

use crate::alc_pose::{PackedQuaternion, SequenceTime, SlayerLayer};
use crate::framing::{Reader, WireError, Writer};
use crate::generated::{
    CodecAlcReplicatedState, CodecContainerComponentReplicatedState,
    CodecEntitlementReplicatedState, CodecObjectivesReplicatedState, CodecPaperdollOwnerState,
    CodecPlayerComponentReplicatedState, CodecRemotePlayerIdentity, CodecRemotePlayerLevel,
    CodecRemotePlayerPaperdoll, CodecSeasonsRewardsReplicatedState,
    CodecSeasonsRewardsTrackedStatReplicatedState, CodecSocialReplicatedState,
    CodecStatusEffectsComponentReplicatedState, CodecTransmogReplicatedState,
};
use crate::opaque::Opaque;
use crate::state_bundle::{FragmentExtent, StateComponent};
use crate::world_height::{height_from_wire, height_to_wire};

impl StateComponent for CodecObjectivesReplicatedState {
    const UID: &'static str = "codec.objectives-replicated-state";

    /// `wire-type:3857`, the alias the card itself states.
    fn type_indices() -> &'static [u64] {
        &[Self::OBJECTIVES_TYPE_INDEX]
    }

    fn type_index(&self) -> u64 {
        Self::OBJECTIVES_TYPE_INDEX
    }

    fn read_body(type_index: u64, reader: &mut Reader<'_>) -> Result<Self, WireError> {
        check(type_index, Self::OBJECTIVES_TYPE_INDEX)?;
        Self::read_from(reader)
    }

    fn write_body(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        self.write_to(writer)
    }
}

impl CodecObjectivesReplicatedState {
    /// `wire-type:3857`: the objectives replicated state, fragment key 22.
    pub const OBJECTIVES_TYPE_INDEX: u64 = 3857;
}

impl StateComponent for CodecEntitlementReplicatedState {
    const UID: &'static str = "codec.entitlement-replicated-state";

    /// `wire-type:3133`, the alias the card itself states.
    fn type_indices() -> &'static [u64] {
        &[Self::ENTITLEMENT_TYPE_INDEX]
    }

    fn type_index(&self) -> u64 {
        Self::ENTITLEMENT_TYPE_INDEX
    }

    fn read_body(type_index: u64, reader: &mut Reader<'_>) -> Result<Self, WireError> {
        check(type_index, Self::ENTITLEMENT_TYPE_INDEX)?;
        Self::read_from(reader)
    }

    fn write_body(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        self.write_to(writer)
    }
}

impl CodecEntitlementReplicatedState {
    /// `wire-type:3133`: the entitlement replicated state, fragment key 19.
    pub const ENTITLEMENT_TYPE_INDEX: u64 = 3133;
}

impl StateComponent for CodecTransmogReplicatedState {
    const UID: &'static str = "codec.transmog-replicated-state";

    /// `wire-type:5691`, the alias the card itself states.
    fn type_indices() -> &'static [u64] {
        &[Self::TRANSMOG_TYPE_INDEX]
    }

    fn type_index(&self) -> u64 {
        Self::TRANSMOG_TYPE_INDEX
    }

    fn read_body(type_index: u64, reader: &mut Reader<'_>) -> Result<Self, WireError> {
        check(type_index, Self::TRANSMOG_TYPE_INDEX)?;
        Self::read_from(reader)
    }

    fn write_body(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        self.write_to(writer)
    }
}

impl CodecTransmogReplicatedState {
    /// `wire-type:5691`: the transmog replicated state, fragment key 74.
    pub const TRANSMOG_TYPE_INDEX: u64 = 5691;
}

impl StateComponent for CodecPlayerComponentReplicatedState {
    const UID: &'static str = "codec.player-component-replicated-state";

    /// `wire-type:3935`, the alias the card itself states.
    fn type_indices() -> &'static [u64] {
        &[Self::PLAYER_TYPE_INDEX]
    }

    fn type_index(&self) -> u64 {
        Self::PLAYER_TYPE_INDEX
    }

    fn read_body(type_index: u64, reader: &mut Reader<'_>) -> Result<Self, WireError> {
        check(type_index, Self::PLAYER_TYPE_INDEX)?;
        Self::read_from(reader)
    }

    fn write_body(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        self.write_to(writer)
    }
}

impl CodecPlayerComponentReplicatedState {
    /// `wire-type:3935`: the player replicated state, fragment key 9.
    pub const PLAYER_TYPE_INDEX: u64 = 3935;
}

impl StateComponent for CodecSocialReplicatedState {
    const UID: &'static str = "codec.social-replicated-state";

    /// `wire-type:4176`, the alias the card itself states.
    fn type_indices() -> &'static [u64] {
        &[Self::SOCIAL_TYPE_INDEX]
    }

    fn type_index(&self) -> u64 {
        Self::SOCIAL_TYPE_INDEX
    }

    fn read_body(type_index: u64, reader: &mut Reader<'_>) -> Result<Self, WireError> {
        check(type_index, Self::SOCIAL_TYPE_INDEX)?;
        Self::read_from(reader)
    }

    fn write_body(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        self.write_to(writer)
    }
}

impl CodecSocialReplicatedState {
    /// `wire-type:4176`: the social replicated state, fragment key 55.
    pub const SOCIAL_TYPE_INDEX: u64 = 4176;
}

impl StateComponent for CodecStatusEffectsComponentReplicatedState {
    const UID: &'static str = "codec.status-effects-component-replicated-state";

    /// `wire-type:4236`, the alias the card itself states.
    fn type_indices() -> &'static [u64] {
        &[Self::STATUS_EFFECTS_TYPE_INDEX]
    }

    fn type_index(&self) -> u64 {
        Self::STATUS_EFFECTS_TYPE_INDEX
    }

    fn read_body(type_index: u64, reader: &mut Reader<'_>) -> Result<Self, WireError> {
        check(type_index, Self::STATUS_EFFECTS_TYPE_INDEX)?;
        Self::read_from(reader)
    }

    fn write_body(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        self.write_to(writer)
    }
}

impl CodecStatusEffectsComponentReplicatedState {
    /// `wire-type:4236`: the status-effects replicated state, fragment key 44.
    pub const STATUS_EFFECTS_TYPE_INDEX: u64 = 4236;
}

impl StateComponent for CodecSeasonsRewardsTrackedStatReplicatedState {
    const UID: &'static str = "codec.seasons-rewards-tracked-stat-replicated-state";

    /// `wire-type:5606`, the alias the card itself states.
    fn type_indices() -> &'static [u64] {
        &[Self::SEASONS_REWARDS_TRACKED_STAT_TYPE_INDEX]
    }

    fn type_index(&self) -> u64 {
        Self::SEASONS_REWARDS_TRACKED_STAT_TYPE_INDEX
    }

    fn read_body(type_index: u64, reader: &mut Reader<'_>) -> Result<Self, WireError> {
        check(type_index, Self::SEASONS_REWARDS_TRACKED_STAT_TYPE_INDEX)?;
        Self::read_from(reader)
    }

    fn write_body(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        self.write_to(writer)
    }
}

impl CodecSeasonsRewardsTrackedStatReplicatedState {
    /// `wire-type:5606`: the tracked-stat replicated state, fragment key 73.
    pub const SEASONS_REWARDS_TRACKED_STAT_TYPE_INDEX: u64 = 5606;
}

impl StateComponent for CodecSeasonsRewardsReplicatedState {
    const UID: &'static str = "codec.seasons-rewards-replicated-state";

    /// `wire-type:5485`, the alias the card itself states.
    fn type_indices() -> &'static [u64] {
        &[Self::SEASONS_REWARDS_TYPE_INDEX]
    }

    fn type_index(&self) -> u64 {
        Self::SEASONS_REWARDS_TYPE_INDEX
    }

    fn read_body(type_index: u64, reader: &mut Reader<'_>) -> Result<Self, WireError> {
        check(type_index, Self::SEASONS_REWARDS_TYPE_INDEX)?;
        Self::read_from(reader)
    }

    fn write_body(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        self.write_to(writer)
    }
}

impl CodecSeasonsRewardsReplicatedState {
    /// `wire-type:5485`: the seasons-rewards replicated state, fragment key 72.
    pub const SEASONS_REWARDS_TYPE_INDEX: u64 = 5485;
}

impl StateComponent for CodecAlcReplicatedState {
    const UID: &'static str = "codec.alc-replicated-state";

    /// `wire-type:11`, the alias the card itself states.
    fn type_indices() -> &'static [u64] {
        &[Self::ALC_TYPE_INDEX]
    }

    fn type_index(&self) -> u64 {
        Self::ALC_TYPE_INDEX
    }

    fn read_body(type_index: u64, reader: &mut Reader<'_>) -> Result<Self, WireError> {
        check(type_index, Self::ALC_TYPE_INDEX)?;
        Self::read_from(reader)
    }

    fn write_body(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        self.write_to(writer)
    }
}

impl CodecAlcReplicatedState {
    /// `wire-type:11`: the ALC replicated state, fragment key 16.
    pub const ALC_TYPE_INDEX: u64 = 11;
}

impl StateComponent for CodecContainerComponentReplicatedState {
    const UID: &'static str = "codec.container-component-replicated-state";

    fn type_indices() -> &'static [u64] {
        &[Self::CONTAINER_TYPE_INDEX]
    }

    fn type_index(&self) -> u64 {
        Self::CONTAINER_TYPE_INDEX
    }

    fn read_body(type_index: u64, reader: &mut Reader<'_>) -> Result<Self, WireError> {
        check(type_index, Self::CONTAINER_TYPE_INDEX)?;
        Self::read_from(reader)
    }

    fn write_body(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        self.write_to(writer)
    }
}

impl StateComponent for CodecPaperdollOwnerState {
    const UID: &'static str = "codec.paperdoll-owner-state";

    fn type_indices() -> &'static [u64] {
        &[Self::OWNER_PAPERDOLL_TYPE_INDEX]
    }

    fn type_index(&self) -> u64 {
        Self::OWNER_PAPERDOLL_TYPE_INDEX
    }

    fn read_body(type_index: u64, reader: &mut Reader<'_>) -> Result<Self, WireError> {
        check(type_index, Self::OWNER_PAPERDOLL_TYPE_INDEX)?;
        Self::read_from(reader)
    }

    fn write_body(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        self.write_to(writer)
    }
}

impl CodecPaperdollOwnerState {
    /// `wire-type:3183`: the owner's own paperdoll state, fragment key 62.
    pub const OWNER_PAPERDOLL_TYPE_INDEX: u64 = 3183;
}

impl CodecContainerComponentReplicatedState {
    /// `wire-type:1755`: the backpack's replicated state. Fragment key 61 in the spawn
    /// baseline; key 76 shares this type index with a different, 7-byte shape that is NOT
    /// this card's (see the card's own note), so a family carrying this index must bind it
    /// to its key through [`StateComponent::recognizes`] rather than the index alone.
    pub const CONTAINER_TYPE_INDEX: u64 = 1755;
}

/// The eleven type indices the local-player record carries a layout for, ascending.
const LOCAL_PLAYER_TYPE_INDICES: [u64; 11] = [
    CodecAlcReplicatedState::ALC_TYPE_INDEX,
    CodecContainerComponentReplicatedState::CONTAINER_TYPE_INDEX,
    CodecEntitlementReplicatedState::ENTITLEMENT_TYPE_INDEX,
    CodecObjectivesReplicatedState::OBJECTIVES_TYPE_INDEX,
    CodecPaperdollOwnerState::OWNER_PAPERDOLL_TYPE_INDEX,
    CodecPlayerComponentReplicatedState::PLAYER_TYPE_INDEX,
    CodecSocialReplicatedState::SOCIAL_TYPE_INDEX,
    CodecStatusEffectsComponentReplicatedState::STATUS_EFFECTS_TYPE_INDEX,
    CodecSeasonsRewardsReplicatedState::SEASONS_REWARDS_TYPE_INDEX,
    CodecSeasonsRewardsTrackedStatReplicatedState::SEASONS_REWARDS_TRACKED_STAT_TYPE_INDEX,
    CodecTransmogReplicatedState::TRANSMOG_TYPE_INDEX,
];

/// The replicated state of the local-player record, one variant per typed fragment.
///
/// The bundle is one record with one fragment per component slot, so a bundle
/// whose fragments are typed has more than one payload type. This enum is that
/// set: it is the frame's type parameter, and each variant delegates to the card
/// the fragment's type index binds.
#[derive(Debug, Clone, PartialEq)]
pub enum LocalPlayerState {
    /// Fragment key 16, type index 11.
    Alc(CodecAlcReplicatedState),
    /// Fragment key 61, type index 1755: the live backpack. Not measured on a record-1
    /// bundle; the key follows the spawn baseline's, since the ALC component's key (16)
    /// matches between [`LocalPlayerState`] and [`RemoteActorState`] too, so this family's
    /// own key for a shared component slot is stable across record kinds.
    Backpack(Box<CodecContainerComponentReplicatedState>),
    /// Fragment key 19, type index 3133.
    Entitlement(CodecEntitlementReplicatedState),
    /// Fragment key 22, type index 3857.
    Objectives(CodecObjectivesReplicatedState),
    /// Fragment key 62, type index 3183: the live owner paperdoll. Not measured on a
    /// record-1 bundle; see [`Self::Backpack`]'s note on the key.
    Paperdoll(Box<CodecPaperdollOwnerState>),
    /// Fragment key 9, type index 3935.
    Player(CodecPlayerComponentReplicatedState),
    /// Fragment key 55, type index 4176.
    Social(CodecSocialReplicatedState),
    /// Fragment key 44, type index 4236.
    StatusEffects(CodecStatusEffectsComponentReplicatedState),
    /// Fragment key 72, type index 5485.
    SeasonsRewards(CodecSeasonsRewardsReplicatedState),
    /// Fragment key 73, type index 5606.
    SeasonsRewardsTrackedStat(CodecSeasonsRewardsTrackedStatReplicatedState),
    /// Fragment key 74, type index 5691.
    Transmog(CodecTransmogReplicatedState),
}

impl LocalPlayerState {
    /// The ALC component, if this fragment carries it.
    pub const fn alc(&self) -> Option<&CodecAlcReplicatedState> {
        match self {
            Self::Alc(value) => Some(value),
            Self::Backpack(_)
            | Self::Entitlement(_)
            | Self::Objectives(_)
            | Self::Paperdoll(_)
            | Self::Player(_)
            | Self::Social(_)
            | Self::StatusEffects(_)
            | Self::SeasonsRewards(_)
            | Self::SeasonsRewardsTrackedStat(_)
            | Self::Transmog(_) => None,
        }
    }

    /// The objectives component, if this fragment carries it.
    pub const fn objectives(&self) -> Option<&CodecObjectivesReplicatedState> {
        match self {
            Self::Objectives(value) => Some(value),
            Self::Alc(_)
            | Self::Backpack(_)
            | Self::Entitlement(_)
            | Self::Paperdoll(_)
            | Self::Player(_)
            | Self::Social(_)
            | Self::StatusEffects(_)
            | Self::SeasonsRewards(_)
            | Self::SeasonsRewardsTrackedStat(_)
            | Self::Transmog(_) => None,
        }
    }

    /// The objectives component, mutably, if this fragment carries it.
    pub fn objectives_mut(&mut self) -> Option<&mut CodecObjectivesReplicatedState> {
        match self {
            Self::Objectives(value) => Some(value),
            Self::Alc(_)
            | Self::Backpack(_)
            | Self::Entitlement(_)
            | Self::Paperdoll(_)
            | Self::Player(_)
            | Self::Social(_)
            | Self::StatusEffects(_)
            | Self::SeasonsRewards(_)
            | Self::SeasonsRewardsTrackedStat(_)
            | Self::Transmog(_) => None,
        }
    }

    /// The entitlement component, if this fragment carries it.
    pub const fn entitlement(&self) -> Option<&CodecEntitlementReplicatedState> {
        match self {
            Self::Entitlement(value) => Some(value),
            Self::Alc(_)
            | Self::Backpack(_)
            | Self::Objectives(_)
            | Self::Paperdoll(_)
            | Self::Player(_)
            | Self::Social(_)
            | Self::StatusEffects(_)
            | Self::SeasonsRewards(_)
            | Self::SeasonsRewardsTrackedStat(_)
            | Self::Transmog(_) => None,
        }
    }

    /// The player component, if this fragment carries it.
    pub const fn player(&self) -> Option<&CodecPlayerComponentReplicatedState> {
        match self {
            Self::Player(value) => Some(value),
            Self::Alc(_)
            | Self::Backpack(_)
            | Self::Entitlement(_)
            | Self::Objectives(_)
            | Self::Paperdoll(_)
            | Self::Social(_)
            | Self::StatusEffects(_)
            | Self::SeasonsRewards(_)
            | Self::SeasonsRewardsTrackedStat(_)
            | Self::Transmog(_) => None,
        }
    }

    /// The social component, if this fragment carries it.
    pub const fn social(&self) -> Option<&CodecSocialReplicatedState> {
        match self {
            Self::Social(value) => Some(value),
            Self::Alc(_)
            | Self::Backpack(_)
            | Self::Entitlement(_)
            | Self::Objectives(_)
            | Self::Paperdoll(_)
            | Self::Player(_)
            | Self::StatusEffects(_)
            | Self::SeasonsRewards(_)
            | Self::SeasonsRewardsTrackedStat(_)
            | Self::Transmog(_) => None,
        }
    }

    /// The status-effects component, if this fragment carries it.
    pub const fn status_effects(&self) -> Option<&CodecStatusEffectsComponentReplicatedState> {
        match self {
            Self::StatusEffects(value) => Some(value),
            Self::Alc(_)
            | Self::Backpack(_)
            | Self::Entitlement(_)
            | Self::Objectives(_)
            | Self::Paperdoll(_)
            | Self::Player(_)
            | Self::Social(_)
            | Self::SeasonsRewards(_)
            | Self::SeasonsRewardsTrackedStat(_)
            | Self::Transmog(_) => None,
        }
    }

    /// The seasons-rewards component, if this fragment carries it.
    pub const fn seasons_rewards(&self) -> Option<&CodecSeasonsRewardsReplicatedState> {
        match self {
            Self::SeasonsRewards(value) => Some(value),
            Self::Alc(_)
            | Self::Backpack(_)
            | Self::Entitlement(_)
            | Self::Objectives(_)
            | Self::Paperdoll(_)
            | Self::Player(_)
            | Self::Social(_)
            | Self::StatusEffects(_)
            | Self::SeasonsRewardsTrackedStat(_)
            | Self::Transmog(_) => None,
        }
    }

    /// The transmog component, if this fragment carries it.
    pub const fn transmog(&self) -> Option<&CodecTransmogReplicatedState> {
        match self {
            Self::Transmog(value) => Some(value),
            Self::Alc(_)
            | Self::Backpack(_)
            | Self::Entitlement(_)
            | Self::Objectives(_)
            | Self::Paperdoll(_)
            | Self::Player(_)
            | Self::Social(_)
            | Self::StatusEffects(_)
            | Self::SeasonsRewards(_)
            | Self::SeasonsRewardsTrackedStat(_) => None,
        }
    }

    /// The live backpack, if this fragment carries it.
    pub fn backpack(&self) -> Option<&CodecContainerComponentReplicatedState> {
        match self {
            Self::Backpack(value) => Some(value.as_ref()),
            Self::Alc(_)
            | Self::Entitlement(_)
            | Self::Objectives(_)
            | Self::Paperdoll(_)
            | Self::Player(_)
            | Self::Social(_)
            | Self::StatusEffects(_)
            | Self::SeasonsRewards(_)
            | Self::SeasonsRewardsTrackedStat(_)
            | Self::Transmog(_) => None,
        }
    }

    /// The live backpack, mutably, if this fragment carries it.
    pub fn backpack_mut(&mut self) -> Option<&mut CodecContainerComponentReplicatedState> {
        match self {
            Self::Backpack(value) => Some(value.as_mut()),
            Self::Alc(_)
            | Self::Entitlement(_)
            | Self::Objectives(_)
            | Self::Paperdoll(_)
            | Self::Player(_)
            | Self::Social(_)
            | Self::StatusEffects(_)
            | Self::SeasonsRewards(_)
            | Self::SeasonsRewardsTrackedStat(_)
            | Self::Transmog(_) => None,
        }
    }

    /// The live owner paperdoll, if this fragment carries it.
    pub fn paperdoll(&self) -> Option<&CodecPaperdollOwnerState> {
        match self {
            Self::Paperdoll(value) => Some(value.as_ref()),
            Self::Alc(_)
            | Self::Backpack(_)
            | Self::Entitlement(_)
            | Self::Objectives(_)
            | Self::Player(_)
            | Self::Social(_)
            | Self::StatusEffects(_)
            | Self::SeasonsRewards(_)
            | Self::SeasonsRewardsTrackedStat(_)
            | Self::Transmog(_) => None,
        }
    }

    /// The live owner paperdoll, mutably, if this fragment carries it.
    pub fn paperdoll_mut(&mut self) -> Option<&mut CodecPaperdollOwnerState> {
        match self {
            Self::Paperdoll(value) => Some(value.as_mut()),
            Self::Alc(_)
            | Self::Backpack(_)
            | Self::Entitlement(_)
            | Self::Objectives(_)
            | Self::Player(_)
            | Self::Social(_)
            | Self::StatusEffects(_)
            | Self::SeasonsRewards(_)
            | Self::SeasonsRewardsTrackedStat(_)
            | Self::Transmog(_) => None,
        }
    }
}

impl LocalPlayerState {
    /// Fragment key 61, the live backpack; see [`Self::Backpack`]'s own note.
    pub(crate) const BACKPACK_FRAGMENT_KEY: u64 = 61;
    /// Fragment key 62, the live owner paperdoll; see [`Self::Paperdoll`]'s own note.
    pub(crate) const PAPERDOLL_FRAGMENT_KEY: u64 = 62;
}

impl StateComponent for LocalPlayerState {
    /// Not a card id: the bundle envelope is framing, not a card, so the family is
    /// tagged with the field it belongs to.
    const UID: &'static str = "envelope.state-bundle.local-player";

    fn type_indices() -> &'static [u64] {
        &LOCAL_PLAYER_TYPE_INDICES
    }

    fn recognizes(key: u64, type_index: u64) -> bool {
        if type_index == CodecContainerComponentReplicatedState::CONTAINER_TYPE_INDEX {
            return key == Self::BACKPACK_FRAGMENT_KEY;
        }
        Self::type_indices().contains(&type_index)
    }

    fn type_index(&self) -> u64 {
        match self {
            Self::Alc(_) => CodecAlcReplicatedState::ALC_TYPE_INDEX,
            Self::Backpack(_) => CodecContainerComponentReplicatedState::CONTAINER_TYPE_INDEX,
            Self::Entitlement(_) => CodecEntitlementReplicatedState::ENTITLEMENT_TYPE_INDEX,
            Self::Objectives(_) => CodecObjectivesReplicatedState::OBJECTIVES_TYPE_INDEX,
            Self::Paperdoll(_) => CodecPaperdollOwnerState::OWNER_PAPERDOLL_TYPE_INDEX,
            Self::Player(_) => CodecPlayerComponentReplicatedState::PLAYER_TYPE_INDEX,
            Self::Social(_) => CodecSocialReplicatedState::SOCIAL_TYPE_INDEX,
            Self::StatusEffects(_) => {
                CodecStatusEffectsComponentReplicatedState::STATUS_EFFECTS_TYPE_INDEX
            }
            Self::SeasonsRewards(_) => CodecSeasonsRewardsReplicatedState::SEASONS_REWARDS_TYPE_INDEX,
            Self::SeasonsRewardsTrackedStat(_) => {
                CodecSeasonsRewardsTrackedStatReplicatedState::SEASONS_REWARDS_TRACKED_STAT_TYPE_INDEX
            }
            Self::Transmog(_) => CodecTransmogReplicatedState::TRANSMOG_TYPE_INDEX,
        }
    }

    fn read_body(type_index: u64, reader: &mut Reader<'_>) -> Result<Self, WireError> {
        match type_index {
            CodecAlcReplicatedState::ALC_TYPE_INDEX => {
                Ok(Self::Alc(CodecAlcReplicatedState::read_from(reader)?))
            }
            CodecContainerComponentReplicatedState::CONTAINER_TYPE_INDEX => Ok(Self::Backpack(
                Box::new(CodecContainerComponentReplicatedState::read_from(reader)?),
            )),
            CodecEntitlementReplicatedState::ENTITLEMENT_TYPE_INDEX => Ok(Self::Entitlement(
                CodecEntitlementReplicatedState::read_from(reader)?,
            )),
            CodecObjectivesReplicatedState::OBJECTIVES_TYPE_INDEX => Ok(Self::Objectives(
                CodecObjectivesReplicatedState::read_from(reader)?,
            )),
            CodecPaperdollOwnerState::OWNER_PAPERDOLL_TYPE_INDEX => Ok(Self::Paperdoll(
                Box::new(CodecPaperdollOwnerState::read_from(reader)?),
            )),
            CodecPlayerComponentReplicatedState::PLAYER_TYPE_INDEX => Ok(Self::Player(
                CodecPlayerComponentReplicatedState::read_from(reader)?,
            )),
            CodecSocialReplicatedState::SOCIAL_TYPE_INDEX => {
                Ok(Self::Social(CodecSocialReplicatedState::read_from(reader)?))
            }
            CodecStatusEffectsComponentReplicatedState::STATUS_EFFECTS_TYPE_INDEX => {
                Ok(Self::StatusEffects(
                    CodecStatusEffectsComponentReplicatedState::read_from(reader)?,
                ))
            }
            CodecSeasonsRewardsReplicatedState::SEASONS_REWARDS_TYPE_INDEX => Ok(
                Self::SeasonsRewards(CodecSeasonsRewardsReplicatedState::read_from(reader)?),
            ),
            CodecSeasonsRewardsTrackedStatReplicatedState::SEASONS_REWARDS_TRACKED_STAT_TYPE_INDEX => {
                Ok(Self::SeasonsRewardsTrackedStat(
                    CodecSeasonsRewardsTrackedStatReplicatedState::read_from(reader)?,
                ))
            }
            CodecTransmogReplicatedState::TRANSMOG_TYPE_INDEX => Ok(Self::Transmog(
                CodecTransmogReplicatedState::read_from(reader)?,
            )),
            other => Err(WireError::UnsupportedType { type_index: other }),
        }
    }

    fn write_body(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        match self {
            Self::Alc(value) => value.write_to(writer),
            Self::Backpack(value) => value.write_to(writer),
            Self::Entitlement(value) => value.write_to(writer),
            Self::Objectives(value) => value.write_to(writer),
            Self::Paperdoll(value) => value.write_to(writer),
            Self::Player(value) => value.write_to(writer),
            Self::Social(value) => value.write_to(writer),
            Self::StatusEffects(value) => value.write_to(writer),
            Self::SeasonsRewards(value) => value.write_to(writer),
            Self::SeasonsRewardsTrackedStat(value) => value.write_to(writer),
            Self::Transmog(value) => value.write_to(writer),
        }
    }
}

/// Refuse a type index the caller already knows is not this card's.
///
/// A single-card impl is reached through [`StateComponent::type_indices`], so the
/// index always matches; stating the refusal keeps the impl total, and keeps a
/// hand-written `read_body` call honest instead of silently reading the body as
/// the wrong card.
///
/// # Errors
/// Returns [`WireError::UnsupportedType`] when `found` is not `expected`.
fn check(found: u64, expected: u64) -> Result<(), WireError> {
    if found == expected {
        Ok(())
    } else {
        Err(WireError::UnsupportedType { type_index: found })
    }
}

/// The 48 measured fragment extents of the spawn baseline record.
///
/// Copied from `research/derived/spawn-fragments.json` (client build SHA-256
/// `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`):
/// record id 1, 48 fragments, 46,393 payload bytes. The library cannot read the
/// JSON, so the widths live here as a constant and the spawn test checks it
/// against the fixture.
pub const SPAWN_BASELINE_EXTENTS: [FragmentExtent; 48] = [
    FragmentExtent {
        key: 71,
        type_index: 4878,
        payload_len: 20,
    },
    FragmentExtent {
        key: 10,
        type_index: 3829,
        payload_len: 143,
    },
    FragmentExtent {
        key: 27,
        type_index: 129,
        payload_len: 106,
    },
    FragmentExtent {
        key: 31,
        type_index: 1927,
        payload_len: 37,
    },
    FragmentExtent {
        key: 45,
        type_index: 2932,
        payload_len: 5910,
    },
    FragmentExtent {
        key: 56,
        type_index: 3147,
        payload_len: 11,
    },
    FragmentExtent {
        key: 12,
        type_index: 1195,
        payload_len: 25,
    },
    FragmentExtent {
        key: 76,
        type_index: 1755,
        payload_len: 7,
    },
    FragmentExtent {
        key: 67,
        type_index: 3681,
        payload_len: 4751,
    },
    FragmentExtent {
        key: 51,
        type_index: 1994,
        payload_len: 44,
    },
    FragmentExtent {
        key: 55,
        type_index: 4176,
        payload_len: 12,
    },
    FragmentExtent {
        key: 43,
        type_index: 1525,
        payload_len: 529,
    },
    FragmentExtent {
        key: 50,
        type_index: 4321,
        payload_len: 14,
    },
    FragmentExtent {
        key: 60,
        type_index: 3786,
        payload_len: 10,
    },
    FragmentExtent {
        key: 19,
        type_index: 3133,
        payload_len: 12,
    },
    FragmentExtent {
        key: 41,
        type_index: 15,
        payload_len: 67,
    },
    FragmentExtent {
        key: 9,
        type_index: 3935,
        payload_len: 88,
    },
    FragmentExtent {
        key: 35,
        type_index: 3765,
        payload_len: 18,
    },
    FragmentExtent {
        key: 13,
        type_index: 603,
        payload_len: 3,
    },
    FragmentExtent {
        key: 77,
        type_index: 2938,
        payload_len: 650,
    },
    FragmentExtent {
        key: 29,
        type_index: 6234,
        payload_len: 10,
    },
    FragmentExtent {
        key: 61,
        type_index: 1755,
        payload_len: 17173,
    },
    FragmentExtent {
        key: 0,
        type_index: 10,
        payload_len: 38,
    },
    FragmentExtent {
        key: 74,
        type_index: 5691,
        payload_len: 1379,
    },
    FragmentExtent {
        key: 42,
        type_index: 4297,
        payload_len: 26,
    },
    FragmentExtent {
        key: 47,
        type_index: 1652,
        payload_len: 18,
    },
    FragmentExtent {
        key: 39,
        type_index: 5620,
        payload_len: 56,
    },
    FragmentExtent {
        key: 33,
        type_index: 982,
        payload_len: 53,
    },
    FragmentExtent {
        key: 49,
        type_index: 3152,
        payload_len: 10,
    },
    FragmentExtent {
        key: 62,
        type_index: 3183,
        payload_len: 2047,
    },
    FragmentExtent {
        key: 5,
        type_index: 3290,
        payload_len: 26,
    },
    FragmentExtent {
        key: 57,
        type_index: 1566,
        payload_len: 6,
    },
    FragmentExtent {
        key: 68,
        type_index: 497,
        payload_len: 6,
    },
    FragmentExtent {
        key: 4,
        type_index: 2406,
        payload_len: 60,
    },
    FragmentExtent {
        key: 20,
        type_index: 3652,
        payload_len: 4840,
    },
    FragmentExtent {
        key: 16,
        type_index: 11,
        payload_len: 85,
    },
    FragmentExtent {
        key: 48,
        type_index: 5257,
        payload_len: 3,
    },
    FragmentExtent {
        key: 32,
        type_index: 2895,
        payload_len: 10,
    },
    FragmentExtent {
        key: 46,
        type_index: 185,
        payload_len: 986,
    },
    FragmentExtent {
        key: 14,
        type_index: 1528,
        payload_len: 7,
    },
    FragmentExtent {
        key: 22,
        type_index: 3857,
        payload_len: 1792,
    },
    FragmentExtent {
        key: 1,
        type_index: 6951,
        payload_len: 18,
    },
    FragmentExtent {
        key: 65,
        type_index: 911,
        payload_len: 994,
    },
    FragmentExtent {
        key: 66,
        type_index: 3210,
        payload_len: 2024,
    },
    FragmentExtent {
        key: 2,
        type_index: 5437,
        payload_len: 1502,
    },
    FragmentExtent {
        key: 34,
        type_index: 4913,
        payload_len: 523,
    },
    FragmentExtent {
        key: 70,
        type_index: 899,
        payload_len: 15,
    },
    FragmentExtent {
        key: 44,
        type_index: 4236,
        payload_len: 86,
    },
];

/// Length of a named GUID span on the wire.
const GUID16_LEN: usize = 16;

/// Opacity tags for the unnamed bytes around the two identity spans.
const SPAWN_PLAYER_PREFIX_ID: &str = "envelope.state-bundle.spawn-baseline.player-prefix";
const SPAWN_PLAYER_SUFFIX_ID: &str = "envelope.state-bundle.spawn-baseline.player-suffix";
const SPAWN_GDE_PREFIX_ID: &str = "envelope.state-bundle.spawn-baseline.gde-prefix";

/// Fragment key 9 (type index 3935) of the spawn baseline record.
///
/// The spawn layout is 33 opaque bytes, the 16-byte `local_player_uuid`, and 39
/// opaque bytes that begin with the prefixed character name. It is not the
/// 3-byte player-component card the state stream carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpawnPlayerComponent {
    prefix: Opaque,
    local_player_uuid: [u8; GUID16_LEN],
    suffix: Opaque,
}

impl SpawnPlayerComponent {
    /// `wire-type:3935`, the player component replicated state.
    pub const TYPE_INDEX: u64 = CodecPlayerComponentReplicatedState::PLAYER_TYPE_INDEX;
    /// The fragment slot this payload occupies.
    pub const FRAGMENT_KEY: u64 = 9;
    /// Bytes before `local_player_uuid`.
    pub const PREFIX_LEN: usize = 33;
    /// Bytes in `local_player_uuid`.
    pub const UUID_LEN: usize = GUID16_LEN;
    /// Bytes after `local_player_uuid`.
    pub const SUFFIX_LEN: usize = 39;
    /// Total fragment payload bytes.
    pub const PAYLOAD_LEN: usize = Self::PREFIX_LEN + Self::UUID_LEN + Self::SUFFIX_LEN;

    /// The unnamed bytes before the UUID.
    pub const fn prefix(&self) -> &Opaque {
        &self.prefix
    }

    /// The session character UUID, 16 bytes in wire order.
    pub const fn local_player_uuid(&self) -> [u8; GUID16_LEN] {
        self.local_player_uuid
    }

    /// Replace `local_player_uuid` without touching the prefix or suffix.
    pub fn set_local_player_uuid(&mut self, uuid: [u8; GUID16_LEN]) {
        self.local_player_uuid = uuid;
    }

    /// The unnamed 39 bytes after the UUID.
    pub const fn suffix(&self) -> &Opaque {
        &self.suffix
    }

    fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let prefix = reader.opaque(
            "local_player_prefix",
            SPAWN_PLAYER_PREFIX_ID,
            Self::PREFIX_LEN,
        )?;
        let local_player_uuid = reader.guid16("local_player_uuid")?;
        let suffix = reader.opaque(
            "local_player_suffix",
            SPAWN_PLAYER_SUFFIX_ID,
            Self::SUFFIX_LEN,
        )?;
        Ok(Self {
            prefix,
            local_player_uuid,
            suffix,
        })
    }

    fn write_to(&self, writer: &mut Writer<'_>) {
        writer.opaque(&self.prefix);
        writer.raw(&self.local_player_uuid);
        writer.opaque(&self.suffix);
    }
}

/// Fragment key 0 (type index 10) of the spawn baseline record.
///
/// The payload is 22 opaque bytes, with the anchor `00 00 00 02` at offset
/// 18..22, followed by the 16-byte `actor_id`; there is no suffix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpawnGdeMetadata {
    prefix: Opaque,
    actor_id: [u8; GUID16_LEN],
}

impl SpawnGdeMetadata {
    /// `wire-type:10`, the GDE metadata replicated state.
    pub const TYPE_INDEX: u64 = 10;
    /// The fragment slot this payload occupies.
    pub const FRAGMENT_KEY: u64 = 0;
    /// Bytes before `actor_id`.
    pub const PREFIX_LEN: usize = 22;
    /// Bytes in `actor_id`.
    pub const ACTOR_ID_LEN: usize = GUID16_LEN;
    /// Total fragment payload bytes.
    pub const PAYLOAD_LEN: usize = Self::PREFIX_LEN + Self::ACTOR_ID_LEN;

    /// The unnamed bytes before the actor id, anchor included.
    pub const fn prefix(&self) -> &Opaque {
        &self.prefix
    }

    /// The actor GUID, 16 bytes in wire order.
    pub const fn actor_id(&self) -> [u8; GUID16_LEN] {
        self.actor_id
    }

    /// Replace `actor_id` without touching the 22-byte prefix.
    pub fn set_actor_id(&mut self, actor_id: [u8; GUID16_LEN]) {
        self.actor_id = actor_id;
    }

    /// Replace the 16-byte slice GUID at payload offsets 2..18.
    pub fn set_slice_guid(&mut self, slice_guid: [u8; GUID16_LEN]) {
        self.prefix.copy_into(2, &slice_guid);
    }

    fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let prefix = reader.opaque("gde_metadata_prefix", SPAWN_GDE_PREFIX_ID, Self::PREFIX_LEN)?;
        let actor_id = reader.guid16("actor_id")?;
        Ok(Self { prefix, actor_id })
    }

    fn write_to(&self, writer: &mut Writer<'_>) {
        writer.opaque(&self.prefix);
        writer.raw(&self.actor_id);
    }
}

impl StateComponent for SpawnGdeMetadata {
    const UID: &'static str = "envelope.state-bundle.remote-actor";

    fn type_indices() -> &'static [u64] {
        &[Self::TYPE_INDEX]
    }

    fn type_index(&self) -> u64 {
        Self::TYPE_INDEX
    }

    fn read_body(type_index: u64, reader: &mut Reader<'_>) -> Result<Self, WireError> {
        check(type_index, Self::TYPE_INDEX)?;
        Self::read_from(reader)
    }

    fn write_body(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        self.write_to(writer);
        Ok(())
    }
}

/// The remote-actor record id in the measured fixture (`0x8a_T0x8_R.bin`).
pub const REMOTE_ACTOR_RECORD_ID: u64 = 90;

/// Partial remote-actor ALC body for the fixture's measured group-0 mask
/// `0x21ff3fafffffff`. The named members are `codec.alc-replicated-state`'s;
/// the others stay opaque until their individual codecs are named.
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteAlcState {
    id_rel: u8,
    time_offset_rel: u8,
    slayer_seq_times: [SequenceTime; 4],
    world_pos_rel: [u8; 3],
    rotation: PackedQuaternion,
    look_dir: PackedQuaternion,
    slayer_layers: [SlayerLayer; 4],
    id_abs: u8,
    time_offset_abs: u8,
    world_pos_x: f32,
    world_pos_y: f32,
    world_height: u16,
    before_time_anchor: Opaque,
    time_anchor_us: u64,
    after_time_anchor: Opaque,
}

impl RemoteAlcState {
    /// `wire-type:11`, the ALC replicated state.
    pub const TYPE_INDEX: u64 = 11;
    /// The measured group-0-only mask for the remote fixture body.
    pub const GROUP_MASK: u8 = 1;
    /// The measured group-0 member mask of the remote fixture body.
    pub const ENTRY_MASK: u64 = 0x0021_ff3f_afff_ffff;
    const BEFORE_TIME_ANCHOR_LEN: usize = 24;
    const AFTER_TIME_ANCHOR_LEN: usize = 16;
    /// `worldPosRel` for no offset from `worldPosAbs`.
    const NO_OFFSET: [u8; 3] = [127; 3];
    const BEFORE_TIME_ANCHOR_ID: &'static str =
        "envelope.state-bundle.remote-actor.before-time-anchor";
    const AFTER_TIME_ANCHOR_ID: &'static str =
        "envelope.state-bundle.remote-actor.after-time-anchor";
    /// The anchor moves once a minute, so the millisecond offset always fits its `u16`.
    const ANCHOR_STEP_US: u64 = 60_000_000;

    /// Put the actor exactly at this position, with no relative part.
    pub fn set_position(&mut self, x: f32, y: f32, height: f32) {
        self.world_pos_x = x;
        self.world_pos_y = y;
        self.world_height = height_to_wire(height);
        self.world_pos_rel = Self::NO_OFFSET;
    }

    /// The height in `worldPosAbs`.
    #[must_use]
    pub fn height(&self) -> f32 {
        height_from_wire(self.world_height)
    }

    /// The `(x, y)` pair in `worldPosAbs`.
    #[must_use]
    pub const fn position(&self) -> (f32, f32) {
        (self.world_pos_x, self.world_pos_y)
    }

    /// Which way the body faces.
    pub const fn set_rotation(&mut self, rotation: PackedQuaternion) {
        self.rotation = rotation;
    }

    /// Which way the head looks.
    pub const fn set_look_dir(&mut self, look_dir: PackedQuaternion) {
        self.look_dir = look_dir;
    }

    /// The `FullBody` layer of the slayer script, and how long its sequence has played.
    #[must_use]
    pub const fn full_body(&self) -> (SlayerLayer, SequenceTime) {
        (self.slayer_layers[0], self.slayer_seq_times[0])
    }

    /// Replace what the whole body plays.
    pub const fn set_full_body(&mut self, layer: SlayerLayer, time: SequenceTime) {
        self.slayer_layers[0] = layer;
        self.slayer_seq_times[0] = time;
    }

    /// The `UpperBody` layer of the slayer script, and how long its sequence has played.
    #[must_use]
    pub const fn upper_body(&self) -> (SlayerLayer, SequenceTime) {
        (self.slayer_layers[1], self.slayer_seq_times[1])
    }

    /// Replace what the arms play on top of the whole body.
    pub const fn set_upper_body(&mut self, layer: SlayerLayer, time: SequenceTime) {
        self.slayer_layers[1] = layer;
        self.slayer_seq_times[1] = time;
    }

    /// The third layer (`AimPose`), and how long its sequence has played.
    #[must_use]
    pub const fn aim(&self) -> (SlayerLayer, SequenceTime) {
        (self.slayer_layers[2], self.slayer_seq_times[2])
    }

    /// Replace the third layer; `state: None` when the player does not aim.
    pub const fn set_aim(&mut self, layer: SlayerLayer, time: SequenceTime) {
        self.slayer_layers[2] = layer;
        self.slayer_seq_times[2] = time;
    }

    /// The number of this state; the client expects each one to be the previous plus one.
    #[must_use]
    pub const fn state_id(&self) -> u16 {
        u16::from_be_bytes([self.id_abs, self.id_rel])
    }

    /// Replace the state number.
    pub fn set_state_id(&mut self, id: u16) {
        [self.id_abs, self.id_rel] = id.to_be_bytes();
    }

    /// When this state happened, in microseconds on the observer's world clock.
    #[must_use]
    pub fn world_time_us(&self) -> u64 {
        let offset_ms = u16::from_be_bytes([self.time_offset_abs, self.time_offset_rel]);
        self.time_anchor_us
            .saturating_add(u64::from(offset_ms) * 1000)
    }

    /// Replace the state's time. The wire keeps whole milliseconds after the anchor.
    pub fn set_world_time_us(&mut self, time_us: u64) {
        let past_anchor_us = time_us % Self::ANCHOR_STEP_US;
        self.time_anchor_us = time_us - past_anchor_us;
        let offset_ms = (past_anchor_us / 1000) as u16;
        [self.time_offset_abs, self.time_offset_rel] = offset_ms.to_be_bytes();
    }

    fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        if reader.u8("group_mask")? != Self::GROUP_MASK {
            return Err(WireError::Unexpected {
                field: "remote_actor_group_mask",
            });
        }
        if reader.mask_varint("entry_mask")? != Self::ENTRY_MASK {
            return Err(WireError::Unexpected {
                field: "remote_actor_entry_mask",
            });
        }
        Ok(Self {
            id_rel: reader.u8("idRel")?,
            time_offset_rel: reader.u8("timeOffsetRel")?,
            slayer_seq_times: [
                SequenceTime::read_from(reader)?,
                SequenceTime::read_from(reader)?,
                SequenceTime::read_from(reader)?,
                SequenceTime::read_from(reader)?,
            ],
            world_pos_rel: [
                reader.u8("worldPosRel.x")?,
                reader.u8("worldPosRel.y")?,
                reader.u8("worldPosRel.z")?,
            ],
            rotation: PackedQuaternion::read_from(reader, "rotation")?,
            look_dir: PackedQuaternion::read_from(reader, "lookDir")?,
            slayer_layers: [
                SlayerLayer::read_from(reader)?,
                SlayerLayer::read_from(reader)?,
                SlayerLayer::read_from(reader)?,
                SlayerLayer::read_from(reader)?,
            ],
            id_abs: reader.u8("idAbs")?,
            time_offset_abs: reader.u8("timeOffsetAbs")?,
            world_pos_x: reader.f32be("worldPosAbs.x")?,
            world_pos_y: reader.f32be("worldPosAbs.y")?,
            world_height: reader.u16be("worldPosAbs.z")?,
            before_time_anchor: reader.opaque(
                "before_time_anchor",
                Self::BEFORE_TIME_ANCHOR_ID,
                Self::BEFORE_TIME_ANCHOR_LEN,
            )?,
            time_anchor_us: reader.u64be("timeAnchor")?,
            after_time_anchor: reader.opaque(
                "after_time_anchor",
                Self::AFTER_TIME_ANCHOR_ID,
                Self::AFTER_TIME_ANCHOR_LEN,
            )?,
        })
    }

    fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u8(Self::GROUP_MASK);
        writer.mask_varint(Self::ENTRY_MASK)?;
        writer.u8(self.id_rel);
        writer.u8(self.time_offset_rel);
        for time in self.slayer_seq_times {
            time.write_to(writer);
        }
        for axis in self.world_pos_rel {
            writer.u8(axis);
        }
        self.rotation.write_to(writer);
        self.look_dir.write_to(writer);
        for layer in self.slayer_layers {
            layer.write_to(writer)?;
        }
        writer.u8(self.id_abs);
        writer.u8(self.time_offset_abs);
        writer.f32be(self.world_pos_x);
        writer.f32be(self.world_pos_y);
        writer.u16be(self.world_height);
        writer.opaque(&self.before_time_anchor);
        writer.u64be(self.time_anchor_us);
        writer.opaque(&self.after_time_anchor);
        Ok(())
    }
}

/// The typed components of the remote-actor record-90 state bundle.
///
/// The remaining twelve fragments of the measured record stay unrecovered
/// opaque runs with their own type indices.
#[derive(Debug, Clone, PartialEq)]
pub enum RemoteActorState {
    /// Fragment key 0, type index 10, the remote actor id.
    GdeMetadata(SpawnGdeMetadata),
    /// Fragment key 16, type index 11, the partial ALC movement body.
    Alc(RemoteAlcState),
    /// Fragment key 9, type index 3935, who the player is.
    Player(CodecRemotePlayerIdentity),
    /// Fragment key 70, type index 899, the player's level.
    Level(CodecRemotePlayerLevel),
    /// Fragment key 62, type index 3183, the visible gear the server sends. A
    /// captured one has another width, so reading leaves it an opaque run.
    Paperdoll(CodecRemotePlayerPaperdoll),
}

impl RemoteActorState {
    /// `wire-type:899`, the progression replicated state.
    const LEVEL_TYPE_INDEX: u64 = 899;
    /// `wire-type:3183`, the paperdoll replicated state.
    const PAPERDOLL_TYPE_INDEX: u64 = 3183;

    /// The measured fragment extents of record 90 in `0x8a_T0x8_R.bin`.
    pub const EXTENTS: [FragmentExtent; 16] = [
        FragmentExtent {
            key: 29,
            type_index: 6234,
            payload_len: 10,
        },
        FragmentExtent {
            key: 43,
            type_index: 1525,
            payload_len: 12,
        },
        FragmentExtent {
            key: 9,
            type_index: 3935,
            payload_len: 55,
        },
        FragmentExtent {
            key: 41,
            type_index: 15,
            payload_len: 48,
        },
        FragmentExtent {
            key: 44,
            type_index: 4236,
            payload_len: 97,
        },
        FragmentExtent {
            key: 12,
            type_index: 1195,
            payload_len: 25,
        },
        FragmentExtent {
            key: 14,
            type_index: 1528,
            payload_len: 7,
        },
        FragmentExtent {
            key: 70,
            type_index: 899,
            payload_len: 6,
        },
        FragmentExtent {
            key: 49,
            type_index: 3152,
            payload_len: 6,
        },
        FragmentExtent {
            key: 71,
            type_index: 4878,
            payload_len: 10,
        },
        FragmentExtent {
            key: 39,
            type_index: 5620,
            payload_len: 12,
        },
        FragmentExtent {
            key: 16,
            type_index: 11,
            payload_len: 108,
        },
        FragmentExtent {
            key: 0,
            type_index: 10,
            payload_len: 38,
        },
        FragmentExtent {
            key: 55,
            type_index: 4176,
            payload_len: 7,
        },
        FragmentExtent {
            key: 62,
            type_index: 3183,
            payload_len: 174,
        },
        FragmentExtent {
            key: 13,
            type_index: 603,
            payload_len: 3,
        },
    ];

    /// The GDE metadata fragment, if present.
    pub const fn gde_metadata(&self) -> Option<&SpawnGdeMetadata> {
        match self {
            Self::GdeMetadata(value) => Some(value),
            _ => None,
        }
    }

    /// The GDE metadata fragment, mutably.
    pub fn gde_metadata_mut(&mut self) -> Option<&mut SpawnGdeMetadata> {
        match self {
            Self::GdeMetadata(value) => Some(value),
            _ => None,
        }
    }

    /// The ALC movement fragment, if present.
    pub const fn alc(&self) -> Option<&RemoteAlcState> {
        match self {
            Self::Alc(value) => Some(value),
            _ => None,
        }
    }

    /// The ALC movement fragment, mutably.
    pub fn alc_mut(&mut self) -> Option<&mut RemoteAlcState> {
        match self {
            Self::Alc(value) => Some(value),
            _ => None,
        }
    }

    /// The visible gear, if present.
    pub const fn paperdoll(&self) -> Option<&CodecRemotePlayerPaperdoll> {
        match self {
            Self::Paperdoll(value) => Some(value),
            _ => None,
        }
    }

    /// The visible gear, mutably.
    pub fn paperdoll_mut(&mut self) -> Option<&mut CodecRemotePlayerPaperdoll> {
        match self {
            Self::Paperdoll(value) => Some(value),
            _ => None,
        }
    }

    /// Who the player is, mutably.
    pub fn player_mut(&mut self) -> Option<&mut CodecRemotePlayerIdentity> {
        match self {
            Self::Player(value) => Some(value),
            _ => None,
        }
    }

    /// The player's level, mutably.
    pub fn level_mut(&mut self) -> Option<&mut CodecRemotePlayerLevel> {
        match self {
            Self::Level(value) => Some(value),
            _ => None,
        }
    }
}

impl StateComponent for RemoteActorState {
    const UID: &'static str = "envelope.state-bundle.remote-actor";

    fn type_indices() -> &'static [u64] {
        &[
            SpawnGdeMetadata::TYPE_INDEX,
            RemoteAlcState::TYPE_INDEX,
            SpawnPlayerComponent::TYPE_INDEX,
            Self::LEVEL_TYPE_INDEX,
        ]
    }

    fn type_index(&self) -> u64 {
        match self {
            Self::GdeMetadata(_) => SpawnGdeMetadata::TYPE_INDEX,
            Self::Alc(_) => RemoteAlcState::TYPE_INDEX,
            Self::Player(_) => SpawnPlayerComponent::TYPE_INDEX,
            Self::Level(_) => Self::LEVEL_TYPE_INDEX,
            Self::Paperdoll(_) => Self::PAPERDOLL_TYPE_INDEX,
        }
    }

    fn read_body(type_index: u64, reader: &mut Reader<'_>) -> Result<Self, WireError> {
        match type_index {
            SpawnGdeMetadata::TYPE_INDEX => {
                Ok(Self::GdeMetadata(SpawnGdeMetadata::read_from(reader)?))
            }
            RemoteAlcState::TYPE_INDEX => Ok(Self::Alc(RemoteAlcState::read_from(reader)?)),
            SpawnPlayerComponent::TYPE_INDEX => {
                Ok(Self::Player(CodecRemotePlayerIdentity::read_from(reader)?))
            }
            Self::LEVEL_TYPE_INDEX => Ok(Self::Level(CodecRemotePlayerLevel::read_from(reader)?)),
            other => Err(WireError::UnsupportedType { type_index: other }),
        }
    }

    fn write_body(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        match self {
            Self::GdeMetadata(value) => {
                value.write_to(writer);
                Ok(())
            }
            Self::Alc(value) => value.write_to(writer),
            Self::Player(value) => value.write_to(writer),
            Self::Level(value) => value.write_to(writer),
            Self::Paperdoll(value) => value.write_to(writer),
        }
    }
}

/// The two typed fragments of the spawn baseline record (record id 1).
///
/// The spawn record carries 48 fragments of 47 distinct types. Its layouts
/// differ from the state-stream cards, so only the two identity-bearing
/// fragments are typed here; the other 46 stay unrecovered runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpawnBaselineState {
    /// Fragment key 9, type index 3935.
    Player(SpawnPlayerComponent),
    /// Fragment key 0, type index 10.
    GdeMetadata(SpawnGdeMetadata),
    /// Fragment key 62, type index 3183: what the owner wears.
    Paperdoll(Box<CodecPaperdollOwnerState>),
    /// Fragment key 61, type index 1755: what the owner carries in the backpack.
    Backpack(Box<CodecContainerComponentReplicatedState>),
}

impl SpawnBaselineState {
    /// Fragment key 62, the owner's own paperdoll state.
    const PAPERDOLL_TYPE_INDEX: u64 = CodecPaperdollOwnerState::OWNER_PAPERDOLL_TYPE_INDEX;
    /// Fragment key 61, the owner's own backpack state. Key 76 shares type index
    /// [`CodecContainerComponentReplicatedState::CONTAINER_TYPE_INDEX`] with a different,
    /// 7-byte shape, so [`Self::recognizes`] binds this one to its key.
    const BACKPACK_FRAGMENT_KEY: u64 = 61;

    /// The player component, if this fragment carries it.
    pub const fn player(&self) -> Option<&SpawnPlayerComponent> {
        match self {
            Self::Player(value) => Some(value),
            Self::GdeMetadata(_) | Self::Paperdoll(_) | Self::Backpack(_) => None,
        }
    }

    /// The player component, mutably, if this fragment carries it.
    pub fn player_mut(&mut self) -> Option<&mut SpawnPlayerComponent> {
        match self {
            Self::Player(value) => Some(value),
            Self::GdeMetadata(_) | Self::Paperdoll(_) | Self::Backpack(_) => None,
        }
    }

    /// The GDE metadata component, if this fragment carries it.
    pub const fn gde_metadata(&self) -> Option<&SpawnGdeMetadata> {
        match self {
            Self::GdeMetadata(value) => Some(value),
            Self::Player(_) | Self::Paperdoll(_) | Self::Backpack(_) => None,
        }
    }

    /// The GDE metadata component, mutably, if this fragment carries it.
    pub fn gde_metadata_mut(&mut self) -> Option<&mut SpawnGdeMetadata> {
        match self {
            Self::GdeMetadata(value) => Some(value),
            Self::Player(_) | Self::Paperdoll(_) | Self::Backpack(_) => None,
        }
    }

    /// The owner's own paperdoll state, if this fragment carries it.
    pub fn paperdoll(&self) -> Option<&CodecPaperdollOwnerState> {
        match self {
            Self::Paperdoll(value) => Some(value.as_ref()),
            Self::Player(_) | Self::GdeMetadata(_) | Self::Backpack(_) => None,
        }
    }

    /// The owner's own paperdoll state, mutably, if this fragment carries it.
    pub fn paperdoll_mut(&mut self) -> Option<&mut CodecPaperdollOwnerState> {
        match self {
            Self::Paperdoll(value) => Some(value.as_mut()),
            Self::Player(_) | Self::GdeMetadata(_) | Self::Backpack(_) => None,
        }
    }

    /// The owner's own backpack state, if this fragment carries it.
    pub fn backpack(&self) -> Option<&CodecContainerComponentReplicatedState> {
        match self {
            Self::Backpack(value) => Some(value.as_ref()),
            Self::Player(_) | Self::GdeMetadata(_) | Self::Paperdoll(_) => None,
        }
    }

    /// The owner's own backpack state, mutably, if this fragment carries it.
    pub fn backpack_mut(&mut self) -> Option<&mut CodecContainerComponentReplicatedState> {
        match self {
            Self::Backpack(value) => Some(value.as_mut()),
            Self::Player(_) | Self::GdeMetadata(_) | Self::Paperdoll(_) => None,
        }
    }
}

/// The four type indices the spawn baseline types, ascending.
const SPAWN_BASELINE_TYPE_INDICES: [u64; 4] = [
    SpawnGdeMetadata::TYPE_INDEX,
    CodecContainerComponentReplicatedState::CONTAINER_TYPE_INDEX,
    SpawnBaselineState::PAPERDOLL_TYPE_INDEX,
    SpawnPlayerComponent::TYPE_INDEX,
];

impl StateComponent for SpawnBaselineState {
    const UID: &'static str = "envelope.state-bundle.spawn-baseline";

    fn type_indices() -> &'static [u64] {
        &SPAWN_BASELINE_TYPE_INDICES
    }

    fn recognizes(key: u64, type_index: u64) -> bool {
        if type_index == CodecContainerComponentReplicatedState::CONTAINER_TYPE_INDEX {
            return key == Self::BACKPACK_FRAGMENT_KEY;
        }
        Self::type_indices().contains(&type_index)
    }

    fn type_index(&self) -> u64 {
        match self {
            Self::Player(_) => SpawnPlayerComponent::TYPE_INDEX,
            Self::GdeMetadata(_) => SpawnGdeMetadata::TYPE_INDEX,
            Self::Paperdoll(_) => Self::PAPERDOLL_TYPE_INDEX,
            Self::Backpack(_) => CodecContainerComponentReplicatedState::CONTAINER_TYPE_INDEX,
        }
    }

    fn read_body(type_index: u64, reader: &mut Reader<'_>) -> Result<Self, WireError> {
        match type_index {
            SpawnPlayerComponent::TYPE_INDEX => {
                Ok(Self::Player(SpawnPlayerComponent::read_from(reader)?))
            }
            SpawnGdeMetadata::TYPE_INDEX => {
                Ok(Self::GdeMetadata(SpawnGdeMetadata::read_from(reader)?))
            }
            Self::PAPERDOLL_TYPE_INDEX => Ok(Self::Paperdoll(Box::new(
                CodecPaperdollOwnerState::read_from(reader)?,
            ))),
            CodecContainerComponentReplicatedState::CONTAINER_TYPE_INDEX => Ok(Self::Backpack(
                Box::new(CodecContainerComponentReplicatedState::read_from(reader)?),
            )),
            other => Err(WireError::UnsupportedType { type_index: other }),
        }
    }

    fn write_body(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        match self {
            Self::Player(value) => {
                value.write_to(writer);
                Ok(())
            }
            Self::GdeMetadata(value) => {
                value.write_to(writer);
                Ok(())
            }
            Self::Paperdoll(value) => value.write_to(writer),
            Self::Backpack(value) => value.write_to(writer),
        }
    }
}
