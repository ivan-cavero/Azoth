//! What a player looks like to others, taken from the state that player itself gets.

use crate::framing::WireError;
use crate::generated::CodecRemotePlayerPaperdoll;
use crate::opaque::Opaque;
use crate::state_bundle::Bundle;
use crate::state_component::{RemoteActorState, SpawnBaselineState};

const APPEARANCE_TYPE: u64 = 1195;
const PAPERDOLL_TYPE: u64 = 3183;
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
    /// Where the public group starts in the captured paperdoll, whose bag of
    /// private members before it is not decoded.
    const PUBLIC_PAPERDOLL_AT: usize = 1891;
    /// The first bytes of that group: its member mask and two measured members.
    const PUBLIC_PAPERDOLL_HEAD: [u8; 5] = [0x1f, 0x00, 0x02, 0x00, 0x3f];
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

        let paperdoll = spawn.run(PAPERDOLL_TYPE).ok_or(missing("paperdoll"))?;
        let public = paperdoll
            .as_slice()
            .get(Self::PUBLIC_PAPERDOLL_AT..)
            .filter(|group| group.starts_with(&Self::PUBLIC_PAPERDOLL_HEAD))
            .ok_or(missing("paperdoll_public_group"))?;
        let mut worn = vec![Self::PUBLIC_GROUP];
        worn.extend_from_slice(public);

        let progression = spawn.run(PROGRESSION_TYPE).ok_or(missing("progression"))?;
        let [_, 0x01, a, b, c, d, ..] = *progression.as_slice() else {
            return Err(missing("progression_level"));
        };
        Ok(Self {
            appearance: appearance.clone(),
            paperdoll: CodecRemotePlayerPaperdoll::decode(&worn)?,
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
