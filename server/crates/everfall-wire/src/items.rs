//! An item somebody has, either worn in a paperdoll slot or held in the backpack.
//!
//! The owner gets every worn item in full, and everybody gets the item number of the visible
//! ones. Layout: `codec.paperdoll-owner-state`, `codec.remote-player-paperdoll` and
//! `codec.container-component-replicated-state`.

use crate::framing::WireError;
use crate::generated::{
    CodecContainerComponentReplicatedState, CodecPaperdollOwnerState, CodecPaperdollU32List,
    CodecRemotePlayerPaperdoll, CodecWornItem, CodecWornItemList, CodecWornItemVisual,
    CodecWornItemVisualList,
};
use crate::state_bundle::{Bundle, Fragment, Record};
use crate::state_component::{LocalPlayerState, SpawnBaselineState};

/// `x` packs four numbers: the maximum durability, the item, the backpack place and the quantity.
const DURABILITY_RANGE: u64 = 8001;
const ITEM_BITS: u32 = 20;
/// One past the highest backpack place the packed field can carry; the place component wraps
/// mod this range, and its top value ([`WORN`]) means the item is worn, not in the backpack.
const PLACE_RANGE: u64 = 502;
/// The place component's value when the item is worn, not in the backpack: the last value of
/// its range, in all 28 captured worn items.
const WORN: u64 = 501;
/// Six unnamed bits below the quantity, the same in all 28 captured items.
const BELOW_QUANTITY: u64 = 17;
const BELOW_QUANTITY_BITS: u32 = 6;

/// One item, worn or in the backpack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// The item definition: its row, from 1, in the game's item tables one after another.
    pub number: u32,
    /// How many there are.
    pub quantity: u32,
    /// The durability of a new one, or 0 for an item that does not wear out.
    pub max_durability: u16,
    /// The durability left.
    pub durability: u32,
    /// Unnamed. It differs in every captured item.
    pub serial: u32,
    /// The gear score.
    pub gear_score: u16,
    /// Perk numbers, 0 for none.
    pub perks: [u16; 5],
    /// Which one of all the items in the world it is.
    pub instance: [u8; 16],
    /// Unnamed. 1 in most captured items.
    pub flags: u8,
    /// Its place in the backpack, 0 to 340 in the capture; `None` when worn.
    pub place: Option<u16>,
}

/// A worn item and the paperdoll slot it is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemStack {
    /// `PaperdollSlotTypes`.
    pub slot: u32,
    /// The item.
    pub item: Item,
}

impl ItemStack {
    /// Whether others see this slot: clothes, weapons and shield.
    #[must_use]
    pub const fn is_visible(&self) -> bool {
        matches!(self.slot, 0..=4 | 24..=29)
    }
}

/// Narrow a prefix-varint field to `u32`, the width every captured value fits.
fn narrow(field: &'static str, value: u64) -> Result<u32, WireError> {
    u32::try_from(value).map_err(|_| WireError::Unexpected { field })
}

impl Item {
    /// What a slot holds after its item was taken off.
    pub const NOTHING: Self = Self {
        number: 0,
        quantity: 0,
        max_durability: 0,
        durability: 0,
        serial: 0,
        gear_score: 0,
        perks: [0; 5],
        instance: [0; 16],
        flags: 0,
        place: None,
    };

    fn from_codec(codec: &CodecWornItem) -> Result<Self, WireError> {
        if codec.reserved_before_instance != 0 || codec.reserved_after_instance != 0 {
            return Err(WireError::Unexpected {
                field: "worn_item_zeros",
            });
        }
        let rest = codec.packed / DURABILITY_RANGE;
        let above = rest >> ITEM_BITS;
        let quantity = above / PLACE_RANGE;
        let place_value = above % PLACE_RANGE;
        let durability = narrow("durability", codec.durability)?;
        let serial = narrow("serial", codec.serial)?;
        let field = "gear_score_or_perk";
        let gear_score = narrow(field, codec.gear_score)? as u16;
        let mut perks = [0_u16; 5];
        for (slot, value) in perks.iter_mut().zip([
            codec.perk1,
            codec.perk2,
            codec.perk3,
            codec.perk4,
            codec.perk5,
        ]) {
            *slot = narrow(field, value)? as u16;
        }
        let place = if place_value == WORN {
            None
        } else {
            Some(u16::try_from(place_value).map_err(|_| WireError::Unexpected { field: "place" })?)
        };
        let item = Self {
            number: (rest & ((1 << ITEM_BITS) - 1)) as u32,
            quantity: (quantity >> BELOW_QUANTITY_BITS) as u32,
            max_durability: (codec.packed % DURABILITY_RANGE) as u16,
            durability,
            serial,
            gear_score,
            perks,
            instance: codec.instance,
            flags: codec.flags,
            place,
        };
        if item.packed() != codec.packed {
            return Err(WireError::Unexpected { field: "worn_item" });
        }
        Ok(item)
    }

