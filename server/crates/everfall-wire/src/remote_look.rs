//! What a player looks like to others, taken from the state that player itself gets.

use crate::framing::WireError;
use crate::generated::CodecRemotePlayerPaperdoll;
use crate::opaque::Opaque;
use crate::state_bundle::Bundle;
use crate::state_component::{RemoteActorState, SpawnBaselineState};

const APPEARANCE_TYPE: u64 = 1195;
const PROGRESSION_TYPE: u64 = 899;

/// The body, the visible gear and the level of one player.
///
/// The spawn baseline holds these with two groups of members: one only for the
/// player itself, and one for everybody. A remote player carries the second.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteLook {
    appearance: Opaque,
    paperdoll: CodecRemotePlayerPaperdoll,
    level_index: u32,
}

impl RemoteLook {
    /// The group mask of a paperdoll with only the public group.
    const PUBLIC_GROUP: u8 = 0x04;

    /// Take the look of the player this spawn baseline belongs to.
    ///
    /// # Errors
    /// Returns [`WireError::Unexpected`] when a fragment is missing or does not
    /// have the measured layout.
    pub fn from_spawn_baseline(spawn: &Bundle<SpawnBaselineState>) -> Result<Self, WireError> {
        let missing = |field| WireError::Unexpected { field };
        let appearance = spawn
            .run(APPEARANCE_TYPE)
            .ok_or(missing("player_appearance"))?;

        let owner = spawn
            .components()
            .find_map(SpawnBaselineState::paperdoll)
            .ok_or(missing("paperdoll"))?;
        let paperdoll = CodecRemotePlayerPaperdoll {
            group_mask: Self::PUBLIC_GROUP,
            member_mask: owner.group2_member_mask,
            sheathe_map: owner.sheathe_map,
            item_slots_attachment_status: owner.item_slots_attachment_status,
            active_map: owner.active_map,
            visible_paperdoll_slots: owner.visible_paperdoll_slots.clone(),
            visible_item_visual_data: owner.visible_item_visual_data.clone(),
        };

        let progression = spawn.run(PROGRESSION_TYPE).ok_or(missing("progression"))?;
        let [_, 0x01, a, b, c, d, ..] = *progression.as_slice() else {
            return Err(missing("progression_level"));
        };
        Ok(Self {
            appearance: appearance.clone(),
            paperdoll,
            level_index: u32::from_be_bytes([a, b, c, d]),
        })
    }
}

impl Bundle<RemoteActorState> {
    /// Give the remote player in this bundle this look.
    ///
    /// # Errors
    /// Returns [`WireError::Unexpected`] when the bundle lacks one of the fragments.
    pub fn set_look(&mut self, look: &RemoteLook) -> Result<(), WireError> {
        let missing = |field| WireError::Unexpected { field };
        *self
            .run_mut(APPEARANCE_TYPE)
            .ok_or(missing("player_appearance"))? = look.appearance.clone();
        if !self.replace(RemoteActorState::Paperdoll(look.paperdoll.clone())) {
            return Err(missing("paperdoll"));
        }
        self.components_mut()
            .find_map(RemoteActorState::level_mut)
            .ok_or(missing("progression"))?
            .level_index = look.level_index;
        Ok(())
    }
}