    fn packed(&self) -> u64 {
        let place_value = self.place.map_or(WORN, u64::from);
        let quantity = u64::from(self.quantity) << BELOW_QUANTITY_BITS | BELOW_QUANTITY;
        let above = quantity * PLACE_RANGE + place_value;
        (above << ITEM_BITS | u64::from(self.number)) * DURABILITY_RANGE
            + u64::from(self.max_durability)
    }

    fn to_codec(&self) -> CodecWornItem {
        CodecWornItem {
            packed: self.packed(),
            durability: self.durability.into(),
            serial: self.serial.into(),
            gear_score: self.gear_score.into(),
            perk1: self.perks[0].into(),
            perk2: self.perks[1].into(),
            perk3: self.perks[2].into(),
            perk4: self.perks[3].into(),
            perk5: self.perks[4].into(),
            reserved_before_instance: 0,
            instance: self.instance,
            flags: self.flags,
            reserved_after_instance: 0,
        }
    }

    fn to_visual(&self) -> CodecWornItemVisual {
        CodecWornItemVisual {
            number: self.number.into(),
            flags: 0,
            reserved: 0,
        }
    }
}

/// The captured number of a list's change; the client does not need another.
const CHANGE: u64 = 6;

fn numbers(values: impl Iterator<Item = u32>, change: u64) -> CodecPaperdollU32List {
    CodecPaperdollU32List {
        delta_count: 0,
        delta: Some(change),
        elements: values.collect(),
    }
}

fn item_list<'a>(values: impl Iterator<Item = &'a Item>, change: u64) -> CodecWornItemList {
    CodecWornItemList {
        delta_count: 0,
        delta: Some(change),
        elements: values.map(Item::to_codec).collect(),
    }
}

fn visuals<'a>(values: impl Iterator<Item = &'a Item>, change: u64) -> CodecWornItemVisualList {
    CodecWornItemVisualList {
        delta_count: 0,
        delta: Some(change),
        elements: values.map(Item::to_visual).collect(),
    }
}

fn visible(worn: &[ItemStack]) -> impl Iterator<Item = &ItemStack> + Clone {
    worn.iter().filter(|stack| stack.is_visible())
}

fn hidden(worn: &[ItemStack]) -> impl Iterator<Item = &ItemStack> + Clone {
    worn.iter().filter(|stack| !stack.is_visible())
}

/// The owner's paperdoll with these items, and the rest as in `template`.
fn dressed(
    template: &CodecPaperdollOwnerState,
    worn: &[ItemStack],
    change: u64,
) -> CodecPaperdollOwnerState {
    CodecPaperdollOwnerState {
        group_mask: template.group_mask,
        group1_member_mask: template.group1_member_mask,
        visible_durability: numbers(visible(worn).map(|stack| stack.item.durability), change),
        visible_full_item_data: item_list(visible(worn).map(|stack| &stack.item), change),
        non_visible_full_item_data: item_list(hidden(worn).map(|stack| &stack.item), change),
        non_visible_paperdoll_slots: numbers(hidden(worn).map(|stack| stack.slot), change),
        non_visible_durability: numbers(hidden(worn).map(|stack| stack.item.durability), change),
        after_items: template.after_items.clone(),
        group2_member_mask: template.group2_member_mask,
        sheathe_map: template.sheathe_map,
        item_slots_attachment_status: template.item_slots_attachment_status,
        active_map: template.active_map,
        visible_paperdoll_slots: numbers(visible(worn).map(|stack| stack.slot), change),
        visible_item_visual_data: visuals(visible(worn).map(|stack| &stack.item), change),
    }
}

fn worn_in(state: &CodecPaperdollOwnerState) -> Result<Vec<ItemStack>, WireError> {
    let field = "paperdoll";
    let visible_items: Vec<Item> = state
        .visible_full_item_data
        .elements
        .iter()
        .map(Item::from_codec)
        .collect::<Result<_, _>>()?;
    let hidden_items: Vec<Item> = state
        .non_visible_full_item_data
        .elements
        .iter()
        .map(Item::from_codec)
        .collect::<Result<_, _>>()?;
    let visible_slots = state.visible_paperdoll_slots.elements.clone();
    let hidden_slots = state.non_visible_paperdoll_slots.elements.clone();
    if visible_slots.len() != visible_items.len() || hidden_slots.len() != hidden_items.len() {
        return Err(WireError::Unexpected { field });
    }
    let slots = visible_slots.into_iter().chain(hidden_slots);
    let items = visible_items.into_iter().chain(hidden_items);
    Ok(slots
        .zip(items)
        .map(|(slot, item)| ItemStack { slot, item })
        .collect())
}

/// The backpack with these items, and its other members as in `template`.
fn packed_backpack(
    template: &CodecContainerComponentReplicatedState,
    backpack: &[Item],
    change: u64,
) -> CodecContainerComponentReplicatedState {
    CodecContainerComponentReplicatedState {
        group_mask: template.group_mask,
        member_mask: template.member_mask,
        items: item_list(backpack.iter(), change),
        weight_limit: template.weight_limit,
        unnamed: template.unnamed,
    }
}

fn backpack_in(state: &CodecContainerComponentReplicatedState) -> Result<Vec<Item>, WireError> {
    state.items.elements.iter().map(Item::from_codec).collect()
}

impl Bundle<SpawnBaselineState> {
    /// What the player wears.
    ///
    /// # Errors
    /// Returns [`WireError`] when the paperdoll is missing or is not the measured one.
    pub fn worn(&self) -> Result<Vec<ItemStack>, WireError> {
        let state = self
            .components()
            .find_map(SpawnBaselineState::paperdoll)
            .ok_or(WireError::Unexpected { field: "paperdoll" })?;
        worn_in(state)
    }

    /// Dress the player in these items. Only a captured paperdoll can be changed.
    ///
    /// # Errors
    /// Returns [`WireError`] when the paperdoll is missing.
    pub fn set_worn(&mut self, worn: &[ItemStack]) -> Result<(), WireError> {
        let template = self
            .components()
            .find_map(SpawnBaselineState::paperdoll)
            .ok_or(WireError::Unexpected { field: "paperdoll" })?
            .clone();
        let dressed = dressed(&template, worn, CHANGE);
        *self
            .components_mut()
            .find_map(SpawnBaselineState::paperdoll_mut)
            .ok_or(WireError::Unexpected { field: "paperdoll" })? = dressed;
        Ok(())
    }

    /// What the player carries in the backpack.
    ///
    /// # Errors
    /// Returns [`WireError`] when the backpack is missing or is not the measured one.
    pub fn backpack(&self) -> Result<Vec<Item>, WireError> {
        let state = self
            .components()
            .find_map(SpawnBaselineState::backpack)
            .ok_or(WireError::Unexpected { field: "backpack" })?;
        backpack_in(state)
    }

    /// Fill the backpack with these items. Only a captured backpack can be changed.
    ///
    /// # Errors
    /// Returns [`WireError`] when the backpack is missing.
    pub fn set_backpack(&mut self, backpack: &[Item]) -> Result<(), WireError> {
        let template = self
            .components()
            .find_map(SpawnBaselineState::backpack)
            .ok_or(WireError::Unexpected { field: "backpack" })?
            .clone();
        let packed = packed_backpack(&template, backpack, CHANGE);
        *self
            .components_mut()
            .find_map(SpawnBaselineState::backpack_mut)
            .ok_or(WireError::Unexpected { field: "backpack" })? = packed;
        Ok(())
    }
}

impl CodecRemotePlayerPaperdoll {
    /// Show the visible ones of these items. The client keeps the clothes it has until
    /// `change` is another number than the last one.
    pub fn set_worn(&mut self, worn: &[ItemStack], change: u64) {
        self.visible_paperdoll_slots = numbers(visible(worn).map(|stack| stack.slot), change);
        self.visible_item_visual_data = visuals(visible(worn).map(|stack| &stack.item), change);
    }
}

impl Bundle<LocalPlayerState> {
    /// A record-1 bundle carrying only the owner's paperdoll and backpack, in
    /// full, for a live inventory change.
    ///
    /// `change` is the inventory's own change number, and `replication_seq` is
    /// the session's next state-stream counter. `paperdoll_template` and
    /// `backpack_template` supply every other paperdoll member (the sheathe,
    /// attachment and active maps) and the backpack's weight limit: no
    /// weapon-in-hand state is tracked to source them from instead, so a caller
    /// passes the captured spawn baseline's own fragments here.
    #[must_use]
    pub fn inventory_change(
        paperdoll_template: &CodecPaperdollOwnerState,
        backpack_template: &CodecContainerComponentReplicatedState,
        worn: &[ItemStack],
        backpack: &[Item],
        change: u64,
        replication_seq: u64,
    ) -> Self {
        let paperdoll = dressed(paperdoll_template, worn, change);
        let backpack = packed_backpack(backpack_template, backpack, change);
        Self::new(
            replication_seq,
            vec![Record::new(
                1, // record 1 is the local player slot.
                vec![
                    Fragment::new(
                        LocalPlayerState::PAPERDOLL_FRAGMENT_KEY,
                        LocalPlayerState::Paperdoll(Box::new(paperdoll)),
                    ),
                    Fragment::new(
                        LocalPlayerState::BACKPACK_FRAGMENT_KEY,
                        LocalPlayerState::Backpack(Box::new(backpack)),
                    ),
                ],
            )],
        )
    }
}
