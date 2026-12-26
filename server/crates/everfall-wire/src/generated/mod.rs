// GENERATED FILE -- do not edit by hand.
//!
//! Typed messages and nested sub-codecs derived from the Atlas cards.
//!
//! Produced by `tools\blood.ps1 ontology-gen` from
//! `research/atlas/ontology/schema.json` and the Atlas concept cards.
//! One struct per codegen-ready card: its fields are that card's
//! body fields under the card's own names, and a raw byte run is an [`Opaque`]
//! that carries its Atlas id.
//!
//! This exact text is written to
//! `server/crates/everfall-wire/src/generated/mod.rs` and mirrored here for
//! review. The record envelope (`00 01` plus the prefix-varint type) is framing
//! owned by `crate::framing` and is never a field.

use crate::framing::{Reader, WireError, Writer};
use crate::opaque::Opaque;

/// `flow.world-entry.rung.registration` — one Atlas card.
///
/// Message card, wire id `3`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the card models one bool byte per trailing flag"
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowWorldEntryRungRegistration {
    /// Body field `unresolved_u32` (`u32be`); meaning unnamed.
    pub unresolved_u32: u32,
    /// Body field `unresolved_u64` (`u64be`); meaning unnamed.
    pub unresolved_u64: u64,
    /// Body field `unresolved_block` (`prefixed_bytes`); meaning unnamed.
    pub unresolved_block: Opaque,
    /// Body field `server_version` (`prefixed_string`).
    pub server_version: String,
    /// Body field `trailing_bool_0` (`bool_byte`); meaning unnamed.
    pub trailing_bool_0: bool,
    /// Body field `trailing_bool_1` (`bool_byte`); meaning unnamed.
    pub trailing_bool_1: bool,
    /// Body field `trailing_bool_2` (`bool_byte`); meaning unnamed.
    pub trailing_bool_2: bool,
    /// Body field `trailing_bool_3` (`bool_byte`); meaning unnamed.
    pub trailing_bool_3: bool,
}

impl FlowWorldEntryRungRegistration {
    /// The Atlas card id.
    pub const UID: &'static str = "flow.world-entry.rung.registration";
    /// The card wire id.
    pub const WIRE_ID: u32 = 3;

    /// Decode one `flow.world-entry.rung.registration` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            unresolved_u32: reader.u32be("unresolved_u32")?,
            unresolved_u64: reader.u64be("unresolved_u64")?,
            unresolved_block: reader.prefixed_opaque(
                "unresolved_block",
                "flow.world-entry.rung.registration.unresolved_block",
            )?,
            server_version: reader.prefixed_string("server_version")?,
            trailing_bool_0: reader.bool_byte("trailing_bool_0")?,
            trailing_bool_1: reader.bool_byte("trailing_bool_1")?,
            trailing_bool_2: reader.bool_byte("trailing_bool_2")?,
            trailing_bool_3: reader.bool_byte("trailing_bool_3")?,
        })
    }

    /// Encode one `flow.world-entry.rung.registration` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u32be(self.unresolved_u32);
        writer.u64be(self.unresolved_u64);
        writer.prefixed_opaque(&self.unresolved_block)?;
        writer.prefixed_string(&self.server_version)?;
        writer.u8(u8::from(self.trailing_bool_0));
        writer.u8(u8::from(self.trailing_bool_1));
        writer.u8(u8::from(self.trailing_bool_2));
        writer.u8(u8::from(self.trailing_bool_3));
        Ok(())
    }
}

/// `msg.update` — one Atlas card.
///
/// Message card, wire id `106`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgUpdate {
    /// Body field `blob` (`prefixed_bytes`); meaning unnamed.
    pub blob: Opaque,
}

impl MsgUpdate {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.update";
    /// The card wire id.
    pub const WIRE_ID: u32 = 106;

    /// Decode one `msg.update` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            blob: {
                let value = reader.prefixed_opaque("blob", "msg.update.blob")?;
                if value.len() as u64 > 512 {
                    return Err(WireError::OutOfRange {
                        field: "blob",
                        max: 512,
                        value: value.len() as u64,
                    });
                }
                value
            },
        })
    }

    /// Encode one `msg.update` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.prefixed_opaque(&self.blob)?;
        Ok(())
    }
}

/// `msg.client-add-entry` — one Atlas card.
///
/// Message card, wire id `164`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgClientAddEntry {
    /// Body field `actor_id` (`guid16`).
    pub actor_id: [u8; 16],
}

impl MsgClientAddEntry {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.client-add-entry";
    /// The card wire id.
    pub const WIRE_ID: u32 = 164;

    /// Decode one `msg.client-add-entry` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            actor_id: reader.guid16("actor_id")?,
        })
    }

    /// Encode one `msg.client-add-entry` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.raw(&self.actor_id);
        Ok(())
    }
}

/// `msg.time-synch-0x14f` — one Atlas card.
///
/// Message card, wire id `335`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgTimeSynch0x14f {
    /// Body field `world_time_ns` (`u64be`).
    pub world_time_ns: u64,
}

impl MsgTimeSynch0x14f {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.time-synch-0x14f";
    /// The card wire id.
    pub const WIRE_ID: u32 = 335;

    /// Decode one `msg.time-synch-0x14f` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            world_time_ns: reader.u64be("world_time_ns")?,
        })
    }

    /// Encode one `msg.time-synch-0x14f` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.world_time_ns);
        Ok(())
    }
}

/// `flow.world-entry.rung.ping` — one Atlas card.
///
/// Message card, wire id `349`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowWorldEntryRungPing {
    /// Body field `unresolved_prefix` (`bytes(2)`); meaning unnamed.
    pub unresolved_prefix: Opaque,
    /// Body field `tick_high` (`u16be`).
    pub tick_high: u16,
    /// Body field `tick_low` (`u32be`).
    pub tick_low: u32,
}

impl FlowWorldEntryRungPing {
    /// The Atlas card id.
    pub const UID: &'static str = "flow.world-entry.rung.ping";
    /// The card wire id.
    pub const WIRE_ID: u32 = 349;

    /// Decode one `flow.world-entry.rung.ping` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            unresolved_prefix: reader.opaque(
                "unresolved_prefix",
                "flow.world-entry.rung.ping.unresolved_prefix",
                2,
            )?,
            tick_high: reader.u16be("tick_high")?,
            tick_low: reader.u32be("tick_low")?,
        })
    }

    /// Encode one `flow.world-entry.rung.ping` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.opaque(&self.unresolved_prefix);
        writer.u16be(self.tick_high);
        writer.u32be(self.tick_low);
        Ok(())
    }
}

/// `msg.set-replicate-storage` — one Atlas card.
///
/// Message card, wire id `387`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgSetReplicateStorage {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
    /// Body field `field_c` (`bytes(16)`); meaning unnamed.
    pub field_c: Opaque,
}

impl MsgSetReplicateStorage {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.set-replicate-storage";
    /// The card wire id.
    pub const WIRE_ID: u32 = 387;

    /// Decode one `msg.set-replicate-storage` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
            field_c: reader.opaque("field_c", "msg.set-replicate-storage.field_c", 16)?,
        })
    }

    /// Encode one `msg.set-replicate-storage` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        writer.opaque(&self.field_c);
        Ok(())
    }
}

/// `flow.world-entry.rung.coatlicue-timing` — one Atlas card.
///
/// Message card, wire id `446`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowWorldEntryRungCoatlicueTiming {
    /// Body field `vtable_tag` (`u32be`).
    pub vtable_tag: u32,
    /// Body field `unresolved_block` (`bytes(32)`); meaning unnamed.
    pub unresolved_block: Opaque,
    /// Body field `shared_block` (`bytes(36)`); meaning unnamed.
    pub shared_block: Opaque,
}

impl FlowWorldEntryRungCoatlicueTiming {
    /// The Atlas card id.
    pub const UID: &'static str = "flow.world-entry.rung.coatlicue-timing";
    /// The card wire id.
    pub const WIRE_ID: u32 = 446;

    /// Decode one `flow.world-entry.rung.coatlicue-timing` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            vtable_tag: reader.u32be("vtable_tag")?,
            unresolved_block: reader.opaque(
                "unresolved_block",
                "flow.world-entry.rung.coatlicue-timing.unresolved_block",
                32,
            )?,
            shared_block: reader.opaque(
                "shared_block",
                "flow.world-entry.rung.coatlicue-timing.shared_block",
                36,
            )?,
        })
    }

    /// Encode one `flow.world-entry.rung.coatlicue-timing` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u32be(self.vtable_tag);
        writer.opaque(&self.unresolved_block);
        writer.opaque(&self.shared_block);
        Ok(())
    }
}

/// `flow.world-entry.rung.calendar-connected` — one Atlas card.
///
/// Message card, wire id `1034`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowWorldEntryRungCalendarConnected {
    /// Body field `vtable_tag` (`u32be`).
    pub vtable_tag: u32,
    /// Body field `unresolved_block` (`bytes(32)`); meaning unnamed.
    pub unresolved_block: Opaque,
    /// Body field `shared_block` (`bytes(36)`); meaning unnamed.
    pub shared_block: Opaque,
}

impl FlowWorldEntryRungCalendarConnected {
    /// The Atlas card id.
    pub const UID: &'static str = "flow.world-entry.rung.calendar-connected";
    /// The card wire id.
    pub const WIRE_ID: u32 = 1034;

    /// Decode one `flow.world-entry.rung.calendar-connected` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            vtable_tag: reader.u32be("vtable_tag")?,
            unresolved_block: reader.opaque(
                "unresolved_block",
                "flow.world-entry.rung.calendar-connected.unresolved_block",
                32,
            )?,
            shared_block: reader.opaque(
                "shared_block",
                "flow.world-entry.rung.calendar-connected.shared_block",
                36,
            )?,
        })
    }

    /// Encode one `flow.world-entry.rung.calendar-connected` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u32be(self.vtable_tag);
        writer.opaque(&self.unresolved_block);
        writer.opaque(&self.shared_block);
        Ok(())
    }
}

/// `msg.objectives-update-tracked-objectives` — one Atlas card.
///
/// Message card, wire id `1458`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgObjectivesUpdateTrackedObjectives {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
    /// Body field `tracked_objective_ids` (`vec<u64be>`).
    pub tracked_objective_ids: Vec<u64>,
}

impl MsgObjectivesUpdateTrackedObjectives {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.objectives-update-tracked-objectives";
    /// The card wire id.
    pub const WIRE_ID: u32 = 1458;

    /// Decode one `msg.objectives-update-tracked-objectives` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
            tracked_objective_ids: {
                let count = reader.prefix_varint("tracked_objective_ids")?;
                if count > 8 {
                    return Err(WireError::OutOfRange {
                        field: "tracked_objective_ids",
                        max: 8,
                        value: count,
                    });
                }
                let mut value = Vec::new();
                for _ in 0..count {
                    value.push(reader.u64be("tracked_objective_ids")?);
                }
                value
            },
        })
    }

    /// Encode one `msg.objectives-update-tracked-objectives` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        writer.prefix_varint(self.tracked_objective_ids.len() as u64)?;
        for value in &self.tracked_objective_ids {
            writer.u64be(*value);
        }
        Ok(())
    }
}

/// `msg.request-spend-attribute-points` — one Atlas card.
///
/// Message card, wire id `1502`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgRequestSpendAttributePoints {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
    /// Body field `attribute_indices` (`vec<u32be>`).
    pub attribute_indices: Vec<u32>,
    /// Body field `points` (`vec<u32be>`).
    pub points: Vec<u32>,
}

impl MsgRequestSpendAttributePoints {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.request-spend-attribute-points";
    /// The card wire id.
    pub const WIRE_ID: u32 = 1502;

    /// Decode one `msg.request-spend-attribute-points` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
            attribute_indices: {
                let count = reader.prefix_varint("attribute_indices")?;
                if count > 4 {
                    return Err(WireError::OutOfRange {
                        field: "attribute_indices",
                        max: 4,
                        value: count,
                    });
                }
                let mut value = Vec::new();
                for _ in 0..count {
                    value.push(reader.u32be("attribute_indices")?);
                }
                value
            },
            points: {
                let count = reader.prefix_varint("points")?;
                if count > 700 {
                    return Err(WireError::OutOfRange {
                        field: "points",
                        max: 700,
                        value: count,
                    });
                }
                let mut value = Vec::new();
                for _ in 0..count {
                    value.push(reader.u32be("points")?);
                }
                value
            },
        })
    }

    /// Encode one `msg.request-spend-attribute-points` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        writer.prefix_varint(self.attribute_indices.len() as u64)?;
        for value in &self.attribute_indices {
            writer.u32be(*value);
        }
        writer.prefix_varint(self.points.len() as u64)?;
        for value in &self.points {
            writer.u32be(*value);
        }
        Ok(())
    }
}

/// `flow.world-entry.rung.self-identification` — one Atlas card.
///
/// Message card, wire id `1628`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowWorldEntryRungSelfIdentification {
    /// Body field `prefix_lead` (`u8`); meaning unnamed.
    pub prefix_lead: u8,
    /// Body field `identity_guid_prefix` (`guid16`).
    pub identity_guid_prefix: [u8; 16],
    /// Body field `vtable_tag` (`u32be`).
    pub vtable_tag: u32,
    /// Body field `prefix_data` (`bytes(107)`); meaning unnamed.
    pub prefix_data: Opaque,
    /// Body field `grid_side` (`u8`).
    pub grid_side: u8,
    /// Body field `grid_header` (`bytes(2)`); meaning unnamed.
    pub grid_header: Opaque,
    /// Body field `grid_cells` (`bytes(12544)`).
    pub grid_cells: Opaque,
    /// Body field `tail_zeros` (`bytes(10)`); meaning unnamed.
    pub tail_zeros: Opaque,
    /// Body field `tail_lead` (`u8`); meaning unnamed.
    pub tail_lead: u8,
    /// Body field `identity_guid_tail` (`guid16`).
    pub identity_guid_tail: [u8; 16],
}

impl FlowWorldEntryRungSelfIdentification {
    /// The Atlas card id.
    pub const UID: &'static str = "flow.world-entry.rung.self-identification";
    /// The card wire id.
    pub const WIRE_ID: u32 = 1628;

    /// Decode one `flow.world-entry.rung.self-identification` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            prefix_lead: reader.u8("prefix_lead")?,
            identity_guid_prefix: reader.guid16("identity_guid_prefix")?,
            vtable_tag: reader.u32be("vtable_tag")?,
            prefix_data: reader.opaque(
                "prefix_data",
                "flow.world-entry.rung.self-identification.prefix_data",
                107,
            )?,
            grid_side: reader.u8("grid_side")?,
            grid_header: reader.opaque(
                "grid_header",
                "flow.world-entry.rung.self-identification.grid_header",
                2,
            )?,
            grid_cells: reader.opaque(
                "grid_cells",
                "flow.world-entry.rung.self-identification.grid_cells",
                12544,
            )?,
            tail_zeros: reader.opaque(
                "tail_zeros",
                "flow.world-entry.rung.self-identification.tail_zeros",
                10,
            )?,
            tail_lead: reader.u8("tail_lead")?,
            identity_guid_tail: reader.guid16("identity_guid_tail")?,
        })
    }

    /// Encode one `flow.world-entry.rung.self-identification` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u8(self.prefix_lead);
        writer.raw(&self.identity_guid_prefix);
        writer.u32be(self.vtable_tag);
        writer.opaque(&self.prefix_data);
        writer.u8(self.grid_side);
        writer.opaque(&self.grid_header);
        writer.opaque(&self.grid_cells);
        writer.opaque(&self.tail_zeros);
        writer.u8(self.tail_lead);
        writer.raw(&self.identity_guid_tail);
        Ok(())
    }
}

/// `flow.world-entry.rung.level-info` — one Atlas card.
///
/// Message card, wire id `1635`.
#[derive(Debug, Clone, PartialEq)]
pub struct FlowWorldEntryRungLevelInfo {
    /// Body field `level_name` (`prefixed_string`).
    pub level_name: String,
    /// Body field `level_path` (`prefixed_string`).
    pub level_path: String,
    /// Body field `level_bounds` (`vec<f32be>[4]`).
    pub level_bounds: [f32; 4],
    /// Body field `unresolved_u64` (`u64be`); meaning unnamed.
    pub unresolved_u64: u64,
    /// Body field `unresolved_u32` (`u32be`); meaning unnamed.
    pub unresolved_u32: u32,
    /// Body field `session_nonce` (`u64be`).
    pub session_nonce: u64,
    /// Body field `unresolved_group` (`bytes(10)`); meaning unnamed.
    pub unresolved_group: Opaque,
    /// Body field `level_context_key` (`u64be`).
    pub level_context_key: u64,
}

impl FlowWorldEntryRungLevelInfo {
    /// The Atlas card id.
    pub const UID: &'static str = "flow.world-entry.rung.level-info";
    /// The card wire id.
    pub const WIRE_ID: u32 = 1635;

    /// Decode one `flow.world-entry.rung.level-info` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            level_name: reader.prefixed_string("level_name")?,
            level_path: reader.prefixed_string("level_path")?,
            level_bounds: {
                let mut value = [0.0; 4];
                for slot in &mut value {
                    *slot = reader.f32be("level_bounds")?;
                }
                value
            },
            unresolved_u64: reader.u64be("unresolved_u64")?,
            unresolved_u32: reader.u32be("unresolved_u32")?,
            session_nonce: reader.u64be("session_nonce")?,
            unresolved_group: reader.opaque(
                "unresolved_group",
                "flow.world-entry.rung.level-info.unresolved_group",
                10,
            )?,
            level_context_key: reader.u64be("level_context_key")?,
        })
    }

    /// Encode one `flow.world-entry.rung.level-info` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.prefixed_string(&self.level_name)?;
        writer.prefixed_string(&self.level_path)?;
        for value in &self.level_bounds {
            writer.f32be(*value);
        }
        writer.u64be(self.unresolved_u64);
        writer.u32be(self.unresolved_u32);
        writer.u64be(self.session_nonce);
        writer.opaque(&self.unresolved_group);
        writer.u64be(self.level_context_key);
        Ok(())
    }
}

/// `msg.voice-chat-register-service` — one Atlas card.
///
/// Message card, wire id `1643`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgVoiceChatRegisterService {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
}

impl MsgVoiceChatRegisterService {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.voice-chat-register-service";
    /// The card wire id.
    pub const WIRE_ID: u32 = 1643;

    /// Decode one `msg.voice-chat-register-service` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
        })
    }

    /// Encode one `msg.voice-chat-register-service` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        Ok(())
    }
}

/// `msg.contracts-on-lookup-contracts-by-participant` — one Atlas card.
///
/// Message card, wire id `2278`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgContractsOnLookupContractsByParticipant {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
    /// Body field `lookup_id` (`bytes(16)`); meaning unnamed.
    pub lookup_id: Opaque,
    /// Body field `trailing_block` (`bytes(6)`); meaning unnamed.
    pub trailing_block: Opaque,
}

impl MsgContractsOnLookupContractsByParticipant {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.contracts-on-lookup-contracts-by-participant";
    /// The card wire id.
    pub const WIRE_ID: u32 = 2278;

    /// Decode one `msg.contracts-on-lookup-contracts-by-participant` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
            lookup_id: reader.opaque(
                "lookup_id",
                "msg.contracts-on-lookup-contracts-by-participant.lookup_id",
                16,
            )?,
            trailing_block: reader.opaque(
                "trailing_block",
                "msg.contracts-on-lookup-contracts-by-participant.trailing_block",
                6,
            )?,
        })
    }

    /// Encode one `msg.contracts-on-lookup-contracts-by-participant` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        writer.opaque(&self.lookup_id);
        writer.opaque(&self.trailing_block);
        Ok(())
    }
}

/// `msg.territory-detector-attempt-territory-unlock` — one Atlas card.
///
/// Message card, wire id `2297`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgTerritoryDetectorAttemptTerritoryUnlock {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
    /// Body field `unlock_token` (`guid16`); meaning unnamed.
    pub unlock_token: [u8; 16],
    /// Body field `field_c` (`u64be`); meaning unnamed.
    pub field_c: u64,
    /// Body field `field_d` (`u64be`); meaning unnamed.
    pub field_d: u64,
    /// Body field `field_e` (`u16be`); meaning unnamed.
    pub field_e: u16,
    /// Body field `field_f` (`u32be`); meaning unnamed.
    pub field_f: u32,
}

impl MsgTerritoryDetectorAttemptTerritoryUnlock {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.territory-detector-attempt-territory-unlock";
    /// The card wire id.
    pub const WIRE_ID: u32 = 2297;

    /// Decode one `msg.territory-detector-attempt-territory-unlock` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
            unlock_token: reader.guid16("unlock_token")?,
            field_c: reader.u64be("field_c")?,
            field_d: reader.u64be("field_d")?,
            field_e: reader.u16be("field_e")?,
            field_f: reader.u32be("field_f")?,
        })
    }

    /// Encode one `msg.territory-detector-attempt-territory-unlock` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        writer.raw(&self.unlock_token);
        writer.u64be(self.field_c);
        writer.u64be(self.field_d);
        writer.u16be(self.field_e);
        writer.u32be(self.field_f);
        Ok(())
    }
}

/// `msg.receive-settings-from-client` — one Atlas card.
///
/// Message card, wire id `2515`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgReceiveSettingsFromClient {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
    /// Body field `field_c` (`u32be`); meaning unnamed.
    pub field_c: u32,
}

impl MsgReceiveSettingsFromClient {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.receive-settings-from-client";
    /// The card wire id.
    pub const WIRE_ID: u32 = 2515;

    /// Decode one `msg.receive-settings-from-client` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
            field_c: reader.u32be("field_c")?,
        })
    }

    /// Encode one `msg.receive-settings-from-client` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        writer.u32be(self.field_c);
        Ok(())
    }
}

/// `msg.contracts-lookup-contracts-by-participant` — one Atlas card.
///
/// Message card, wire id `2556`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgContractsLookupContractsByParticipant {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
    /// Body field `participant_id` (`bytes(16)`); meaning unnamed.
    pub participant_id: Opaque,
    /// Body field `u32_be_1` (`u32be`); meaning unnamed.
    pub u32_be_1: u32,
    /// Body field `u32_be_2` (`u32be`); meaning unnamed.
    pub u32_be_2: u32,
    /// Body field `u32_be_3` (`u32be`); meaning unnamed.
    pub u32_be_3: u32,
    /// Body field `blob_64` (`prefixed_bytes`); meaning unnamed.
    pub blob_64: Opaque,
    /// Body field `blob_256` (`prefixed_bytes`); meaning unnamed.
    pub blob_256: Opaque,
    /// Body field `count_u32` (`u32be`); meaning unnamed.
    pub count_u32: u32,
    /// Body field `index_ids` (`vec<u32be>`); meaning unnamed.
    pub index_ids: Vec<u32>,
    /// Body field `type_ids` (`vec<u16be>`); meaning unnamed.
    pub type_ids: Vec<u16>,
    /// Body field `trailing_id` (`bytes(16)`); meaning unnamed.
    pub trailing_id: Opaque,
}

impl MsgContractsLookupContractsByParticipant {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.contracts-lookup-contracts-by-participant";
    /// The card wire id.
    pub const WIRE_ID: u32 = 2556;

    /// Decode one `msg.contracts-lookup-contracts-by-participant` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
            participant_id: reader.opaque(
                "participant_id",
                "msg.contracts-lookup-contracts-by-participant.participant_id",
                16,
            )?,
            u32_be_1: reader.u32be("u32_be_1")?,
            u32_be_2: reader.u32be("u32_be_2")?,
            u32_be_3: reader.u32be("u32_be_3")?,
            blob_64: {
                let value = reader.prefixed_opaque(
                    "blob_64",
                    "msg.contracts-lookup-contracts-by-participant.blob_64",
                )?;
                if value.len() as u64 > 64 {
                    return Err(WireError::OutOfRange {
                        field: "blob_64",
                        max: 64,
                        value: value.len() as u64,
                    });
                }
                value
            },
            blob_256: {
                let value = reader.prefixed_opaque(
                    "blob_256",
                    "msg.contracts-lookup-contracts-by-participant.blob_256",
                )?;
                if value.len() as u64 > 256 {
                    return Err(WireError::OutOfRange {
                        field: "blob_256",
                        max: 256,
                        value: value.len() as u64,
                    });
                }
                value
            },
            count_u32: reader.u32be("count_u32")?,
            index_ids: {
                let count = reader.prefix_varint("index_ids")?;
                if count > 3 {
                    return Err(WireError::OutOfRange {
                        field: "index_ids",
                        max: 3,
                        value: count,
                    });
                }
                let mut value = Vec::new();
                for _ in 0..count {
                    value.push(reader.u32be("index_ids")?);
                }
                value
            },
            type_ids: {
                let count = reader.prefix_varint("type_ids")?;
                if count > 25 {
                    return Err(WireError::OutOfRange {
                        field: "type_ids",
                        max: 25,
                        value: count,
                    });
                }
                let mut value = Vec::new();
                for _ in 0..count {
                    value.push(reader.u16be("type_ids")?);
                }
                value
            },
            trailing_id: reader.opaque(
                "trailing_id",
                "msg.contracts-lookup-contracts-by-participant.trailing_id",
                16,
            )?,
        })
    }

    /// Encode one `msg.contracts-lookup-contracts-by-participant` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        writer.opaque(&self.participant_id);
        writer.u32be(self.u32_be_1);
        writer.u32be(self.u32_be_2);
        writer.u32be(self.u32_be_3);
        writer.prefixed_opaque(&self.blob_64)?;
        writer.prefixed_opaque(&self.blob_256)?;
        writer.u32be(self.count_u32);
        writer.prefix_varint(self.index_ids.len() as u64)?;
        for value in &self.index_ids {
            writer.u32be(*value);
        }
        writer.prefix_varint(self.type_ids.len() as u64)?;
        for value in &self.type_ids {
            writer.u16be(*value);
        }
        writer.opaque(&self.trailing_id);
        Ok(())
    }
}

/// `msg.objectives-notify-open-ui-screen` — one Atlas card.
///
/// Message card, wire id `2617`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgObjectivesNotifyOpenUiScreen {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
    /// Body field `screen_id` (`u32be`).
    pub screen_id: u32,
}

impl MsgObjectivesNotifyOpenUiScreen {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.objectives-notify-open-ui-screen";
    /// The card wire id.
    pub const WIRE_ID: u32 = 2617;

    /// Decode one `msg.objectives-notify-open-ui-screen` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
            screen_id: reader.u32be("screen_id")?,
        })
    }

    /// Encode one `msg.objectives-notify-open-ui-screen` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        writer.u32be(self.screen_id);
        Ok(())
    }
}

/// `msg.objectives-set-objective-auto-pinning` — one Atlas card.
///
/// Message card, wire id `2709`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgObjectivesSetObjectiveAutoPinning {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
    /// Body field `auto_pinning_flags` (`vec<bool_byte>`).
    pub auto_pinning_flags: Vec<bool>,
}

impl MsgObjectivesSetObjectiveAutoPinning {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.objectives-set-objective-auto-pinning";
    /// The card wire id.
    pub const WIRE_ID: u32 = 2709;

    /// Decode one `msg.objectives-set-objective-auto-pinning` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
            auto_pinning_flags: {
                let count = reader.prefix_varint("auto_pinning_flags")?;
                if count > 36 {
                    return Err(WireError::OutOfRange {
                        field: "auto_pinning_flags",
                        max: 36,
                        value: count,
                    });
                }
                let mut value = Vec::new();
                for _ in 0..count {
                    value.push(reader.bool_byte("auto_pinning_flags")?);
                }
                value
            },
        })
    }

    /// Encode one `msg.objectives-set-objective-auto-pinning` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        writer.prefix_varint(self.auto_pinning_flags.len() as u64)?;
        for value in &self.auto_pinning_flags {
            writer.u8(u8::from(*value));
        }
        Ok(())
    }
}

/// `msg.event-notification-sync-notifications` — one Atlas card.
///
/// Message card, wire id `3236`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgEventNotificationSyncNotifications {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
    /// Body field `notifications` (`counted(nested(codec.event-notification-entry))`); meaning unnamed.
    pub notifications: Vec<CodecEventNotificationEntry>,
    /// Body field `tail_flag` (`bool_byte`); meaning unnamed.
    pub tail_flag: bool,
}

impl MsgEventNotificationSyncNotifications {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.event-notification-sync-notifications";
    /// The card wire id.
    pub const WIRE_ID: u32 = 3236;

    /// Decode one `msg.event-notification-sync-notifications` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
            notifications: {
                let count = reader.prefix_varint("notifications")?;
                if count > 33_554_432 {
                    return Err(WireError::OutOfRange {
                        field: "notifications",
                        max: 33_554_432,
                        value: count,
                    });
                }
                let mut value = Vec::new();
                for _ in 0..count {
                    value.push(CodecEventNotificationEntry::read_from(reader)?);
                }
                value
            },
            tail_flag: reader.bool_byte("tail_flag")?,
        })
    }

    /// Encode one `msg.event-notification-sync-notifications` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        writer.prefix_varint(self.notifications.len() as u64)?;
        for value in &self.notifications {
            value.write_to(writer)?;
        }
        writer.u8(u8::from(self.tail_flag));
        Ok(())
    }
}

/// `msg.server-equip-item` — one Atlas card.
///
/// Message card, wire id `3895`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgServerEquipItem {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
    /// Body field `backpack_place` (`u32be`).
    pub backpack_place: u32,
    /// Body field `paperdoll_slot` (`u32be`).
    pub paperdoll_slot: u32,
    /// Body field `quantity` (`u32be`).
    pub quantity: u32,
    /// Body field `item_id` (`guid16`).
    pub item_id: [u8; 16],
    /// Body field `field_g` (`bool_byte`); meaning unnamed.
    pub field_g: bool,
}

impl MsgServerEquipItem {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.server-equip-item";
    /// The card wire id.
    pub const WIRE_ID: u32 = 3895;

    /// Decode one `msg.server-equip-item` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
            backpack_place: reader.u32be("backpack_place")?,
            paperdoll_slot: reader.u32be("paperdoll_slot")?,
            quantity: reader.u32be("quantity")?,
            item_id: reader.guid16("item_id")?,
            field_g: reader.bool_byte("field_g")?,
        })
    }

    /// Encode one `msg.server-equip-item` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        writer.u32be(self.backpack_place);
        writer.u32be(self.paperdoll_slot);
        writer.u32be(self.quantity);
        writer.raw(&self.item_id);
        writer.u8(u8::from(self.field_g));
        Ok(())
    }
}

/// `msg.server-unequip-item` — one Atlas card.
///
/// Message card, wire id `3896`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgServerUnequipItem {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
    /// Body field `paperdoll_slot` (`u32be`).
    pub paperdoll_slot: u32,
    /// Body field `backpack_place` (`i32be`).
    pub backpack_place: i32,
    /// Body field `quantity` (`u32be`).
    pub quantity: u32,
    /// Body field `field_f` (`bool_byte`); meaning unnamed.
    pub field_f: bool,
}

impl MsgServerUnequipItem {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.server-unequip-item";
    /// The card wire id.
    pub const WIRE_ID: u32 = 3896;

    /// Decode one `msg.server-unequip-item` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
            paperdoll_slot: reader.u32be("paperdoll_slot")?,
            backpack_place: reader.i32be("backpack_place")?,
            quantity: reader.u32be("quantity")?,
            field_f: reader.bool_byte("field_f")?,
        })
    }

    /// Encode one `msg.server-unequip-item` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        writer.u32be(self.paperdoll_slot);
        writer.i32be(self.backpack_place);
        writer.u32be(self.quantity);
        writer.u8(u8::from(self.field_f));
        Ok(())
    }
}

/// `msg.player-cull-limit-pct-change-request` — one Atlas card.
///
/// Message card, wire id `3967`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgPlayerCullLimitPctChangeRequest {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
    /// Body field `cull_limit_pct` (`u8`); meaning unnamed.
    pub cull_limit_pct: u8,
}

impl MsgPlayerCullLimitPctChangeRequest {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.player-cull-limit-pct-change-request";
    /// The card wire id.
    pub const WIRE_ID: u32 = 3967;

    /// Decode one `msg.player-cull-limit-pct-change-request` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
            cull_limit_pct: reader.u8("cull_limit_pct")?,
        })
    }

    /// Encode one `msg.player-cull-limit-pct-change-request` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        writer.u8(self.cull_limit_pct);
        Ok(())
    }
}

/// `msg.spectated-player-set-is-public` — one Atlas card.
///
/// Message card, wire id `4122`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgSpectatedPlayerSetIsPublic {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
    /// Body field `enabled_flag` (`bool_byte`); meaning unnamed.
    pub enabled_flag: bool,
}

impl MsgSpectatedPlayerSetIsPublic {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.spectated-player-set-is-public";
    /// The card wire id.
    pub const WIRE_ID: u32 = 4122;

    /// Decode one `msg.spectated-player-set-is-public` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
            enabled_flag: reader.bool_byte("enabled_flag")?,
        })
    }

    /// Encode one `msg.spectated-player-set-is-public` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        writer.u8(u8::from(self.enabled_flag));
        Ok(())
    }
}

/// `msg.chat-set-profanity-filter-enabled` — one Atlas card.
///
/// Message card, wire id `4125`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgChatSetProfanityFilterEnabled {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
    /// Body field `enabled_flag` (`bool_byte`); meaning unnamed.
    pub enabled_flag: bool,
}

impl MsgChatSetProfanityFilterEnabled {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.chat-set-profanity-filter-enabled";
    /// The card wire id.
    pub const WIRE_ID: u32 = 4125;

    /// Decode one `msg.chat-set-profanity-filter-enabled` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
            enabled_flag: reader.bool_byte("enabled_flag")?,
        })
    }

    /// Encode one `msg.chat-set-profanity-filter-enabled` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        writer.u8(u8::from(self.enabled_flag));
        Ok(())
    }
}

/// `msg.social-request-streamer-mode-data-sync` — one Atlas card.
///
/// Message card, wire id `4142`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgSocialRequestStreamerModeDataSync {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
    /// Body field `request_payload` (`bytes(2)`); meaning unnamed.
    pub request_payload: Opaque,
}

impl MsgSocialRequestStreamerModeDataSync {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.social-request-streamer-mode-data-sync";
    /// The card wire id.
    pub const WIRE_ID: u32 = 4142;

    /// Decode one `msg.social-request-streamer-mode-data-sync` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
            request_payload: reader.opaque(
                "request_payload",
                "msg.social-request-streamer-mode-data-sync.request_payload",
                2,
            )?,
        })
    }

    /// Encode one `msg.social-request-streamer-mode-data-sync` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        writer.opaque(&self.request_payload);
        Ok(())
    }
}

/// `msg.social-send-available-titles-to-client` — one Atlas card.
///
/// Message card, wire id `4143`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgSocialSendAvailableTitlesToClient {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
}

impl MsgSocialSendAvailableTitlesToClient {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.social-send-available-titles-to-client";
    /// The card wire id.
    pub const WIRE_ID: u32 = 4143;

    /// Decode one `msg.social-send-available-titles-to-client` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
        })
    }

    /// Encode one `msg.social-send-available-titles-to-client` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        Ok(())
    }
}

/// `msg.social-receive-available-titles` — one Atlas card.
///
/// Message card, wire id `4147`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgSocialReceiveAvailableTitles {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
    /// Body field `title_ids` (`vec<u32be>`); meaning unnamed.
    pub title_ids: Vec<u32>,
    /// Body field `title_selection_ids` (`vec<u32be>`); meaning unnamed.
    pub title_selection_ids: Vec<u32>,
}

impl MsgSocialReceiveAvailableTitles {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.social-receive-available-titles";
    /// The card wire id.
    pub const WIRE_ID: u32 = 4147;

    /// Decode one `msg.social-receive-available-titles` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
            title_ids: {
                let count = reader.prefix_varint("title_ids")?;
                let mut value = Vec::new();
                for _ in 0..count {
                    value.push(reader.u32be("title_ids")?);
                }
                value
            },
            title_selection_ids: {
                let count = reader.prefix_varint("title_selection_ids")?;
                let mut value = Vec::new();
                for _ in 0..count {
                    value.push(reader.u32be("title_selection_ids")?);
                }
                value
            },
        })
    }

    /// Encode one `msg.social-receive-available-titles` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        writer.prefix_varint(self.title_ids.len() as u64)?;
        for value in &self.title_ids {
            writer.u32be(*value);
        }
        writer.prefix_varint(self.title_selection_ids.len() as u64)?;
        for value in &self.title_selection_ids {
            writer.u32be(*value);
        }
        Ok(())
    }
}

/// `msg.voice-chat-service-registered` — one Atlas card.
///
/// Message card, wire id `4199`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgVoiceChatServiceRegistered {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
    /// Body field `api_server_uri` (`prefixed_string`).
    pub api_server_uri: String,
    /// Body field `login_token` (`prefixed_string`).
    pub login_token: String,
    /// Body field `realm` (`prefixed_string`).
    pub realm: String,
    /// Body field `service_flag` (`bool_byte`); meaning unnamed.
    pub service_flag: bool,
}

impl MsgVoiceChatServiceRegistered {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.voice-chat-service-registered";
    /// The card wire id.
    pub const WIRE_ID: u32 = 4199;

    /// Decode one `msg.voice-chat-service-registered` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
            api_server_uri: reader.prefixed_string("api_server_uri")?,
            login_token: reader.prefixed_string("login_token")?,
            realm: reader.prefixed_string("realm")?,
            service_flag: reader.bool_byte("service_flag")?,
        })
    }

    /// Encode one `msg.voice-chat-service-registered` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        writer.prefixed_string(&self.api_server_uri)?;
        writer.prefixed_string(&self.login_token)?;
        writer.prefixed_string(&self.realm)?;
        writer.u8(u8::from(self.service_flag));
        Ok(())
    }
}

/// `msg.time-sync-time-change` — one Atlas card.
///
/// Message card, wire id `4246`.
#[derive(Debug, Clone, PartialEq)]
pub struct MsgTimeSyncTimeChange {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
    /// Body field `horizon_angle` (`f32be`); meaning unnamed.
    pub horizon_angle: f32,
    /// Body field `scale_a` (`f32be`); meaning unnamed.
    pub scale_a: f32,
    /// Body field `scale_b` (`f32be`); meaning unnamed.
    pub scale_b: f32,
    /// Body field `day_length_seconds` (`u32be`); meaning unnamed.
    pub day_length_seconds: u32,
    /// Body field `day_phase_index` (`u32be`); meaning unnamed.
    pub day_phase_index: u32,
    /// Body field `day_switch_seconds` (`u32be`); meaning unnamed.
    pub day_switch_seconds: u32,
    /// Body field `hour_seconds` (`u32be`); meaning unnamed.
    pub hour_seconds: u32,
    /// Body field `seconds_per_hour` (`u32be`).
    pub seconds_per_hour: u32,
    /// Body field `half_hour_seconds` (`u32be`).
    pub half_hour_seconds: u32,
    /// Body field `time_of_day` (`u64be`); meaning unnamed.
    pub time_of_day: u64,
    /// Body field `phase_rise_start` (`f32be`); meaning unnamed.
    pub phase_rise_start: f32,
    /// Body field `phase_rise_end` (`f32be`); meaning unnamed.
    pub phase_rise_end: f32,
    /// Body field `phase_set_pos` (`f32be`); meaning unnamed.
    pub phase_set_pos: f32,
    /// Body field `phase_set_end` (`f32be`); meaning unnamed.
    pub phase_set_end: f32,
}

impl MsgTimeSyncTimeChange {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.time-sync-time-change";
    /// The card wire id.
    pub const WIRE_ID: u32 = 4246;

    /// Decode one `msg.time-sync-time-change` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
            horizon_angle: reader.f32be("horizon_angle")?,
            scale_a: reader.f32be("scale_a")?,
            scale_b: reader.f32be("scale_b")?,
            day_length_seconds: reader.u32be("day_length_seconds")?,
            day_phase_index: reader.u32be("day_phase_index")?,
            day_switch_seconds: reader.u32be("day_switch_seconds")?,
            hour_seconds: reader.u32be("hour_seconds")?,
            seconds_per_hour: reader.u32be("seconds_per_hour")?,
            half_hour_seconds: reader.u32be("half_hour_seconds")?,
            time_of_day: reader.u64be("time_of_day")?,
            phase_rise_start: reader.f32be("phase_rise_start")?,
            phase_rise_end: reader.f32be("phase_rise_end")?,
            phase_set_pos: reader.f32be("phase_set_pos")?,
            phase_set_end: reader.f32be("phase_set_end")?,
        })
    }

    /// Encode one `msg.time-sync-time-change` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        writer.f32be(self.horizon_angle);
        writer.f32be(self.scale_a);
        writer.f32be(self.scale_b);
        writer.u32be(self.day_length_seconds);
        writer.u32be(self.day_phase_index);
        writer.u32be(self.day_switch_seconds);
        writer.u32be(self.hour_seconds);
        writer.u32be(self.seconds_per_hour);
        writer.u32be(self.half_hour_seconds);
        writer.u64be(self.time_of_day);
        writer.f32be(self.phase_rise_start);
        writer.f32be(self.phase_rise_end);
        writer.f32be(self.phase_set_pos);
        writer.f32be(self.phase_set_end);
        Ok(())
    }
}

/// `msg.time-sync-day-phase` — one Atlas card.
///
/// Message card, wire id `4247`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgTimeSyncDayPhase {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
    /// Body field `day_phase` (`u32be`); meaning unnamed.
    pub day_phase: u32,
}

impl MsgTimeSyncDayPhase {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.time-sync-day-phase";
    /// The card wire id.
    pub const WIRE_ID: u32 = 4247;

    /// Decode one `msg.time-sync-day-phase` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
            day_phase: reader.u32be("day_phase")?,
        })
    }

    /// Encode one `msg.time-sync-day-phase` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        writer.u32be(self.day_phase);
        Ok(())
    }
}

/// `msg.time-sync-to-client` — one Atlas card.
///
/// Message card, wire id `4248`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgTimeSyncToClient {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
}

impl MsgTimeSyncToClient {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.time-sync-to-client";
    /// The card wire id.
    pub const WIRE_ID: u32 = 4248;

    /// Decode one `msg.time-sync-to-client` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
        })
    }

    /// Encode one `msg.time-sync-to-client` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        Ok(())
    }
}

/// `msg.traversal-sync-auto-traversal-enabled` — one Atlas card.
///
/// Message card, wire id `4272`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgTraversalSyncAutoTraversalEnabled {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
    /// Body field `enabled_flag` (`bool_byte`); meaning unnamed.
    pub enabled_flag: bool,
}

impl MsgTraversalSyncAutoTraversalEnabled {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.traversal-sync-auto-traversal-enabled";
    /// The card wire id.
    pub const WIRE_ID: u32 = 4272;

    /// Decode one `msg.traversal-sync-auto-traversal-enabled` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
            enabled_flag: reader.bool_byte("enabled_flag")?,
        })
    }

    /// Encode one `msg.traversal-sync-auto-traversal-enabled` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        writer.u8(u8::from(self.enabled_flag));
        Ok(())
    }
}

/// `msg.player-ack-level-info-changed` — one Atlas card.
///
/// Message card, wire id `5181`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgPlayerAckLevelInfoChanged {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
    /// Body field `ack_value` (`u8`); meaning unnamed.
    pub ack_value: u8,
}

impl MsgPlayerAckLevelInfoChanged {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.player-ack-level-info-changed";
    /// The card wire id.
    pub const WIRE_ID: u32 = 5181;

    /// Decode one `msg.player-ack-level-info-changed` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
            ack_value: reader.u8("ack_value")?,
        })
    }

    /// Encode one `msg.player-ack-level-info-changed` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        writer.u8(self.ack_value);
        Ok(())
    }
}

/// `msg.mount-dash-toggle-changed` — one Atlas card.
///
/// Message card, wire id `6268`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgMountDashToggleChanged {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
    /// Body field `enabled_flag` (`bool_byte`); meaning unnamed.
    pub enabled_flag: bool,
}

impl MsgMountDashToggleChanged {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.mount-dash-toggle-changed";
    /// The card wire id.
    pub const WIRE_ID: u32 = 6268;

    /// Decode one `msg.mount-dash-toggle-changed` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
            enabled_flag: reader.bool_byte("enabled_flag")?,
        })
    }

    /// Encode one `msg.mount-dash-toggle-changed` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        writer.u8(u8::from(self.enabled_flag));
        Ok(())
    }
}

/// `msg.mount-slow-walk-changed` — one Atlas card.
///
/// Message card, wire id `6271`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgMountSlowWalkChanged {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
    /// Body field `enabled_flag` (`bool_byte`); meaning unnamed.
    pub enabled_flag: bool,
}

impl MsgMountSlowWalkChanged {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.mount-slow-walk-changed";
    /// The card wire id.
    pub const WIRE_ID: u32 = 6271;

    /// Decode one `msg.mount-slow-walk-changed` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
            enabled_flag: reader.bool_byte("enabled_flag")?,
        })
    }

    /// Encode one `msg.mount-slow-walk-changed` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        writer.u8(u8::from(self.enabled_flag));
        Ok(())
    }
}

/// `msg.grid-tracking-update-phasing` — one Atlas card.
///
/// Message card, wire id `6310`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgGridTrackingUpdatePhasing {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
    /// Body field `tail_flags` (`u32be`); meaning unnamed.
    pub tail_flags: u32,
    /// Body field `session_nonce` (`u64be`).
    pub session_nonce: u64,
    /// Body field `tail_tag` (`bytes(6)`); meaning unnamed.
    pub tail_tag: Opaque,
    /// Body field `tail_discriminator` (`u8`); meaning unnamed.
    pub tail_discriminator: u8,
    /// Body field `sequence_counter` (`u8`).
    pub sequence_counter: u8,
}

impl MsgGridTrackingUpdatePhasing {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.grid-tracking-update-phasing";
    /// The card wire id.
    pub const WIRE_ID: u32 = 6310;

    /// Decode one `msg.grid-tracking-update-phasing` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
            tail_flags: reader.u32be("tail_flags")?,
            session_nonce: reader.u64be("session_nonce")?,
            tail_tag: reader.opaque("tail_tag", "msg.grid-tracking-update-phasing.tail_tag", 6)?,
            tail_discriminator: reader.u8("tail_discriminator")?,
            sequence_counter: reader.u8("sequence_counter")?,
        })
    }

    /// Encode one `msg.grid-tracking-update-phasing` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        writer.u32be(self.tail_flags);
        writer.u64be(self.session_nonce);
        writer.opaque(&self.tail_tag);
        writer.u8(self.tail_discriminator);
        writer.u8(self.sequence_counter);
        Ok(())
    }
}

/// `msg.global-storage-receive-storage-search-items` — one Atlas card.
///
/// Message card, wire id `7048`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgGlobalStorageReceiveStorageSearchItems {
    /// Body field `local_facet_id` (`u64be`).
    pub local_facet_id: u64,
    /// Body field `local_actor_id_word0` (`u64be`).
    pub local_actor_id_word0: u64,
    /// Body field `search_id` (`bytes(16)`); meaning unnamed.
    pub search_id: Opaque,
    /// Body field `empty_search_tail` (`bytes(6)`); meaning unnamed.
    pub empty_search_tail: Opaque,
}

impl MsgGlobalStorageReceiveStorageSearchItems {
    /// The Atlas card id.
    pub const UID: &'static str = "msg.global-storage-receive-storage-search-items";
    /// The card wire id.
    pub const WIRE_ID: u32 = 7048;

    /// Decode one `msg.global-storage-receive-storage-search-items` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            local_facet_id: reader.u64be("local_facet_id")?,
            local_actor_id_word0: reader.u64be("local_actor_id_word0")?,
            search_id: reader.opaque(
                "search_id",
                "msg.global-storage-receive-storage-search-items.search_id",
                16,
            )?,
            empty_search_tail: reader.opaque(
                "empty_search_tail",
                "msg.global-storage-receive-storage-search-items.empty_search_tail",
                6,
            )?,
        })
    }

    /// Encode one `msg.global-storage-receive-storage-search-items` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.local_facet_id);
        writer.u64be(self.local_actor_id_word0);
        writer.opaque(&self.search_id);
        writer.opaque(&self.empty_search_tail);
        Ok(())
    }
}

/// `codec.alc-replicated-state` — one Atlas card.
///
/// Presence-masked sub-codec card (no wire id).
/// Its body is a two-level presence mask: one group mask byte, then for
/// each present group a member mask, then the present members' bodies in
/// ascending member order. A member level whose members do not fit one
/// seven-bit byte is read as a continuation sequence: its top bit asks for
/// a further mask byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecAlcReplicatedState {
    /// The `group_mask` mask: bit i set means group i is
    /// on the wire.
    pub group_mask: u64,
    /// The present groups, ascending by group index.
    pub groups: Vec<CodecAlcReplicatedStateGroup>,
}

/// One present group of [`CodecAlcReplicatedState`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecAlcReplicatedStateGroup {
    /// The `entry_mask` mask: bit i set means member i is
    /// on the wire. A level that needs more than one byte accumulates its
    /// members across the sequence, low-first.
    pub entry_mask: u64,
    /// The present members, ascending by member index.
    pub entries: Vec<CodecAlcReplicatedStateEntry>,
}

/// One present member of a [`CodecAlcReplicatedStateGroup`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecAlcReplicatedStateEntry {
    /// Group 0 member 0, `idRel`.
    IdRel(u8),
    /// Group 0 member 1, `timeOffsetRel`.
    TimeOffsetRel(u8),
    /// Group 0 member 2, `slayerSeqTimeRel0`.
    SlayerSeqTimeRel0(u8),
    /// Group 0 member 3, `slayerSeqTimeAbs0`.
    SlayerSeqTimeAbs0(u16),
    /// Group 0 member 4, `slayerSeqTimeRel1`.
    SlayerSeqTimeRel1(u8),
    /// Group 0 member 5, `slayerSeqTimeAbs1`.
    SlayerSeqTimeAbs1(u16),
    /// Group 0 member 6, `slayerSeqTimeRel2`.
    SlayerSeqTimeRel2(u8),
    /// Group 0 member 7, `slayerSeqTimeAbs2`.
    SlayerSeqTimeAbs2(u16),
    /// Group 0 member 8, `slayerSeqTimeRel3`.
    SlayerSeqTimeRel3(u8),
    /// Group 0 member 9, `slayerSeqTimeAbs3`.
    SlayerSeqTimeAbs3(u16),
    /// Group 0 member 10, `worldPosRel`.
    WorldPosRel(Opaque),
    /// Group 0 member 12, `lookDir`.
    LookDir(Opaque),
    /// Group 0 member 13, `slayerStateId0`.
    SlayerStateId0(u64),
    /// Group 0 member 14, `slayerStateIdStarted0`.
    SlayerStateIdStarted0(u16),
    /// Group 0 member 15, `slayerSequenceId0`.
    SlayerSequenceId0(u64),
    /// Group 0 member 16, `slayerStateId1`.
    SlayerStateId1(u64),
    /// Group 0 member 17, `slayerStateIdStarted1`.
    SlayerStateIdStarted1(u16),
    /// Group 0 member 18, `slayerSequenceId1`.
    SlayerSequenceId1(u64),
    /// Group 0 member 19, `slayerStateId2`.
    SlayerStateId2(u64),
    /// Group 0 member 20, `slayerStateIdStarted2`.
    SlayerStateIdStarted2(u16),
    /// Group 0 member 21, `slayerSequenceId2`.
    SlayerSequenceId2(u64),
    /// Group 0 member 22, `slayerStateId3`.
    SlayerStateId3(u64),
    /// Group 0 member 23, `slayerStateIdStarted3`.
    SlayerStateIdStarted3(u16),
    /// Group 0 member 24, `slayerSequenceId3`.
    SlayerSequenceId3(u64),
    /// Group 0 member 25, `idAbs`.
    IdAbs(u8),
    /// Group 0 member 26, `timeOffsetAbs`.
    TimeOffsetAbs(u8),
    /// Group 0 member 27, `worldPosAbs`.
    WorldPosAbs(Opaque),
    /// Group 0 member 36, `wpnaccrystance`.
    Wpnaccrystance(u16),
    /// Group 0 member 40, `timeAnchor`.
    TimeAnchor(u64),
    /// Group 0 member 47, `slayerScriptLayers`.
    SlayerScriptLayers(u8),
    /// Group 0 member 48, `slayerScriptFlags`.
    SlayerScriptFlags(u64),
}

impl CodecAlcReplicatedState {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.alc-replicated-state";

    /// Decode one `codec.alc-replicated-state` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, outside a bound
    /// the card states, or its mask selects a group or member the card does
    /// not declare.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, or a mask selects a group
    /// or member the card does not declare.
    #[expect(clippy::too_many_lines, reason = "one arm per declared member")]
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let group_mask = u64::from(reader.u8("group_mask")?);
        let unknown = group_mask & !0b1;
        if unknown != 0 {
            return Err(WireError::UnknownPresence {
                what: "group",
                index: u64::from(unknown.trailing_zeros()),
            });
        }
        let mut groups = Vec::new();
        if group_mask & 0b1 != 0 {
            let entry_mask = reader.mask_varint("entry_mask")?;
            let unknown =
                entry_mask & !0b1_1000_0001_0001_0000_0000_1111_1111_1111_1111_0111_1111_1111;
            if unknown != 0 {
                return Err(WireError::UnknownPresence {
                    what: "member",
                    index: u64::from(unknown.trailing_zeros()),
                });
            }
            let mut entries = Vec::new();
            if entry_mask & (1_u64 << 0) != 0 {
                let value = reader.u8("idRel")?;
                entries.push(CodecAlcReplicatedStateEntry::IdRel(value));
            }
            if entry_mask & (1_u64 << 1) != 0 {
                let value = reader.u8("timeOffsetRel")?;
                entries.push(CodecAlcReplicatedStateEntry::TimeOffsetRel(value));
            }
            if entry_mask & (1_u64 << 2) != 0 {
                let value = reader.u8("slayerSeqTimeRel0")?;
                entries.push(CodecAlcReplicatedStateEntry::SlayerSeqTimeRel0(value));
            }
            if entry_mask & (1_u64 << 3) != 0 {
                let value = reader.u16be("slayerSeqTimeAbs0")?;
                entries.push(CodecAlcReplicatedStateEntry::SlayerSeqTimeAbs0(value));
            }
            if entry_mask & (1_u64 << 4) != 0 {
                let value = reader.u8("slayerSeqTimeRel1")?;
                entries.push(CodecAlcReplicatedStateEntry::SlayerSeqTimeRel1(value));
            }
            if entry_mask & (1_u64 << 5) != 0 {
                let value = reader.u16be("slayerSeqTimeAbs1")?;
                entries.push(CodecAlcReplicatedStateEntry::SlayerSeqTimeAbs1(value));
            }
            if entry_mask & (1_u64 << 6) != 0 {
                let value = reader.u8("slayerSeqTimeRel2")?;
                entries.push(CodecAlcReplicatedStateEntry::SlayerSeqTimeRel2(value));
            }
            if entry_mask & (1_u64 << 7) != 0 {
                let value = reader.u16be("slayerSeqTimeAbs2")?;
                entries.push(CodecAlcReplicatedStateEntry::SlayerSeqTimeAbs2(value));
            }
            if entry_mask & (1_u64 << 8) != 0 {
                let value = reader.u8("slayerSeqTimeRel3")?;
                entries.push(CodecAlcReplicatedStateEntry::SlayerSeqTimeRel3(value));
            }
            if entry_mask & (1_u64 << 9) != 0 {
                let value = reader.u16be("slayerSeqTimeAbs3")?;
                entries.push(CodecAlcReplicatedStateEntry::SlayerSeqTimeAbs3(value));
            }
            if entry_mask & (1_u64 << 10) != 0 {
                let value =
                    reader.opaque("worldPosRel", "codec.alc-replicated-state.worldPosRel", 3)?;
                entries.push(CodecAlcReplicatedStateEntry::WorldPosRel(value));
            }
            if entry_mask & (1_u64 << 12) != 0 {
                let value = reader.opaque("lookDir", "codec.alc-replicated-state.lookDir", 2)?;
                entries.push(CodecAlcReplicatedStateEntry::LookDir(value));
            }
            if entry_mask & (1_u64 << 13) != 0 {
                let value = reader.prefix_varint("slayerStateId0")?;
                entries.push(CodecAlcReplicatedStateEntry::SlayerStateId0(value));
            }
            if entry_mask & (1_u64 << 14) != 0 {
                let value = reader.u16be("slayerStateIdStarted0")?;
                entries.push(CodecAlcReplicatedStateEntry::SlayerStateIdStarted0(value));
            }
            if entry_mask & (1_u64 << 15) != 0 {
                let value = reader.prefix_varint("slayerSequenceId0")?;
                entries.push(CodecAlcReplicatedStateEntry::SlayerSequenceId0(value));
            }
            if entry_mask & (1_u64 << 16) != 0 {
                let value = reader.prefix_varint("slayerStateId1")?;
                entries.push(CodecAlcReplicatedStateEntry::SlayerStateId1(value));
            }
            if entry_mask & (1_u64 << 17) != 0 {
                let value = reader.u16be("slayerStateIdStarted1")?;
                entries.push(CodecAlcReplicatedStateEntry::SlayerStateIdStarted1(value));
            }
            if entry_mask & (1_u64 << 18) != 0 {
                let value = reader.prefix_varint("slayerSequenceId1")?;
                entries.push(CodecAlcReplicatedStateEntry::SlayerSequenceId1(value));
            }
            if entry_mask & (1_u64 << 19) != 0 {
                let value = reader.prefix_varint("slayerStateId2")?;
                entries.push(CodecAlcReplicatedStateEntry::SlayerStateId2(value));
            }
            if entry_mask & (1_u64 << 20) != 0 {
                let value = reader.u16be("slayerStateIdStarted2")?;
                entries.push(CodecAlcReplicatedStateEntry::SlayerStateIdStarted2(value));
            }
            if entry_mask & (1_u64 << 21) != 0 {
                let value = reader.prefix_varint("slayerSequenceId2")?;
                entries.push(CodecAlcReplicatedStateEntry::SlayerSequenceId2(value));
            }
            if entry_mask & (1_u64 << 22) != 0 {
                let value = reader.prefix_varint("slayerStateId3")?;
                entries.push(CodecAlcReplicatedStateEntry::SlayerStateId3(value));
            }
            if entry_mask & (1_u64 << 23) != 0 {
                let value = reader.u16be("slayerStateIdStarted3")?;
                entries.push(CodecAlcReplicatedStateEntry::SlayerStateIdStarted3(value));
            }
            if entry_mask & (1_u64 << 24) != 0 {
                let value = reader.prefix_varint("slayerSequenceId3")?;
                entries.push(CodecAlcReplicatedStateEntry::SlayerSequenceId3(value));
            }
            if entry_mask & (1_u64 << 25) != 0 {
                let value = reader.u8("idAbs")?;
                entries.push(CodecAlcReplicatedStateEntry::IdAbs(value));
            }
            if entry_mask & (1_u64 << 26) != 0 {
                let value = reader.u8("timeOffsetAbs")?;
                entries.push(CodecAlcReplicatedStateEntry::TimeOffsetAbs(value));
            }
            if entry_mask & (1_u64 << 27) != 0 {
                let value =
                    reader.opaque("worldPosAbs", "codec.alc-replicated-state.worldPosAbs", 10)?;
                entries.push(CodecAlcReplicatedStateEntry::WorldPosAbs(value));
            }
            if entry_mask & (1_u64 << 36) != 0 {
                let value = reader.u16be("wpnaccrystance")?;
                entries.push(CodecAlcReplicatedStateEntry::Wpnaccrystance(value));
            }
            if entry_mask & (1_u64 << 40) != 0 {
                let value = reader.u64be("timeAnchor")?;
                entries.push(CodecAlcReplicatedStateEntry::TimeAnchor(value));
            }
            if entry_mask & (1_u64 << 47) != 0 {
                let value = reader.u8("slayerScriptLayers")?;
                entries.push(CodecAlcReplicatedStateEntry::SlayerScriptLayers(value));
            }
            if entry_mask & (1_u64 << 48) != 0 {
                let value = reader.prefix_varint("slayerScriptFlags")?;
                entries.push(CodecAlcReplicatedStateEntry::SlayerScriptFlags(value));
            }
            groups.push(CodecAlcReplicatedStateGroup {
                entry_mask,
                entries,
            });
        }
        Ok(Self { group_mask, groups })
    }

    /// Encode one `codec.alc-replicated-state` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u8(self.group_mask as u8);
        for group in &self.groups {
            writer.mask_varint(group.entry_mask)?;
            for entry in &group.entries {
                match entry {
                    CodecAlcReplicatedStateEntry::IdRel(value)
                    | CodecAlcReplicatedStateEntry::TimeOffsetRel(value)
                    | CodecAlcReplicatedStateEntry::SlayerSeqTimeRel0(value)
                    | CodecAlcReplicatedStateEntry::SlayerSeqTimeRel1(value)
                    | CodecAlcReplicatedStateEntry::SlayerSeqTimeRel2(value)
                    | CodecAlcReplicatedStateEntry::SlayerSeqTimeRel3(value)
                    | CodecAlcReplicatedStateEntry::IdAbs(value)
                    | CodecAlcReplicatedStateEntry::TimeOffsetAbs(value)
                    | CodecAlcReplicatedStateEntry::SlayerScriptLayers(value) => {
                        writer.u8(*value);
                    }
                    CodecAlcReplicatedStateEntry::SlayerSeqTimeAbs0(value)
                    | CodecAlcReplicatedStateEntry::SlayerSeqTimeAbs1(value)
                    | CodecAlcReplicatedStateEntry::SlayerSeqTimeAbs2(value)
                    | CodecAlcReplicatedStateEntry::SlayerSeqTimeAbs3(value)
                    | CodecAlcReplicatedStateEntry::SlayerStateIdStarted0(value)
                    | CodecAlcReplicatedStateEntry::SlayerStateIdStarted1(value)
                    | CodecAlcReplicatedStateEntry::SlayerStateIdStarted2(value)
                    | CodecAlcReplicatedStateEntry::SlayerStateIdStarted3(value)
                    | CodecAlcReplicatedStateEntry::Wpnaccrystance(value) => {
                        writer.u16be(*value);
                    }
                    CodecAlcReplicatedStateEntry::WorldPosRel(value)
                    | CodecAlcReplicatedStateEntry::LookDir(value)
                    | CodecAlcReplicatedStateEntry::WorldPosAbs(value) => {
                        writer.opaque(value);
                    }
                    CodecAlcReplicatedStateEntry::SlayerStateId0(value)
                    | CodecAlcReplicatedStateEntry::SlayerSequenceId0(value)
                    | CodecAlcReplicatedStateEntry::SlayerStateId1(value)
                    | CodecAlcReplicatedStateEntry::SlayerSequenceId1(value)
                    | CodecAlcReplicatedStateEntry::SlayerStateId2(value)
                    | CodecAlcReplicatedStateEntry::SlayerSequenceId2(value)
                    | CodecAlcReplicatedStateEntry::SlayerStateId3(value)
                    | CodecAlcReplicatedStateEntry::SlayerSequenceId3(value)
                    | CodecAlcReplicatedStateEntry::SlayerScriptFlags(value) => {
                        writer.prefix_varint(*value)?;
                    }
                    CodecAlcReplicatedStateEntry::TimeAnchor(value) => {
                        writer.u64be(*value);
                    }
                }
            }
        }
        Ok(())
    }
}

/// `codec.container-component-replicated-state` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecContainerComponentReplicatedState {
    /// Body field `groupMask` (`u8`); meaning unnamed.
    pub group_mask: u8,
    /// Body field `memberMask` (`u8`); meaning unnamed.
    pub member_mask: u8,
    /// Body field `items` (`nested(codec.worn-item-list)`).
    pub items: CodecWornItemList,
    /// Body field `weightLimit` (`u32be`).
    pub weight_limit: u32,
    /// Body field `unnamed` (`u8`); meaning unnamed.
    pub unnamed: u8,
}

impl CodecContainerComponentReplicatedState {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.container-component-replicated-state";

    /// Decode one `codec.container-component-replicated-state` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            group_mask: reader.u8("groupMask")?,
            member_mask: reader.u8("memberMask")?,
            items: CodecWornItemList::read_from(reader)?,
            weight_limit: reader.u32be("weightLimit")?,
            unnamed: reader.u8("unnamed")?,
        })
    }

    /// Encode one `codec.container-component-replicated-state` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u8(self.group_mask);
        writer.u8(self.member_mask);
        self.items.write_to(writer)?;
        writer.u32be(self.weight_limit);
        writer.u8(self.unnamed);
        Ok(())
    }
}

/// `codec.contracts.blob-256` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecContractsBlob256 {
    /// Body field `payload` (`prefixed_bytes`); meaning unnamed.
    pub payload: Opaque,
}

impl CodecContractsBlob256 {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.contracts.blob-256";

    /// Decode one `codec.contracts.blob-256` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            payload: {
                let value =
                    reader.prefixed_opaque("payload", "codec.contracts.blob-256.payload")?;
                if value.len() as u64 > 256 {
                    return Err(WireError::OutOfRange {
                        field: "payload",
                        max: 256,
                        value: value.len() as u64,
                    });
                }
                value
            },
        })
    }

    /// Encode one `codec.contracts.blob-256` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.prefixed_opaque(&self.payload)?;
        Ok(())
    }
}

/// `codec.contracts.blob-64` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecContractsBlob64 {
    /// Body field `payload` (`prefixed_bytes`); meaning unnamed.
    pub payload: Opaque,
}

impl CodecContractsBlob64 {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.contracts.blob-64";

    /// Decode one `codec.contracts.blob-64` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            payload: {
                let value = reader.prefixed_opaque("payload", "codec.contracts.blob-64.payload")?;
                if value.len() as u64 > 64 {
                    return Err(WireError::OutOfRange {
                        field: "payload",
                        max: 64,
                        value: value.len() as u64,
                    });
                }
                value
            },
        })
    }

    /// Encode one `codec.contracts.blob-64` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.prefixed_opaque(&self.payload)?;
        Ok(())
    }
}

/// `codec.contracts.u32-vector-5` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecContractsU32Vector5 {
    /// Body field `values` (`vec<u32be>`); meaning unnamed.
    pub values: Vec<u32>,
}

impl CodecContractsU32Vector5 {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.contracts.u32-vector-5";

    /// Decode one `codec.contracts.u32-vector-5` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            values: {
                let count = reader.prefix_varint("values")?;
                if count > 5 {
                    return Err(WireError::OutOfRange {
                        field: "values",
                        max: 5,
                        value: count,
                    });
                }
                let mut value = Vec::new();
                for _ in 0..count {
                    value.push(reader.u32be("values")?);
                }
                value
            },
        })
    }

    /// Encode one `codec.contracts.u32-vector-5` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.prefix_varint(self.values.len() as u64)?;
        for value in &self.values {
            writer.u32be(*value);
        }
        Ok(())
    }
}

/// `codec.entitlement-balance` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecEntitlementBalance {
    /// Body field `left` (`u32be`); meaning unnamed.
    pub left: u32,
    /// Body field `right` (`u32be`); meaning unnamed.
    pub right: u32,
}

impl CodecEntitlementBalance {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.entitlement-balance";

    /// Decode one `codec.entitlement-balance` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            left: reader.u32be("left")?,
            right: reader.u32be("right")?,
        })
    }

    /// Encode one `codec.entitlement-balance` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u32be(self.left);
        writer.u32be(self.right);
        Ok(())
    }
}

/// `codec.entitlement-balances` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecEntitlementBalances {
    /// Body field `deltaCount` (`prefix_varint`); meaning unnamed.
    pub delta_count: u64,
    /// Body field `delta` (`optional(prefix_varint)`); meaning unnamed.
    pub delta: Option<u64>,
    /// Body field `elements` (`counted(nested(codec.entitlement-balance))`); meaning unnamed.
    pub elements: Vec<CodecEntitlementBalance>,
}

impl CodecEntitlementBalances {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.entitlement-balances";

    /// Decode one `codec.entitlement-balances` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            delta_count: {
                let value = reader.prefix_varint("deltaCount")?;
                if value > 0 {
                    return Err(WireError::OutOfRange {
                        field: "deltaCount",
                        max: 0,
                        value,
                    });
                }
                value
            },
            delta: {
                let flag = reader.u8("delta")?;
                if flag > 1 {
                    return Err(WireError::NotBoolean {
                        field: "delta",
                        value: flag,
                    });
                }
                if flag == 1 {
                    Some(reader.prefix_varint("delta")?)
                } else {
                    None
                }
            },
            elements: {
                let count = reader.prefix_varint("elements")?;
                let mut value = Vec::new();
                for _ in 0..count {
                    value.push(CodecEntitlementBalance::read_from(reader)?);
                }
                value
            },
        })
    }

    /// Encode one `codec.entitlement-balances` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.prefix_varint(self.delta_count)?;
        match &self.delta {
            Some(value) => {
                writer.u8(1);
                writer.prefix_varint(*value)?;
            }
            None => {
                writer.u8(0);
            }
        }
        writer.prefix_varint(self.elements.len() as u64)?;
        for value in &self.elements {
            value.write_to(writer)?;
        }
        Ok(())
    }
}

/// `codec.entitlement-entitlements` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecEntitlementEntitlements {
    /// Body field `deltaCount` (`prefix_varint`); meaning unnamed.
    pub delta_count: u64,
    /// Body field `delta` (`optional(prefix_varint)`); meaning unnamed.
    pub delta: Option<u64>,
    /// Body field `elements` (`counted(nested(codec.entitlement-entry))`); meaning unnamed.
    pub elements: Vec<CodecEntitlementEntry>,
}

impl CodecEntitlementEntitlements {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.entitlement-entitlements";

    /// Decode one `codec.entitlement-entitlements` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            delta_count: {
                let value = reader.prefix_varint("deltaCount")?;
                if value > 0 {
                    return Err(WireError::OutOfRange {
                        field: "deltaCount",
                        max: 0,
                        value,
                    });
                }
                value
            },
            delta: {
                let flag = reader.u8("delta")?;
                if flag > 1 {
                    return Err(WireError::NotBoolean {
                        field: "delta",
                        value: flag,
                    });
                }
                if flag == 1 {
                    Some(reader.prefix_varint("delta")?)
                } else {
                    None
                }
            },
            elements: {
                let count = reader.prefix_varint("elements")?;
                let mut value = Vec::new();
                for _ in 0..count {
                    value.push(CodecEntitlementEntry::read_from(reader)?);
                }
                value
            },
        })
    }

    /// Encode one `codec.entitlement-entitlements` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.prefix_varint(self.delta_count)?;
        match &self.delta {
            Some(value) => {
                writer.u8(1);
                writer.prefix_varint(*value)?;
            }
            None => {
                writer.u8(0);
            }
        }
        writer.prefix_varint(self.elements.len() as u64)?;
        for value in &self.elements {
            value.write_to(writer)?;
        }
        Ok(())
    }
}

/// `codec.entitlement-entry` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecEntitlementEntry {
    /// Body field `entitlement` (`u8`); meaning unnamed.
    pub entitlement: u8,
}

impl CodecEntitlementEntry {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.entitlement-entry";

    /// Decode one `codec.entitlement-entry` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            entitlement: reader.u8("entitlement")?,
        })
    }

    /// Encode one `codec.entitlement-entry` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u8(self.entitlement);
        Ok(())
    }
}

/// `codec.entitlement-received` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecEntitlementReceived {
    /// Body field `received` (`bool_byte`); meaning unnamed.
    pub received: bool,
}

impl CodecEntitlementReceived {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.entitlement-received";

    /// Decode one `codec.entitlement-received` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            received: reader.bool_byte("received")?,
        })
    }

    /// Encode one `codec.entitlement-received` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u8(u8::from(self.received));
        Ok(())
    }
}

/// `codec.entitlement-replicated-state` — one Atlas card.
///
/// Presence-masked sub-codec card (no wire id).
/// Its body is a two-level presence mask: one group mask byte, then for
/// each present group a member mask, then the present members' bodies in
/// ascending member order. A member level whose members do not fit one
/// seven-bit byte is read as a continuation sequence: its top bit asks for
/// a further mask byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecEntitlementReplicatedState {
    /// The `group_mask` mask: bit i set means group i is
    /// on the wire.
    pub group_mask: u64,
    /// The present groups, ascending by group index.
    pub groups: Vec<CodecEntitlementReplicatedStateGroup>,
}

/// One present group of [`CodecEntitlementReplicatedState`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecEntitlementReplicatedStateGroup {
    /// The `entry_mask` mask: bit i set means member i is
    /// on the wire. A level that needs more than one byte accumulates its
    /// members across the sequence, low-first.
    pub entry_mask: u64,
    /// The present members, ascending by member index.
    pub entries: Vec<CodecEntitlementReplicatedStateEntry>,
}

/// One present member of a [`CodecEntitlementReplicatedStateGroup`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecEntitlementReplicatedStateEntry {
    /// Group 0 member 0, `entitlements`.
    Entitlements(CodecEntitlementEntitlements),
    /// Group 0 member 1, `balances`.
    Balances(CodecEntitlementBalances),
    /// Group 0 member 2, `entitlementsReceived`.
    EntitlementsReceived(CodecEntitlementReceived),
}

impl CodecEntitlementReplicatedState {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.entitlement-replicated-state";

    /// Decode one `codec.entitlement-replicated-state` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, outside a bound
    /// the card states, or its mask selects a group or member the card does
    /// not declare.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, or a mask selects a group
    /// or member the card does not declare.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let group_mask = u64::from(reader.u8("group_mask")?);
        let unknown = group_mask & !0b1;
        if unknown != 0 {
            return Err(WireError::UnknownPresence {
                what: "group",
                index: u64::from(unknown.trailing_zeros()),
            });
        }
        let mut groups = Vec::new();
        if group_mask & 0b1 != 0 {
            let mut entry_mask = 0_u64;
            let mut shift = 0_u32;
            loop {
                let byte = reader.u8("entry_mask")?;
                entry_mask |= u64::from(byte & 0x7f) << shift;
                if byte & 0x80 == 0 {
                    break;
                }
                shift += 7;
            }
            let unknown = entry_mask & !0b111;
            if unknown != 0 {
                return Err(WireError::UnknownPresence {
                    what: "member",
                    index: u64::from(unknown.trailing_zeros()),
                });
            }
            let mut entries = Vec::new();
            if entry_mask & (1_u64 << 0) != 0 {
                let value = CodecEntitlementEntitlements::read_from(reader)?;
                entries.push(CodecEntitlementReplicatedStateEntry::Entitlements(value));
            }
            if entry_mask & (1_u64 << 1) != 0 {
                let value = CodecEntitlementBalances::read_from(reader)?;
                entries.push(CodecEntitlementReplicatedStateEntry::Balances(value));
            }
            if entry_mask & (1_u64 << 2) != 0 {
                let value = CodecEntitlementReceived::read_from(reader)?;
                entries.push(CodecEntitlementReplicatedStateEntry::EntitlementsReceived(
                    value,
                ));
            }
            groups.push(CodecEntitlementReplicatedStateGroup {
                entry_mask,
                entries,
            });
        }
        Ok(Self { group_mask, groups })
    }

    /// Encode one `codec.entitlement-replicated-state` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u8(self.group_mask as u8);
        for group in &self.groups {
            let mut rest = group.entry_mask;
            loop {
                let byte = (rest & 0x7f) as u8;
                rest >>= 7;
                if rest != 0 {
                    writer.u8(byte | 0x80);
                } else {
                    writer.u8(byte);
                }
                if rest == 0 {
                    break;
                }
            }
            for entry in &group.entries {
                match entry {
                    CodecEntitlementReplicatedStateEntry::Entitlements(value) => {
                        value.write_to(writer)?;
                    }
                    CodecEntitlementReplicatedStateEntry::Balances(value) => {
                        value.write_to(writer)?;
                    }
                    CodecEntitlementReplicatedStateEntry::EntitlementsReceived(value) => {
                        value.write_to(writer)?;
                    }
                }
            }
        }
        Ok(())
    }
}

/// `codec.event-notification-entry` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecEventNotificationEntry {
    /// Body field `notification_key` (`u32be`); meaning unnamed.
    pub notification_key: u32,
    /// Body field `notification_value` (`u32be`); meaning unnamed.
    pub notification_value: u32,
}

impl CodecEventNotificationEntry {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.event-notification-entry";

    /// Decode one `codec.event-notification-entry` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            notification_key: reader.u32be("notification_key")?,
            notification_value: reader.u32be("notification_value")?,
        })
    }

    /// Encode one `codec.event-notification-entry` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u32be(self.notification_key);
        writer.u32be(self.notification_value);
        Ok(())
    }
}

/// `codec.objectives-active-objective` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecObjectivesActiveObjective {
    /// Body field `u32_a08` (`u32be`); meaning unnamed.
    pub u32_a08: u32,
    /// Body field `u64_a10` (`u64be`); meaning unnamed.
    pub u64_a10: u64,
    /// Body field `u32_a18` (`u32be`); meaning unnamed.
    pub u32_a18: u32,
    /// Body field `guid_a1c` (`bytes(16)`); meaning unnamed.
    pub guid_a1c: Opaque,
    /// Body field `u64_a38` (`u64be`); meaning unnamed.
    pub u64_a38: u64,
    /// Body field `u16_a40` (`u16be`); meaning unnamed.
    pub u16_a40: u16,
    /// Body field `u8_a42` (`u8`); meaning unnamed.
    pub u8_a42: u8,
    /// Body field `u8_a43` (`u8`); meaning unnamed.
    pub u8_a43: u8,
    /// Body field `u8_a44` (`u8`); meaning unnamed.
    pub u8_a44: u8,
    /// Body field `u8_a45` (`u8`); meaning unnamed.
    pub u8_a45: u8,
    /// Body field `u64_a50` (`u64be`); meaning unnamed.
    pub u64_a50: u64,
    /// Body field `u8_a58` (`u8`); meaning unnamed.
    pub u8_a58: u8,
    /// Body field `index_list` (`vec<u32be>`).
    pub index_list: Vec<u32>,
}

impl CodecObjectivesActiveObjective {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.objectives-active-objective";

    /// Decode one `codec.objectives-active-objective` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            u32_a08: reader.u32be("u32_a08")?,
            u64_a10: reader.u64be("u64_a10")?,
            u32_a18: reader.u32be("u32_a18")?,
            guid_a1c: reader.opaque(
                "guid_a1c",
                "codec.objectives-active-objective.guid_a1c",
                16,
            )?,
            u64_a38: reader.u64be("u64_a38")?,
            u16_a40: reader.u16be("u16_a40")?,
            u8_a42: reader.u8("u8_a42")?,
            u8_a43: reader.u8("u8_a43")?,
            u8_a44: reader.u8("u8_a44")?,
            u8_a45: reader.u8("u8_a45")?,
            u64_a50: reader.u64be("u64_a50")?,
            u8_a58: reader.u8("u8_a58")?,
            index_list: {
                let count = reader.prefix_varint("index_list")?;
                if count > 7 {
                    return Err(WireError::OutOfRange {
                        field: "index_list",
                        max: 7,
                        value: count,
                    });
                }
                let mut value = Vec::new();
                for _ in 0..count {
                    value.push(reader.u32be("index_list")?);
                }
                value
            },
        })
    }

    /// Encode one `codec.objectives-active-objective` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u32be(self.u32_a08);
        writer.u64be(self.u64_a10);
        writer.u32be(self.u32_a18);
        writer.opaque(&self.guid_a1c);
        writer.u64be(self.u64_a38);
        writer.u16be(self.u16_a40);
        writer.u8(self.u8_a42);
        writer.u8(self.u8_a43);
        writer.u8(self.u8_a44);
        writer.u8(self.u8_a45);
        writer.u64be(self.u64_a50);
        writer.u8(self.u8_a58);
        writer.prefix_varint(self.index_list.len() as u64)?;
        for value in &self.index_list {
            writer.u32be(*value);
        }
        Ok(())
    }
}

/// `codec.objectives-active-objectives` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecObjectivesActiveObjectives {
    /// Body field `deltaCount` (`prefix_varint`).
    pub delta_count: u64,
    /// Body field `delta` (`optional(prefix_varint)`).
    pub delta: Option<u64>,
    /// Body field `elements` (`counted(nested(codec.objectives-active-objective))`).
    pub elements: Vec<CodecObjectivesActiveObjective>,
}

impl CodecObjectivesActiveObjectives {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.objectives-active-objectives";

    /// Decode one `codec.objectives-active-objectives` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            delta_count: {
                let value = reader.prefix_varint("deltaCount")?;
                if value > 0 {
                    return Err(WireError::OutOfRange {
                        field: "deltaCount",
                        max: 0,
                        value,
                    });
                }
                value
            },
            delta: {
                let flag = reader.u8("delta")?;
                if flag > 1 {
                    return Err(WireError::NotBoolean {
                        field: "delta",
                        value: flag,
                    });
                }
                if flag == 1 {
                    Some(reader.prefix_varint("delta")?)
                } else {
                    None
                }
            },
            elements: {
                let count = reader.prefix_varint("elements")?;
                let mut value = Vec::new();
                for _ in 0..count {
                    value.push(CodecObjectivesActiveObjective::read_from(reader)?);
                }
                value
            },
        })
    }

    /// Encode one `codec.objectives-active-objectives` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.prefix_varint(self.delta_count)?;
        match &self.delta {
            Some(value) => {
                writer.u8(1);
                writer.prefix_varint(*value)?;
            }
            None => {
                writer.u8(0);
            }
        }
        writer.prefix_varint(self.elements.len() as u64)?;
        for value in &self.elements {
            value.write_to(writer)?;
        }
        Ok(())
    }
}

/// `codec.objectives-completed-objectives` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecObjectivesCompletedObjectives {
    /// Body field `elements` (`masked_counted(nested(codec.objectives-tracked-objective))`); meaning unnamed.
    pub elements: Vec<CodecObjectivesTrackedObjective>,
}

impl CodecObjectivesCompletedObjectives {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.objectives-completed-objectives";

    /// Decode one `codec.objectives-completed-objectives` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            elements: {
                let count = reader.prefix_varint("elements")?;
                let mut value = Vec::new();
                let mut index = 0_u64;
                while index < count {
                    let chunk = (count - index).min(8);
                    let mask = reader.u8("elements")?;
                    let wanted = u8::MAX >> (8 - chunk);
                    if mask != wanted {
                        return Err(WireError::UnknownPresence {
                            what: "elements",
                            index: index + u64::from((mask ^ wanted).trailing_zeros()),
                        });
                    }
                    for _ in 0..chunk {
                        value.push(CodecObjectivesTrackedObjective::read_from(reader)?);
                    }
                    index += chunk;
                }
                value
            },
        })
    }

    /// Encode one `codec.objectives-completed-objectives` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.prefix_varint(self.elements.len() as u64)?;
        let mut index = 0;
        while index < self.elements.len() {
            let chunk = (self.elements.len() - index).min(8);
            writer.u8(u8::MAX >> (8 - chunk));
            for item in &self.elements[index..index + chunk] {
                item.write_to(writer)?;
            }
            index += chunk;
        }
        Ok(())
    }
}

/// `codec.objectives-replicated-state` — one Atlas card.
///
/// Presence-masked sub-codec card (no wire id).
/// Its body is a two-level presence mask: one group mask byte, then for
/// each present group a member mask, then the present members' bodies in
/// ascending member order. A member level whose members do not fit one
/// seven-bit byte is read as a continuation sequence: its top bit asks for
/// a further mask byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecObjectivesReplicatedState {
    /// The `group_mask` mask: bit i set means group i is
    /// on the wire.
    pub group_mask: u64,
    /// The present groups, ascending by group index.
    pub groups: Vec<CodecObjectivesReplicatedStateGroup>,
}

/// One present group of [`CodecObjectivesReplicatedState`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecObjectivesReplicatedStateGroup {
    /// The `entry_mask` mask: bit i set means member i is
    /// on the wire. A level that needs more than one byte accumulates its
    /// members across the sequence, low-first.
    pub entry_mask: u64,
    /// The present members, ascending by member index.
    pub entries: Vec<CodecObjectivesReplicatedStateEntry>,
}

/// One present member of a [`CodecObjectivesReplicatedStateGroup`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecObjectivesReplicatedStateEntry {
    /// Group 1 member 1, `trackedObjectives`.
    TrackedObjectives(CodecObjectivesTrackedObjectives),
    /// Group 1 member 2, `completedObjectives`.
    CompletedObjectives(CodecObjectivesCompletedObjectives),
    /// Group 1 member 3, `activeObjectives`.
    ActiveObjectives(CodecObjectivesActiveObjectives),
    /// Group 1 member 4, `taskStates`.
    TaskStates(CodecObjectivesTaskStates),
}

impl CodecObjectivesReplicatedState {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.objectives-replicated-state";

    /// Decode one `codec.objectives-replicated-state` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, outside a bound
    /// the card states, or its mask selects a group or member the card does
    /// not declare.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, or a mask selects a group
    /// or member the card does not declare.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let group_mask = u64::from(reader.u8("group_mask")?);
        let unknown = group_mask & !0b10;
        if unknown != 0 {
            return Err(WireError::UnknownPresence {
                what: "group",
                index: u64::from(unknown.trailing_zeros()),
            });
        }
        let mut groups = Vec::new();
        if group_mask & 0b10 != 0 {
            let mut entry_mask = 0_u64;
            let mut shift = 0_u32;
            loop {
                let byte = reader.u8("entry_mask")?;
                entry_mask |= u64::from(byte & 0x7f) << shift;
                if byte & 0x80 == 0 {
                    break;
                }
                shift += 7;
            }
            let unknown = entry_mask & !0b1_1110;
            if unknown != 0 {
                return Err(WireError::UnknownPresence {
                    what: "member",
                    index: u64::from(unknown.trailing_zeros()),
                });
            }
            let mut entries = Vec::new();
            if entry_mask & (1_u64 << 1) != 0 {
                let value = CodecObjectivesTrackedObjectives::read_from(reader)?;
                entries.push(CodecObjectivesReplicatedStateEntry::TrackedObjectives(
                    value,
                ));
            }
            if entry_mask & (1_u64 << 2) != 0 {
                let value = CodecObjectivesCompletedObjectives::read_from(reader)?;
                entries.push(CodecObjectivesReplicatedStateEntry::CompletedObjectives(
                    value,
                ));
            }
            if entry_mask & (1_u64 << 3) != 0 {
                let value = CodecObjectivesActiveObjectives::read_from(reader)?;
                entries.push(CodecObjectivesReplicatedStateEntry::ActiveObjectives(value));
            }
            if entry_mask & (1_u64 << 4) != 0 {
                let value = CodecObjectivesTaskStates::read_from(reader)?;
                entries.push(CodecObjectivesReplicatedStateEntry::TaskStates(value));
            }
            groups.push(CodecObjectivesReplicatedStateGroup {
                entry_mask,
                entries,
            });
        }
        Ok(Self { group_mask, groups })
    }

    /// Encode one `codec.objectives-replicated-state` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u8(self.group_mask as u8);
        for group in &self.groups {
            let mut rest = group.entry_mask;
            loop {
                let byte = (rest & 0x7f) as u8;
                rest >>= 7;
                if rest != 0 {
                    writer.u8(byte | 0x80);
                } else {
                    writer.u8(byte);
                }
                if rest == 0 {
                    break;
                }
            }
            for entry in &group.entries {
                match entry {
                    CodecObjectivesReplicatedStateEntry::TrackedObjectives(value) => {
                        value.write_to(writer)?;
                    }
                    CodecObjectivesReplicatedStateEntry::CompletedObjectives(value) => {
                        value.write_to(writer)?;
                    }
                    CodecObjectivesReplicatedStateEntry::ActiveObjectives(value) => {
                        value.write_to(writer)?;
                    }
                    CodecObjectivesReplicatedStateEntry::TaskStates(value) => {
                        value.write_to(writer)?;
                    }
                }
            }
        }
        Ok(())
    }
}

/// `codec.objectives-task-state` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecObjectivesTaskState {
    /// Body field `u64_a10` (`u64be`); meaning unnamed.
    pub u64_a10: u64,
    /// Body field `u8_a18` (`u8`); meaning unnamed.
    pub u8_a18: u8,
    /// Body field `u32_a1c` (`u32be`); meaning unnamed.
    pub u32_a1c: u32,
    /// Body field `u32_a20` (`u32be`); meaning unnamed.
    pub u32_a20: u32,
    /// Body field `u8_a24` (`u8`); meaning unnamed.
    pub u8_a24: u8,
}

impl CodecObjectivesTaskState {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.objectives-task-state";

    /// Decode one `codec.objectives-task-state` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            u64_a10: reader.u64be("u64_a10")?,
            u8_a18: reader.u8("u8_a18")?,
            u32_a1c: reader.u32be("u32_a1c")?,
            u32_a20: reader.u32be("u32_a20")?,
            u8_a24: reader.u8("u8_a24")?,
        })
    }

    /// Encode one `codec.objectives-task-state` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.u64_a10);
        writer.u8(self.u8_a18);
        writer.u32be(self.u32_a1c);
        writer.u32be(self.u32_a20);
        writer.u8(self.u8_a24);
        Ok(())
    }
}

/// `codec.objectives-task-states` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecObjectivesTaskStates {
    /// Body field `deltaCount` (`prefix_varint`).
    pub delta_count: u64,
    /// Body field `delta` (`optional(prefix_varint)`).
    pub delta: Option<u64>,
    /// Body field `elements` (`counted(nested(codec.objectives-task-state))`).
    pub elements: Vec<CodecObjectivesTaskState>,
}

impl CodecObjectivesTaskStates {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.objectives-task-states";

    /// Decode one `codec.objectives-task-states` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            delta_count: {
                let value = reader.prefix_varint("deltaCount")?;
                if value > 0 {
                    return Err(WireError::OutOfRange {
                        field: "deltaCount",
                        max: 0,
                        value,
                    });
                }
                value
            },
            delta: {
                let flag = reader.u8("delta")?;
                if flag > 1 {
                    return Err(WireError::NotBoolean {
                        field: "delta",
                        value: flag,
                    });
                }
                if flag == 1 {
                    Some(reader.prefix_varint("delta")?)
                } else {
                    None
                }
            },
            elements: {
                let count = reader.prefix_varint("elements")?;
                let mut value = Vec::new();
                for _ in 0..count {
                    value.push(CodecObjectivesTaskState::read_from(reader)?);
                }
                value
            },
        })
    }

    /// Encode one `codec.objectives-task-states` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.prefix_varint(self.delta_count)?;
        match &self.delta {
            Some(value) => {
                writer.u8(1);
                writer.prefix_varint(*value)?;
            }
            None => {
                writer.u8(0);
            }
        }
        writer.prefix_varint(self.elements.len() as u64)?;
        for value in &self.elements {
            value.write_to(writer)?;
        }
        Ok(())
    }
}

/// `codec.objectives-tracked-objective` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecObjectivesTrackedObjective {
    /// Body field `id` (`prefix_varint64`); meaning unnamed.
    pub id: u64,
    /// Body field `delta` (`optional(prefix_varint64)`); meaning unnamed.
    pub delta: Option<u64>,
    /// Body field `value` (`u64be`); meaning unnamed.
    pub value: u64,
}

impl CodecObjectivesTrackedObjective {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.objectives-tracked-objective";

    /// Decode one `codec.objectives-tracked-objective` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            id: reader.prefix_varint64("id")?,
            delta: {
                let flag = reader.u8("delta")?;
                if flag > 1 {
                    return Err(WireError::NotBoolean {
                        field: "delta",
                        value: flag,
                    });
                }
                if flag == 1 {
                    Some(reader.prefix_varint64("delta")?)
                } else {
                    None
                }
            },
            value: reader.u64be("value")?,
        })
    }

    /// Encode one `codec.objectives-tracked-objective` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.prefix_varint64(self.id)?;
        match &self.delta {
            Some(value) => {
                writer.u8(1);
                writer.prefix_varint64(*value)?;
            }
            None => {
                writer.u8(0);
            }
        }
        writer.u64be(self.value);
        Ok(())
    }
}

/// `codec.objectives-tracked-objectives` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecObjectivesTrackedObjectives {
    /// Replace the entire selection, including an explicit clear.
    Snapshot {
        /// Optional member counter; absence leaves it unchanged.
        counter: Option<u64>,
        /// Complete ordered selection, at most eight IDs.
        ids: Vec<u64>,
    },
    /// Apply a non-empty run of positional changes.
    Changes {
        /// Body field `elements` (`tracked_list(nested(codec.objectives-tracked-objective))`); meaning unnamed.
        elements: Vec<CodecObjectivesTrackedObjective>,
    },
}

impl CodecObjectivesTrackedObjectives {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.objectives-tracked-objectives";

    /// Decode one `codec.objectives-tracked-objectives` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self::Changes {
            elements: {
                let count = reader.prefix_varint("elements")?;

                if count == 0 {
                    let counter = match reader.u8("counter_present")? {
                        0 => None,
                        1 => Some(reader.prefix_varint64("counter")?),
                        _ => {
                            return Err(WireError::Unexpected {
                                field: "counter_present",
                            });
                        }
                    };
                    let length = reader.prefix_varint("objective_ids")?;
                    if length > 8 {
                        return Err(WireError::OutOfRange {
                            field: "objective_ids",
                            max: 8,
                            value: length,
                        });
                    }
                    let mut ids = Vec::new();
                    for _ in 0..length {
                        ids.push(reader.u64be("objective_id")?);
                    }
                    return Ok(Self::Snapshot { counter, ids });
                }
                let mut value = Vec::new();
                let mut index = 0_u64;
                while index < count {
                    let chunk = (count - index).min(8);
                    let mask = reader.u8("elements")?;
                    let wanted = u8::MAX >> (8 - chunk);
                    if mask != wanted {
                        return Err(WireError::UnknownPresence {
                            what: "elements",
                            index: index + u64::from((mask ^ wanted).trailing_zeros()),
                        });
                    }
                    for _ in 0..chunk {
                        value.push(CodecObjectivesTrackedObjective::read_from(reader)?);
                    }
                    index += chunk;
                }
                value
            },
        })
    }

    /// Encode one `codec.objectives-tracked-objectives` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        let elements = match self {
            Self::Snapshot { counter, ids } => {
                if ids.len() > 8 {
                    return Err(WireError::OutOfRange {
                        field: "objective_ids",
                        max: 8,
                        value: ids.len() as u64,
                    });
                }
                writer.prefix_varint(0)?;
                writer.u8(u8::from(counter.is_some()));
                if let Some(value) = counter {
                    writer.prefix_varint64(*value)?;
                }
                writer.prefix_varint(ids.len() as u64)?;
                for id in ids {
                    writer.u64be(*id);
                }
                return Ok(());
            }
            Self::Changes { elements } if elements.is_empty() => {
                return Err(WireError::Unexpected {
                    field: "empty_changes",
                });
            }
            Self::Changes { elements } => elements,
        };
        writer.prefix_varint(elements.len() as u64)?;
        let mut index = 0;
        while index < elements.len() {
            let chunk = (elements.len() - index).min(8);
            writer.u8(u8::MAX >> (8 - chunk));
            for item in &elements[index..index + chunk] {
                item.write_to(writer)?;
            }
            index += chunk;
        }
        Ok(())
    }
}

/// `codec.paperdoll-owner-state` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecPaperdollOwnerState {
    /// Body field `groupMask` (`u8`).
    pub group_mask: u8,
    /// Body field `group1MemberMask` (`u8`).
    pub group1_member_mask: u8,
    /// Body field `visibleDurability` (`nested(codec.paperdoll-u32-list)`).
    pub visible_durability: CodecPaperdollU32List,
    /// Body field `visibleFullItemData` (`nested(codec.worn-item-list)`).
    pub visible_full_item_data: CodecWornItemList,
    /// Body field `nonVisibleFullItemData` (`nested(codec.worn-item-list)`).
    pub non_visible_full_item_data: CodecWornItemList,
    /// Body field `nonVisiblePaperdollSlots` (`nested(codec.paperdoll-u32-list)`).
    pub non_visible_paperdoll_slots: CodecPaperdollU32List,
    /// Body field `nonVisibleDurability` (`nested(codec.paperdoll-u32-list)`).
    pub non_visible_durability: CodecPaperdollU32List,
    /// Body field `afterItems` (`bytes(237)`); meaning unnamed.
    pub after_items: Opaque,
    /// Body field `group2MemberMask` (`u8`).
    pub group2_member_mask: u8,
    /// Body field `sheatheMap` (`bitset56le`).
    pub sheathe_map: u64,
    /// Body field `itemSlotsAttachmentStatus` (`bitset56le`).
    pub item_slots_attachment_status: u64,
    /// Body field `activeMap` (`bitset56le`).
    pub active_map: u64,
    /// Body field `visiblePaperdollSlots` (`nested(codec.paperdoll-u32-list)`).
    pub visible_paperdoll_slots: CodecPaperdollU32List,
    /// Body field `visibleItemVisualData` (`nested(codec.worn-item-visual-list)`).
    pub visible_item_visual_data: CodecWornItemVisualList,
}

impl CodecPaperdollOwnerState {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.paperdoll-owner-state";

    /// Decode one `codec.paperdoll-owner-state` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            group_mask: reader.u8("groupMask")?,
            group1_member_mask: reader.u8("group1MemberMask")?,
            visible_durability: CodecPaperdollU32List::read_from(reader)?,
            visible_full_item_data: CodecWornItemList::read_from(reader)?,
            non_visible_full_item_data: CodecWornItemList::read_from(reader)?,
            non_visible_paperdoll_slots: CodecPaperdollU32List::read_from(reader)?,
            non_visible_durability: CodecPaperdollU32List::read_from(reader)?,
            after_items: reader.opaque(
                "afterItems",
                "codec.paperdoll-owner-state.afterItems",
                237,
            )?,
            group2_member_mask: reader.u8("group2MemberMask")?,
            sheathe_map: reader.bitset56le("sheatheMap")?,
            item_slots_attachment_status: reader.bitset56le("itemSlotsAttachmentStatus")?,
            active_map: reader.bitset56le("activeMap")?,
            visible_paperdoll_slots: CodecPaperdollU32List::read_from(reader)?,
            visible_item_visual_data: CodecWornItemVisualList::read_from(reader)?,
        })
    }

    /// Encode one `codec.paperdoll-owner-state` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u8(self.group_mask);
        writer.u8(self.group1_member_mask);
        self.visible_durability.write_to(writer)?;
        self.visible_full_item_data.write_to(writer)?;
        self.non_visible_full_item_data.write_to(writer)?;
        self.non_visible_paperdoll_slots.write_to(writer)?;
        self.non_visible_durability.write_to(writer)?;
        writer.opaque(&self.after_items);
        writer.u8(self.group2_member_mask);
        writer.bitset56le(self.sheathe_map);
        writer.bitset56le(self.item_slots_attachment_status);
        writer.bitset56le(self.active_map);
        self.visible_paperdoll_slots.write_to(writer)?;
        self.visible_item_visual_data.write_to(writer)?;
        Ok(())
    }
}

/// `codec.paperdoll-u32-list` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecPaperdollU32List {
    /// Body field `deltaCount` (`prefix_varint`); meaning unnamed.
    pub delta_count: u64,
    /// Body field `delta` (`optional(prefix_varint)`); meaning unnamed.
    pub delta: Option<u64>,
    /// Body field `elements` (`counted(u32be)`).
    pub elements: Vec<u32>,
}

impl CodecPaperdollU32List {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.paperdoll-u32-list";

    /// Decode one `codec.paperdoll-u32-list` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            delta_count: {
                let value = reader.prefix_varint("deltaCount")?;
                if value > 0 {
                    return Err(WireError::OutOfRange {
                        field: "deltaCount",
                        max: 0,
                        value,
                    });
                }
                value
            },
            delta: {
                let flag = reader.u8("delta")?;
                if flag > 1 {
                    return Err(WireError::NotBoolean {
                        field: "delta",
                        value: flag,
                    });
                }
                if flag == 1 {
                    Some(reader.prefix_varint("delta")?)
                } else {
                    None
                }
            },
            elements: {
                let count = reader.prefix_varint("elements")?;
                let mut value = Vec::new();
                for _ in 0..count {
                    value.push(reader.u32be("elements")?);
                }
                value
            },
        })
    }

    /// Encode one `codec.paperdoll-u32-list` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.prefix_varint(self.delta_count)?;
        match &self.delta {
            Some(value) => {
                writer.u8(1);
                writer.prefix_varint(*value)?;
            }
            None => {
                writer.u8(0);
            }
        }
        writer.prefix_varint(self.elements.len() as u64)?;
        for value in &self.elements {
            writer.u32be(*value);
        }
        Ok(())
    }
}

/// `codec.player-account-in-probation` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecPlayerAccountInProbation {
    /// Body field `value` (`bool_byte`); meaning unnamed.
    pub value: bool,
}

impl CodecPlayerAccountInProbation {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.player-account-in-probation";

    /// Decode one `codec.player-account-in-probation` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            value: reader.bool_byte("value")?,
        })
    }

    /// Encode one `codec.player-account-in-probation` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u8(u8::from(self.value));
        Ok(())
    }
}

/// `codec.player-component-replicated-state` — one Atlas card.
///
/// Presence-masked sub-codec card (no wire id).
/// Its body is a two-level presence mask: one group mask byte, then for
/// each present group a member mask, then the present members' bodies in
/// ascending member order. A member level whose members do not fit one
/// seven-bit byte is read as a continuation sequence: its top bit asks for
/// a further mask byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecPlayerComponentReplicatedState {
    /// The `group_mask` mask: bit i set means group i is
    /// on the wire.
    pub group_mask: u64,
    /// The present groups, ascending by group index.
    pub groups: Vec<CodecPlayerComponentReplicatedStateGroup>,
}

/// One present group of [`CodecPlayerComponentReplicatedState`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecPlayerComponentReplicatedStateGroup {
    /// The `entry_mask` mask: bit i set means member i is
    /// on the wire. A level that needs more than one byte accumulates its
    /// members across the sequence, low-first.
    pub entry_mask: u64,
    /// The present members, ascending by member index.
    pub entries: Vec<CodecPlayerComponentReplicatedStateEntry>,
}

/// One present member of a [`CodecPlayerComponentReplicatedStateGroup`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecPlayerComponentReplicatedStateEntry {
    /// Group 1 member 3, `accountInProbation` (meaning unnamed).
    AccountInProbation(CodecPlayerAccountInProbation),
}

impl CodecPlayerComponentReplicatedState {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.player-component-replicated-state";

    /// Decode one `codec.player-component-replicated-state` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, outside a bound
    /// the card states, or its mask selects a group or member the card does
    /// not declare.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, or a mask selects a group
    /// or member the card does not declare.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let group_mask = u64::from(reader.u8("group_mask")?);
        let unknown = group_mask & !0b10;
        if unknown != 0 {
            return Err(WireError::UnknownPresence {
                what: "group",
                index: u64::from(unknown.trailing_zeros()),
            });
        }
        let mut groups = Vec::new();
        if group_mask & 0b10 != 0 {
            let mut entry_mask = 0_u64;
            let mut shift = 0_u32;
            loop {
                let byte = reader.u8("entry_mask")?;
                entry_mask |= u64::from(byte & 0x7f) << shift;
                if byte & 0x80 == 0 {
                    break;
                }
                shift += 7;
            }
            let unknown = entry_mask & !0b1000;
            if unknown != 0 {
                return Err(WireError::UnknownPresence {
                    what: "member",
                    index: u64::from(unknown.trailing_zeros()),
                });
            }
            let mut entries = Vec::new();
            if entry_mask & (1_u64 << 3) != 0 {
                let value = CodecPlayerAccountInProbation::read_from(reader)?;
                entries.push(CodecPlayerComponentReplicatedStateEntry::AccountInProbation(value));
            }
            groups.push(CodecPlayerComponentReplicatedStateGroup {
                entry_mask,
                entries,
            });
        }
        Ok(Self { group_mask, groups })
    }

    /// Encode one `codec.player-component-replicated-state` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u8(self.group_mask as u8);
        for group in &self.groups {
            let mut rest = group.entry_mask;
            loop {
                let byte = (rest & 0x7f) as u8;
                rest >>= 7;
                if rest != 0 {
                    writer.u8(byte | 0x80);
                } else {
                    writer.u8(byte);
                }
                if rest == 0 {
                    break;
                }
            }
            for entry in &group.entries {
                match entry {
                    CodecPlayerComponentReplicatedStateEntry::AccountInProbation(value) => {
                        value.write_to(writer)?;
                    }
                }
            }
        }
        Ok(())
    }
}

/// `codec.remote-player-identity` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecRemotePlayerIdentity {
    /// Body field `group_mask` (`u8`).
    pub group_mask: u8,
    /// Body field `first_mask` (`u8`).
    pub first_mask: u8,
    /// Body field `character_id_format` (`u8`).
    pub character_id_format: u8,
    /// Body field `character_id` (`guid16`).
    pub character_id: [u8; 16],
    /// Body field `character_name` (`prefixed_string`).
    pub character_name: String,
    /// Body field `home_world_id_format` (`u8`).
    pub home_world_id_format: u8,
    /// Body field `home_world_id` (`guid16`).
    pub home_world_id: [u8; 16],
    /// Body field `player_connected` (`bool_byte`).
    pub player_connected: bool,
    /// Body field `second_mask` (`u8`).
    pub second_mask: u8,
    /// Body field `platform_account_id` (`u64be`).
    pub platform_account_id: u64,
    /// Body field `platform_type` (`u8`); meaning unnamed.
    pub platform_type: u8,
}

impl CodecRemotePlayerIdentity {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.remote-player-identity";

    /// Decode one `codec.remote-player-identity` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            group_mask: reader.u8("group_mask")?,
            first_mask: reader.u8("first_mask")?,
            character_id_format: reader.u8("character_id_format")?,
            character_id: reader.guid16("character_id")?,
            character_name: reader.prefixed_string("character_name")?,
            home_world_id_format: reader.u8("home_world_id_format")?,
            home_world_id: reader.guid16("home_world_id")?,
            player_connected: reader.bool_byte("player_connected")?,
            second_mask: reader.u8("second_mask")?,
            platform_account_id: reader.u64be("platform_account_id")?,
            platform_type: reader.u8("platform_type")?,
        })
    }

    /// Encode one `codec.remote-player-identity` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u8(self.group_mask);
        writer.u8(self.first_mask);
        writer.u8(self.character_id_format);
        writer.raw(&self.character_id);
        writer.prefixed_string(&self.character_name)?;
        writer.u8(self.home_world_id_format);
        writer.raw(&self.home_world_id);
        writer.u8(u8::from(self.player_connected));
        writer.u8(self.second_mask);
        writer.u64be(self.platform_account_id);
        writer.u8(self.platform_type);
        Ok(())
    }
}

/// `codec.remote-player-level` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecRemotePlayerLevel {
    /// Body field `group_mask` (`u8`).
    pub group_mask: u8,
    /// Body field `entry_mask` (`u8`).
    pub entry_mask: u8,
    /// Body field `level_index` (`u32be`).
    pub level_index: u32,
}

impl CodecRemotePlayerLevel {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.remote-player-level";

    /// Decode one `codec.remote-player-level` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            group_mask: reader.u8("group_mask")?,
            entry_mask: reader.u8("entry_mask")?,
            level_index: reader.u32be("level_index")?,
        })
    }

    /// Encode one `codec.remote-player-level` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u8(self.group_mask);
        writer.u8(self.entry_mask);
        writer.u32be(self.level_index);
        Ok(())
    }
}

/// `codec.remote-player-paperdoll` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecRemotePlayerPaperdoll {
    /// Body field `group_mask` (`u8`).
    pub group_mask: u8,
    /// Body field `member_mask` (`u8`).
    pub member_mask: u8,
    /// Body field `sheathe_map` (`bitset56le`).
    pub sheathe_map: u64,
    /// Body field `item_slots_attachment_status` (`bitset56le`).
    pub item_slots_attachment_status: u64,
    /// Body field `active_map` (`bitset56le`).
    pub active_map: u64,
    /// Body field `visible_paperdoll_slots` (`nested(codec.paperdoll-u32-list)`).
    pub visible_paperdoll_slots: CodecPaperdollU32List,
    /// Body field `visible_item_visual_data` (`nested(codec.worn-item-visual-list)`).
    pub visible_item_visual_data: CodecWornItemVisualList,
}

impl CodecRemotePlayerPaperdoll {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.remote-player-paperdoll";

    /// Decode one `codec.remote-player-paperdoll` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            group_mask: reader.u8("group_mask")?,
            member_mask: reader.u8("member_mask")?,
            sheathe_map: reader.bitset56le("sheathe_map")?,
            item_slots_attachment_status: reader.bitset56le("item_slots_attachment_status")?,
            active_map: reader.bitset56le("active_map")?,
            visible_paperdoll_slots: CodecPaperdollU32List::read_from(reader)?,
            visible_item_visual_data: CodecWornItemVisualList::read_from(reader)?,
        })
    }

    /// Encode one `codec.remote-player-paperdoll` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u8(self.group_mask);
        writer.u8(self.member_mask);
        writer.bitset56le(self.sheathe_map);
        writer.bitset56le(self.item_slots_attachment_status);
        writer.bitset56le(self.active_map);
        self.visible_paperdoll_slots.write_to(writer)?;
        self.visible_item_visual_data.write_to(writer)?;
        Ok(())
    }
}

/// `codec.seasons-rewards-replicated-state` — one Atlas card.
///
/// Presence-masked sub-codec card (no wire id).
/// Its body is a two-level presence mask: one group mask byte, then for
/// each present group a member mask, then the present members' bodies in
/// ascending member order. A member level whose members do not fit one
/// seven-bit byte is read as a continuation sequence: its top bit asks for
/// a further mask byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecSeasonsRewardsReplicatedState {
    /// The `group_mask` mask: bit i set means group i is
    /// on the wire.
    pub group_mask: u64,
    /// The present groups, ascending by group index.
    pub groups: Vec<CodecSeasonsRewardsReplicatedStateGroup>,
}

/// One present group of [`CodecSeasonsRewardsReplicatedState`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecSeasonsRewardsReplicatedStateGroup {
    /// The `entry_mask` mask: bit i set means member i is
    /// on the wire. A level that needs more than one byte accumulates its
    /// members across the sequence, low-first.
    pub entry_mask: u64,
    /// The present members, ascending by member index.
    pub entries: Vec<CodecSeasonsRewardsReplicatedStateEntry>,
}

/// One present member of a [`CodecSeasonsRewardsReplicatedStateGroup`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecSeasonsRewardsReplicatedStateEntry {
    /// Group 0 member 0, `cardTemplate`.
    CardTemplate(CodecSeasonsRewardsU8List),
    /// Group 0 member 2, `stampedSquares`.
    StampedSquares(CodecSeasonsRewardsU8List),
    /// Group 0 member 3, `wildStampedSquares`.
    WildStampedSquares(u8),
    /// Group 0 member 4, `rewardClaimed`.
    RewardClaimed(bool),
    /// Group 0 member 5, `rerollCount`.
    RerollCount(u8),
    /// Group 0 member 6, `activitiesTasks`.
    ActivitiesTasks(CodecSeasonsRewardsU64List),
    /// Group 0 member 8, `wildStampCount`.
    WildStampCount(u32),
    /// Group 0 member 9, `wildStampAwardBound`.
    WildStampAwardBound(u32),
}

impl CodecSeasonsRewardsReplicatedState {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.seasons-rewards-replicated-state";

    /// Decode one `codec.seasons-rewards-replicated-state` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, outside a bound
    /// the card states, or its mask selects a group or member the card does
    /// not declare.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, or a mask selects a group
    /// or member the card does not declare.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let group_mask = u64::from(reader.u8("group_mask")?);
        let unknown = group_mask & !0b1;
        if unknown != 0 {
            return Err(WireError::UnknownPresence {
                what: "group",
                index: u64::from(unknown.trailing_zeros()),
            });
        }
        let mut groups = Vec::new();
        if group_mask & 0b1 != 0 {
            let mut entry_mask = 0_u64;
            let mut shift = 0_u32;
            loop {
                let byte = reader.u8("entry_mask")?;
                entry_mask |= u64::from(byte & 0x7f) << shift;
                if byte & 0x80 == 0 {
                    break;
                }
                shift += 7;
            }
            let unknown = entry_mask & !0b11_0111_1101;
            if unknown != 0 {
                return Err(WireError::UnknownPresence {
                    what: "member",
                    index: u64::from(unknown.trailing_zeros()),
                });
            }
            let mut entries = Vec::new();
            if entry_mask & (1_u64 << 0) != 0 {
                let value = CodecSeasonsRewardsU8List::read_from(reader)?;
                entries.push(CodecSeasonsRewardsReplicatedStateEntry::CardTemplate(value));
            }
            if entry_mask & (1_u64 << 2) != 0 {
                let value = CodecSeasonsRewardsU8List::read_from(reader)?;
                entries.push(CodecSeasonsRewardsReplicatedStateEntry::StampedSquares(
                    value,
                ));
            }
            if entry_mask & (1_u64 << 3) != 0 {
                let value = reader.u8("wildStampedSquares")?;
                entries.push(CodecSeasonsRewardsReplicatedStateEntry::WildStampedSquares(
                    value,
                ));
            }
            if entry_mask & (1_u64 << 4) != 0 {
                let value = reader.bool_byte("rewardClaimed")?;
                entries.push(CodecSeasonsRewardsReplicatedStateEntry::RewardClaimed(
                    value,
                ));
            }
            if entry_mask & (1_u64 << 5) != 0 {
                let value = reader.u8("rerollCount")?;
                entries.push(CodecSeasonsRewardsReplicatedStateEntry::RerollCount(value));
            }
            if entry_mask & (1_u64 << 6) != 0 {
                let value = CodecSeasonsRewardsU64List::read_from(reader)?;
                entries.push(CodecSeasonsRewardsReplicatedStateEntry::ActivitiesTasks(
                    value,
                ));
            }
            if entry_mask & (1_u64 << 8) != 0 {
                let value = reader.u32be("wildStampCount")?;
                entries.push(CodecSeasonsRewardsReplicatedStateEntry::WildStampCount(
                    value,
                ));
            }
            if entry_mask & (1_u64 << 9) != 0 {
                let value = reader.u32be("wildStampAwardBound")?;
                entries.push(CodecSeasonsRewardsReplicatedStateEntry::WildStampAwardBound(value));
            }
            groups.push(CodecSeasonsRewardsReplicatedStateGroup {
                entry_mask,
                entries,
            });
        }
        Ok(Self { group_mask, groups })
    }

    /// Encode one `codec.seasons-rewards-replicated-state` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u8(self.group_mask as u8);
        for group in &self.groups {
            let mut rest = group.entry_mask;
            loop {
                let byte = (rest & 0x7f) as u8;
                rest >>= 7;
                if rest != 0 {
                    writer.u8(byte | 0x80);
                } else {
                    writer.u8(byte);
                }
                if rest == 0 {
                    break;
                }
            }
            for entry in &group.entries {
                match entry {
                    CodecSeasonsRewardsReplicatedStateEntry::CardTemplate(value)
                    | CodecSeasonsRewardsReplicatedStateEntry::StampedSquares(value) => {
                        value.write_to(writer)?;
                    }
                    CodecSeasonsRewardsReplicatedStateEntry::WildStampedSquares(value)
                    | CodecSeasonsRewardsReplicatedStateEntry::RerollCount(value) => {
                        writer.u8(*value);
                    }
                    CodecSeasonsRewardsReplicatedStateEntry::RewardClaimed(value) => {
                        writer.u8(u8::from(*value));
                    }
                    CodecSeasonsRewardsReplicatedStateEntry::ActivitiesTasks(value) => {
                        value.write_to(writer)?;
                    }
                    CodecSeasonsRewardsReplicatedStateEntry::WildStampCount(value)
                    | CodecSeasonsRewardsReplicatedStateEntry::WildStampAwardBound(value) => {
                        writer.u32be(*value);
                    }
                }
            }
        }
        Ok(())
    }
}

/// `codec.seasons-rewards-tracked-stat-replicated-state` — one Atlas card.
///
/// Presence-masked sub-codec card (no wire id).
/// Its body is a two-level presence mask: one group mask byte, then for
/// each present group a member mask, then the present members' bodies in
/// ascending member order. A member level whose members do not fit one
/// seven-bit byte is read as a continuation sequence: its top bit asks for
/// a further mask byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecSeasonsRewardsTrackedStatReplicatedState {
    /// The `group_mask` mask: bit i set means group i is
    /// on the wire.
    pub group_mask: u64,
    /// The present groups, ascending by group index.
    pub groups: Vec<CodecSeasonsRewardsTrackedStatReplicatedStateGroup>,
}

/// One present group of [`CodecSeasonsRewardsTrackedStatReplicatedState`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecSeasonsRewardsTrackedStatReplicatedStateGroup {
    /// The `entry_mask` mask: bit i set means member i is
    /// on the wire. A level that needs more than one byte accumulates its
    /// members across the sequence, low-first.
    pub entry_mask: u64,
    /// The present members, ascending by member index.
    pub entries: Vec<CodecSeasonsRewardsTrackedStatReplicatedStateEntry>,
}

/// One present member of a [`CodecSeasonsRewardsTrackedStatReplicatedStateGroup`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecSeasonsRewardsTrackedStatReplicatedStateEntry {
    /// Group 0 member 0, `initialized`.
    Initialized(bool),
    /// Group 0 member 1, `groupList`.
    GroupList(CodecSeasonsRewardsU32List),
    /// Group 0 member 2, `groupCountList`.
    GroupCountList(CodecSeasonsRewardsU16List),
    /// Group 0 member 3, `groupStatIndex`.
    GroupStatIndex(CodecSeasonsRewardsU16List),
    /// Group 0 member 4, `groupStatValue`.
    GroupStatValue(CodecSeasonsRewardsU32List),
}

impl CodecSeasonsRewardsTrackedStatReplicatedState {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.seasons-rewards-tracked-stat-replicated-state";

    /// Decode one `codec.seasons-rewards-tracked-stat-replicated-state` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, outside a bound
    /// the card states, or its mask selects a group or member the card does
    /// not declare.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, or a mask selects a group
    /// or member the card does not declare.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let group_mask = u64::from(reader.u8("group_mask")?);
        let unknown = group_mask & !0b1;
        if unknown != 0 {
            return Err(WireError::UnknownPresence {
                what: "group",
                index: u64::from(unknown.trailing_zeros()),
            });
        }
        let mut groups = Vec::new();
        if group_mask & 0b1 != 0 {
            let mut entry_mask = 0_u64;
            let mut shift = 0_u32;
            loop {
                let byte = reader.u8("entry_mask")?;
                entry_mask |= u64::from(byte & 0x7f) << shift;
                if byte & 0x80 == 0 {
                    break;
                }
                shift += 7;
            }
            let unknown = entry_mask & !0b1_1111;
            if unknown != 0 {
                return Err(WireError::UnknownPresence {
                    what: "member",
                    index: u64::from(unknown.trailing_zeros()),
                });
            }
            let mut entries = Vec::new();
            if entry_mask & (1_u64 << 0) != 0 {
                let value = reader.bool_byte("initialized")?;
                entries
                    .push(CodecSeasonsRewardsTrackedStatReplicatedStateEntry::Initialized(value));
            }
            if entry_mask & (1_u64 << 1) != 0 {
                let value = CodecSeasonsRewardsU32List::read_from(reader)?;
                entries.push(CodecSeasonsRewardsTrackedStatReplicatedStateEntry::GroupList(value));
            }
            if entry_mask & (1_u64 << 2) != 0 {
                let value = CodecSeasonsRewardsU16List::read_from(reader)?;
                entries.push(
                    CodecSeasonsRewardsTrackedStatReplicatedStateEntry::GroupCountList(value),
                );
            }
            if entry_mask & (1_u64 << 3) != 0 {
                let value = CodecSeasonsRewardsU16List::read_from(reader)?;
                entries.push(
                    CodecSeasonsRewardsTrackedStatReplicatedStateEntry::GroupStatIndex(value),
                );
            }
            if entry_mask & (1_u64 << 4) != 0 {
                let value = CodecSeasonsRewardsU32List::read_from(reader)?;
                entries.push(
                    CodecSeasonsRewardsTrackedStatReplicatedStateEntry::GroupStatValue(value),
                );
            }
            groups.push(CodecSeasonsRewardsTrackedStatReplicatedStateGroup {
                entry_mask,
                entries,
            });
        }
        Ok(Self { group_mask, groups })
    }

    /// Encode one `codec.seasons-rewards-tracked-stat-replicated-state` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u8(self.group_mask as u8);
        for group in &self.groups {
            let mut rest = group.entry_mask;
            loop {
                let byte = (rest & 0x7f) as u8;
                rest >>= 7;
                if rest != 0 {
                    writer.u8(byte | 0x80);
                } else {
                    writer.u8(byte);
                }
                if rest == 0 {
                    break;
                }
            }
            for entry in &group.entries {
                match entry {
                    CodecSeasonsRewardsTrackedStatReplicatedStateEntry::Initialized(value) => {
                        writer.u8(u8::from(*value));
                    }
                    CodecSeasonsRewardsTrackedStatReplicatedStateEntry::GroupList(value)
                    | CodecSeasonsRewardsTrackedStatReplicatedStateEntry::GroupStatValue(value) => {
                        value.write_to(writer)?;
                    }
                    CodecSeasonsRewardsTrackedStatReplicatedStateEntry::GroupCountList(value)
                    | CodecSeasonsRewardsTrackedStatReplicatedStateEntry::GroupStatIndex(value) => {
                        value.write_to(writer)?;
                    }
                }
            }
        }
        Ok(())
    }
}

/// `codec.seasons-rewards-u16-list` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecSeasonsRewardsU16List {
    /// Body field `deltaCount` (`prefix_varint`); meaning unnamed.
    pub delta_count: u64,
    /// Body field `delta` (`optional(prefix_varint)`); meaning unnamed.
    pub delta: Option<u64>,
    /// Body field `elements` (`counted(u16be)`); meaning unnamed.
    pub elements: Vec<u16>,
}

impl CodecSeasonsRewardsU16List {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.seasons-rewards-u16-list";

    /// Decode one `codec.seasons-rewards-u16-list` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            delta_count: {
                let value = reader.prefix_varint("deltaCount")?;
                if value > 0 {
                    return Err(WireError::OutOfRange {
                        field: "deltaCount",
                        max: 0,
                        value,
                    });
                }
                value
            },
            delta: {
                let flag = reader.u8("delta")?;
                if flag > 1 {
                    return Err(WireError::NotBoolean {
                        field: "delta",
                        value: flag,
                    });
                }
                if flag == 1 {
                    Some(reader.prefix_varint("delta")?)
                } else {
                    None
                }
            },
            elements: {
                let count = reader.prefix_varint("elements")?;
                let mut value = Vec::new();
                for _ in 0..count {
                    value.push(reader.u16be("elements")?);
                }
                value
            },
        })
    }

    /// Encode one `codec.seasons-rewards-u16-list` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.prefix_varint(self.delta_count)?;
        match &self.delta {
            Some(value) => {
                writer.u8(1);
                writer.prefix_varint(*value)?;
            }
            None => {
                writer.u8(0);
            }
        }
        writer.prefix_varint(self.elements.len() as u64)?;
        for value in &self.elements {
            writer.u16be(*value);
        }
        Ok(())
    }
}

/// `codec.seasons-rewards-u32-list` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecSeasonsRewardsU32List {
    /// Body field `deltaCount` (`prefix_varint`); meaning unnamed.
    pub delta_count: u64,
    /// Body field `delta` (`optional(prefix_varint)`); meaning unnamed.
    pub delta: Option<u64>,
    /// Body field `elements` (`counted(u32be)`); meaning unnamed.
    pub elements: Vec<u32>,
}

impl CodecSeasonsRewardsU32List {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.seasons-rewards-u32-list";

    /// Decode one `codec.seasons-rewards-u32-list` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            delta_count: {
                let value = reader.prefix_varint("deltaCount")?;
                if value > 0 {
                    return Err(WireError::OutOfRange {
                        field: "deltaCount",
                        max: 0,
                        value,
                    });
                }
                value
            },
            delta: {
                let flag = reader.u8("delta")?;
                if flag > 1 {
                    return Err(WireError::NotBoolean {
                        field: "delta",
                        value: flag,
                    });
                }
                if flag == 1 {
                    Some(reader.prefix_varint("delta")?)
                } else {
                    None
                }
            },
            elements: {
                let count = reader.prefix_varint("elements")?;
                let mut value = Vec::new();
                for _ in 0..count {
                    value.push(reader.u32be("elements")?);
                }
                value
            },
        })
    }

    /// Encode one `codec.seasons-rewards-u32-list` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.prefix_varint(self.delta_count)?;
        match &self.delta {
            Some(value) => {
                writer.u8(1);
                writer.prefix_varint(*value)?;
            }
            None => {
                writer.u8(0);
            }
        }
        writer.prefix_varint(self.elements.len() as u64)?;
        for value in &self.elements {
            writer.u32be(*value);
        }
        Ok(())
    }
}

/// `codec.seasons-rewards-u64-list` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecSeasonsRewardsU64List {
    /// Body field `deltaCount` (`prefix_varint`); meaning unnamed.
    pub delta_count: u64,
    /// Body field `delta` (`optional(prefix_varint)`); meaning unnamed.
    pub delta: Option<u64>,
    /// Body field `elements` (`counted(u64be)`); meaning unnamed.
    pub elements: Vec<u64>,
}

impl CodecSeasonsRewardsU64List {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.seasons-rewards-u64-list";

    /// Decode one `codec.seasons-rewards-u64-list` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            delta_count: {
                let value = reader.prefix_varint("deltaCount")?;
                if value > 0 {
                    return Err(WireError::OutOfRange {
                        field: "deltaCount",
                        max: 0,
                        value,
                    });
                }
                value
            },
            delta: {
                let flag = reader.u8("delta")?;
                if flag > 1 {
                    return Err(WireError::NotBoolean {
                        field: "delta",
                        value: flag,
                    });
                }
                if flag == 1 {
                    Some(reader.prefix_varint("delta")?)
                } else {
                    None
                }
            },
            elements: {
                let count = reader.prefix_varint("elements")?;
                let mut value = Vec::new();
                for _ in 0..count {
                    value.push(reader.u64be("elements")?);
                }
                value
            },
        })
    }

    /// Encode one `codec.seasons-rewards-u64-list` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.prefix_varint(self.delta_count)?;
        match &self.delta {
            Some(value) => {
                writer.u8(1);
                writer.prefix_varint(*value)?;
            }
            None => {
                writer.u8(0);
            }
        }
        writer.prefix_varint(self.elements.len() as u64)?;
        for value in &self.elements {
            writer.u64be(*value);
        }
        Ok(())
    }
}

/// `codec.seasons-rewards-u8` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecSeasonsRewardsU8 {
    /// Body field `value` (`u8`); meaning unnamed.
    pub value: u8,
}

impl CodecSeasonsRewardsU8 {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.seasons-rewards-u8";

    /// Decode one `codec.seasons-rewards-u8` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            value: reader.u8("value")?,
        })
    }

    /// Encode one `codec.seasons-rewards-u8` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u8(self.value);
        Ok(())
    }
}

/// `codec.seasons-rewards-u8-list` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecSeasonsRewardsU8List {
    /// Body field `deltaCount` (`prefix_varint`); meaning unnamed.
    pub delta_count: u64,
    /// Body field `delta` (`optional(prefix_varint)`); meaning unnamed.
    pub delta: Option<u64>,
    /// Body field `elements` (`counted(nested(codec.seasons-rewards-u8))`); meaning unnamed.
    pub elements: Vec<CodecSeasonsRewardsU8>,
}

impl CodecSeasonsRewardsU8List {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.seasons-rewards-u8-list";

    /// Decode one `codec.seasons-rewards-u8-list` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            delta_count: {
                let value = reader.prefix_varint("deltaCount")?;
                if value > 0 {
                    return Err(WireError::OutOfRange {
                        field: "deltaCount",
                        max: 0,
                        value,
                    });
                }
                value
            },
            delta: {
                let flag = reader.u8("delta")?;
                if flag > 1 {
                    return Err(WireError::NotBoolean {
                        field: "delta",
                        value: flag,
                    });
                }
                if flag == 1 {
                    Some(reader.prefix_varint("delta")?)
                } else {
                    None
                }
            },
            elements: {
                let count = reader.prefix_varint("elements")?;
                let mut value = Vec::new();
                for _ in 0..count {
                    value.push(CodecSeasonsRewardsU8::read_from(reader)?);
                }
                value
            },
        })
    }

    /// Encode one `codec.seasons-rewards-u8-list` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.prefix_varint(self.delta_count)?;
        match &self.delta {
            Some(value) => {
                writer.u8(1);
                writer.prefix_varint(*value)?;
            }
            None => {
                writer.u8(0);
            }
        }
        writer.prefix_varint(self.elements.len() as u64)?;
        for value in &self.elements {
            value.write_to(writer)?;
        }
        Ok(())
    }
}

/// `codec.social-replicated-state` — one Atlas card.
///
/// Presence-masked sub-codec card (no wire id).
/// Its body is a two-level presence mask: one group mask byte, then for
/// each present group a member mask, then the present members' bodies in
/// ascending member order. A member level whose members do not fit one
/// seven-bit byte is read as a continuation sequence: its top bit asks for
/// a further mask byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecSocialReplicatedState {
    /// The `group_mask` mask: bit i set means group i is
    /// on the wire.
    pub group_mask: u64,
    /// The present groups, ascending by group index.
    pub groups: Vec<CodecSocialReplicatedStateGroup>,
}

/// One present group of [`CodecSocialReplicatedState`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecSocialReplicatedStateGroup {
    /// The `entry_mask` mask: bit i set means member i is
    /// on the wire. A level that needs more than one byte accumulates its
    /// members across the sequence, low-first.
    pub entry_mask: u64,
    /// The present members, ascending by member index.
    pub entries: Vec<CodecSocialReplicatedStateEntry>,
}

/// One present member of a [`CodecSocialReplicatedStateGroup`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecSocialReplicatedStateEntry {
    /// Group 1 member 3, `lastDailyResetTime`.
    LastDailyResetTime(u64),
    /// Group 1 member 4, `friends`.
    Friends(CodecSocialStringSet),
    /// Group 1 member 5, `friendInvites`.
    FriendInvites(CodecSocialStringSet),
}

impl CodecSocialReplicatedState {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.social-replicated-state";

    /// Decode one `codec.social-replicated-state` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, outside a bound
    /// the card states, or its mask selects a group or member the card does
    /// not declare.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, or a mask selects a group
    /// or member the card does not declare.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let group_mask = u64::from(reader.u8("group_mask")?);
        let unknown = group_mask & !0b10;
        if unknown != 0 {
            return Err(WireError::UnknownPresence {
                what: "group",
                index: u64::from(unknown.trailing_zeros()),
            });
        }
        let mut groups = Vec::new();
        if group_mask & 0b10 != 0 {
            let mut entry_mask = 0_u64;
            let mut shift = 0_u32;
            loop {
                let byte = reader.u8("entry_mask")?;
                entry_mask |= u64::from(byte & 0x7f) << shift;
                if byte & 0x80 == 0 {
                    break;
                }
                shift += 7;
            }
            let unknown = entry_mask & !0b11_1000;
            if unknown != 0 {
                return Err(WireError::UnknownPresence {
                    what: "member",
                    index: u64::from(unknown.trailing_zeros()),
                });
            }
            let mut entries = Vec::new();
            if entry_mask & (1_u64 << 3) != 0 {
                let value = reader.u64be("lastDailyResetTime")?;
                entries.push(CodecSocialReplicatedStateEntry::LastDailyResetTime(value));
            }
            if entry_mask & (1_u64 << 4) != 0 {
                let value = CodecSocialStringSet::read_from(reader)?;
                entries.push(CodecSocialReplicatedStateEntry::Friends(value));
            }
            if entry_mask & (1_u64 << 5) != 0 {
                let value = CodecSocialStringSet::read_from(reader)?;
                entries.push(CodecSocialReplicatedStateEntry::FriendInvites(value));
            }
            groups.push(CodecSocialReplicatedStateGroup {
                entry_mask,
                entries,
            });
        }
        Ok(Self { group_mask, groups })
    }

    /// Encode one `codec.social-replicated-state` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u8(self.group_mask as u8);
        for group in &self.groups {
            let mut rest = group.entry_mask;
            loop {
                let byte = (rest & 0x7f) as u8;
                rest >>= 7;
                if rest != 0 {
                    writer.u8(byte | 0x80);
                } else {
                    writer.u8(byte);
                }
                if rest == 0 {
                    break;
                }
            }
            for entry in &group.entries {
                match entry {
                    CodecSocialReplicatedStateEntry::LastDailyResetTime(value) => {
                        writer.u64be(*value);
                    }
                    CodecSocialReplicatedStateEntry::Friends(value)
                    | CodecSocialReplicatedStateEntry::FriendInvites(value) => {
                        value.write_to(writer)?;
                    }
                }
            }
        }
        Ok(())
    }
}

/// `codec.social-string` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecSocialString {
    /// Body field `value` (`prefixed_string`); meaning unnamed.
    pub value: String,
}

impl CodecSocialString {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.social-string";

    /// Decode one `codec.social-string` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            value: reader.prefixed_string("value")?,
        })
    }

    /// Encode one `codec.social-string` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.prefixed_string(&self.value)?;
        Ok(())
    }
}

/// `codec.social-string-set` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecSocialStringSet {
    /// Body field `deltaCount` (`prefix_varint`); meaning unnamed.
    pub delta_count: u64,
    /// Body field `delta` (`optional(prefix_varint)`); meaning unnamed.
    pub delta: Option<u64>,
    /// Body field `elements` (`counted(nested(codec.social-string))`); meaning unnamed.
    pub elements: Vec<CodecSocialString>,
}

impl CodecSocialStringSet {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.social-string-set";

    /// Decode one `codec.social-string-set` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            delta_count: {
                let value = reader.prefix_varint("deltaCount")?;
                if value > 0 {
                    return Err(WireError::OutOfRange {
                        field: "deltaCount",
                        max: 0,
                        value,
                    });
                }
                value
            },
            delta: {
                let flag = reader.u8("delta")?;
                if flag > 1 {
                    return Err(WireError::NotBoolean {
                        field: "delta",
                        value: flag,
                    });
                }
                if flag == 1 {
                    Some(reader.prefix_varint("delta")?)
                } else {
                    None
                }
            },
            elements: {
                let count = reader.prefix_varint("elements")?;
                let mut value = Vec::new();
                for _ in 0..count {
                    value.push(CodecSocialString::read_from(reader)?);
                }
                value
            },
        })
    }

    /// Encode one `codec.social-string-set` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.prefix_varint(self.delta_count)?;
        match &self.delta {
            Some(value) => {
                writer.u8(1);
                writer.prefix_varint(*value)?;
            }
            None => {
                writer.u8(0);
            }
        }
        writer.prefix_varint(self.elements.len() as u64)?;
        for value in &self.elements {
            value.write_to(writer)?;
        }
        Ok(())
    }
}

/// `codec.status-effects-component-replicated-state` — one Atlas card.
///
/// Presence-masked sub-codec card (no wire id).
/// Its body is a two-level presence mask: one group mask byte, then for
/// each present group a member mask, then the present members' bodies in
/// ascending member order. A member level whose members do not fit one
/// seven-bit byte is read as a continuation sequence: its top bit asks for
/// a further mask byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecStatusEffectsComponentReplicatedState {
    /// The `group_mask` mask: bit i set means group i is
    /// on the wire.
    pub group_mask: u64,
    /// The present groups, ascending by group index.
    pub groups: Vec<CodecStatusEffectsComponentReplicatedStateGroup>,
}

/// One present group of [`CodecStatusEffectsComponentReplicatedState`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecStatusEffectsComponentReplicatedStateGroup {
    /// The `entry_mask` mask: bit i set means member i is
    /// on the wire. A level that needs more than one byte accumulates its
    /// members across the sequence, low-first.
    pub entry_mask: u64,
    /// The present members, ascending by member index.
    pub entries: Vec<CodecStatusEffectsComponentReplicatedStateEntry>,
}

/// One present member of a [`CodecStatusEffectsComponentReplicatedStateGroup`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecStatusEffectsComponentReplicatedStateEntry {
    /// Group 1 member 1, `m_lightweightLocalEffectsMap`.
    MLightweightLocalEffectsMap(CodecStatusEffectsEntries),
}

impl CodecStatusEffectsComponentReplicatedState {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.status-effects-component-replicated-state";

    /// Decode one `codec.status-effects-component-replicated-state` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, outside a bound
    /// the card states, or its mask selects a group or member the card does
    /// not declare.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, or a mask selects a group
    /// or member the card does not declare.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let group_mask = u64::from(reader.u8("group_mask")?);
        let unknown = group_mask & !0b10;
        if unknown != 0 {
            return Err(WireError::UnknownPresence {
                what: "group",
                index: u64::from(unknown.trailing_zeros()),
            });
        }
        let mut groups = Vec::new();
        if group_mask & 0b10 != 0 {
            let mut entry_mask = 0_u64;
            let mut shift = 0_u32;
            loop {
                let byte = reader.u8("entry_mask")?;
                entry_mask |= u64::from(byte & 0x7f) << shift;
                if byte & 0x80 == 0 {
                    break;
                }
                shift += 7;
            }
            let unknown = entry_mask & !0b10;
            if unknown != 0 {
                return Err(WireError::UnknownPresence {
                    what: "member",
                    index: u64::from(unknown.trailing_zeros()),
                });
            }
            let mut entries = Vec::new();
            if entry_mask & (1_u64 << 1) != 0 {
                let value = CodecStatusEffectsEntries::read_from(reader)?;
                entries.push(
                    CodecStatusEffectsComponentReplicatedStateEntry::MLightweightLocalEffectsMap(
                        value,
                    ),
                );
            }
            groups.push(CodecStatusEffectsComponentReplicatedStateGroup {
                entry_mask,
                entries,
            });
        }
        Ok(Self { group_mask, groups })
    }

    /// Encode one `codec.status-effects-component-replicated-state` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u8(self.group_mask as u8);
        for group in &self.groups {
            let mut rest = group.entry_mask;
            loop {
                let byte = (rest & 0x7f) as u8;
                rest >>= 7;
                if rest != 0 {
                    writer.u8(byte | 0x80);
                } else {
                    writer.u8(byte);
                }
                if rest == 0 {
                    break;
                }
            }
            for entry in &group.entries {
                match entry {
                    CodecStatusEffectsComponentReplicatedStateEntry::MLightweightLocalEffectsMap(value) => {
                        value.write_to(writer)?;
                    }
                }
            }
        }
        Ok(())
    }
}

/// `codec.status-effects-entries` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecStatusEffectsEntries {
    /// Body field `deltaCount` (`prefix_varint`); meaning unnamed.
    pub delta_count: u64,
    /// Body field `delta` (`optional(prefix_varint)`); meaning unnamed.
    pub delta: Option<u64>,
    /// Body field `elements` (`counted(nested(codec.status-effects-entry))`); meaning unnamed.
    pub elements: Vec<CodecStatusEffectsEntry>,
}

impl CodecStatusEffectsEntries {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.status-effects-entries";

    /// Decode one `codec.status-effects-entries` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            delta_count: {
                let value = reader.prefix_varint("deltaCount")?;
                if value > 0 {
                    return Err(WireError::OutOfRange {
                        field: "deltaCount",
                        max: 0,
                        value,
                    });
                }
                value
            },
            delta: {
                let flag = reader.u8("delta")?;
                if flag > 1 {
                    return Err(WireError::NotBoolean {
                        field: "delta",
                        value: flag,
                    });
                }
                if flag == 1 {
                    Some(reader.prefix_varint("delta")?)
                } else {
                    None
                }
            },
            elements: {
                let count = reader.prefix_varint("elements")?;
                let mut value = Vec::new();
                for _ in 0..count {
                    value.push(CodecStatusEffectsEntry::read_from(reader)?);
                }
                value
            },
        })
    }

    /// Encode one `codec.status-effects-entries` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.prefix_varint(self.delta_count)?;
        match &self.delta {
            Some(value) => {
                writer.u8(1);
                writer.prefix_varint(*value)?;
            }
            None => {
                writer.u8(0);
            }
        }
        writer.prefix_varint(self.elements.len() as u64)?;
        for value in &self.elements {
            value.write_to(writer)?;
        }
        Ok(())
    }
}

/// `codec.status-effects-entry` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecStatusEffectsEntry {
    /// Body field `u16_a00` (`u16be`); meaning unnamed.
    pub u16_a00: u16,
    /// Body field `u64_a08` (`u64be`); meaning unnamed.
    pub u64_a08: u64,
}

impl CodecStatusEffectsEntry {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.status-effects-entry";

    /// Decode one `codec.status-effects-entry` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            u16_a00: reader.u16be("u16_a00")?,
            u64_a08: reader.u64be("u64_a08")?,
        })
    }

    /// Encode one `codec.status-effects-entry` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u16be(self.u16_a00);
        writer.u64be(self.u64_a08);
        Ok(())
    }
}

/// `codec.transmog-appearance` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecTransmogAppearance {
    /// Body field `id` (`prefix_varint`); meaning unnamed.
    pub id: u64,
    /// Body field `delta` (`optional(prefix_varint)`); meaning unnamed.
    pub delta: Option<u64>,
    /// Body field `value` (`u64be`); meaning unnamed.
    pub value: u64,
}

impl CodecTransmogAppearance {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.transmog-appearance";

    /// Decode one `codec.transmog-appearance` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            id: reader.prefix_varint("id")?,
            delta: {
                let flag = reader.u8("delta")?;
                if flag > 1 {
                    return Err(WireError::NotBoolean {
                        field: "delta",
                        value: flag,
                    });
                }
                if flag == 1 {
                    Some(reader.prefix_varint("delta")?)
                } else {
                    None
                }
            },
            value: reader.u64be("value")?,
        })
    }

    /// Encode one `codec.transmog-appearance` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.prefix_varint(self.id)?;
        match &self.delta {
            Some(value) => {
                writer.u8(1);
                writer.prefix_varint(*value)?;
            }
            None => {
                writer.u8(0);
            }
        }
        writer.u64be(self.value);
        Ok(())
    }
}

/// `codec.transmog-appearance-list` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecTransmogAppearanceList {
    /// Body field `deltaCount` (`prefix_varint`); meaning unnamed.
    pub delta_count: u64,
    /// Body field `delta` (`optional(prefix_varint)`); meaning unnamed.
    pub delta: Option<u64>,
    /// Body field `elements` (`counted(u64be)`); meaning unnamed.
    pub elements: Vec<u64>,
}

impl CodecTransmogAppearanceList {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.transmog-appearance-list";

    /// Decode one `codec.transmog-appearance-list` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            delta_count: {
                let value = reader.prefix_varint("deltaCount")?;
                if value > 0 {
                    return Err(WireError::OutOfRange {
                        field: "deltaCount",
                        max: 0,
                        value,
                    });
                }
                value
            },
            delta: {
                let flag = reader.u8("delta")?;
                if flag > 1 {
                    return Err(WireError::NotBoolean {
                        field: "delta",
                        value: flag,
                    });
                }
                if flag == 1 {
                    Some(reader.prefix_varint("delta")?)
                } else {
                    None
                }
            },
            elements: {
                let count = reader.prefix_varint("elements")?;
                let mut value = Vec::new();
                for _ in 0..count {
                    value.push(reader.u64be("elements")?);
                }
                value
            },
        })
    }

    /// Encode one `codec.transmog-appearance-list` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.prefix_varint(self.delta_count)?;
        match &self.delta {
            Some(value) => {
                writer.u8(1);
                writer.prefix_varint(*value)?;
            }
            None => {
                writer.u8(0);
            }
        }
        writer.prefix_varint(self.elements.len() as u64)?;
        for value in &self.elements {
            writer.u64be(*value);
        }
        Ok(())
    }
}

/// `codec.transmog-appearance-map` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecTransmogAppearanceMap {
    /// Body field `elements` (`masked_counted(nested(codec.transmog-appearance))`); meaning unnamed.
    pub elements: Vec<CodecTransmogAppearance>,
}

impl CodecTransmogAppearanceMap {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.transmog-appearance-map";

    /// Decode one `codec.transmog-appearance-map` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            elements: {
                let count = reader.prefix_varint("elements")?;
                let mut value = Vec::new();
                let mut index = 0_u64;
                while index < count {
                    let chunk = (count - index).min(8);
                    let mask = reader.u8("elements")?;
                    let wanted = u8::MAX >> (8 - chunk);
                    if mask != wanted {
                        return Err(WireError::UnknownPresence {
                            what: "elements",
                            index: index + u64::from((mask ^ wanted).trailing_zeros()),
                        });
                    }
                    for _ in 0..chunk {
                        value.push(CodecTransmogAppearance::read_from(reader)?);
                    }
                    index += chunk;
                }
                value
            },
        })
    }

    /// Encode one `codec.transmog-appearance-map` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.prefix_varint(self.elements.len() as u64)?;
        let mut index = 0;
        while index < self.elements.len() {
            let chunk = (self.elements.len() - index).min(8);
            writer.u8(u8::MAX >> (8 - chunk));
            for item in &self.elements[index..index + chunk] {
                item.write_to(writer)?;
            }
            index += chunk;
        }
        Ok(())
    }
}

/// `codec.transmog-inventory-ready` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecTransmogInventoryReady {
    /// Body field `ready` (`bool_byte`); meaning unnamed.
    pub ready: bool,
}

impl CodecTransmogInventoryReady {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.transmog-inventory-ready";

    /// Decode one `codec.transmog-inventory-ready` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            ready: reader.bool_byte("ready")?,
        })
    }

    /// Encode one `codec.transmog-inventory-ready` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u8(u8::from(self.ready));
        Ok(())
    }
}

/// `codec.transmog-replicated-state` — one Atlas card.
///
/// Presence-masked sub-codec card (no wire id).
/// Its body is a two-level presence mask: one group mask byte, then for
/// each present group a member mask, then the present members' bodies in
/// ascending member order. A member level whose members do not fit one
/// seven-bit byte is read as a continuation sequence: its top bit asks for
/// a further mask byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecTransmogReplicatedState {
    /// The `group_mask` mask: bit i set means group i is
    /// on the wire.
    pub group_mask: u64,
    /// The present groups, ascending by group index.
    pub groups: Vec<CodecTransmogReplicatedStateGroup>,
}

/// One present group of [`CodecTransmogReplicatedState`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecTransmogReplicatedStateGroup {
    /// The `entry_mask` mask: bit i set means member i is
    /// on the wire. A level that needs more than one byte accumulates its
    /// members across the sequence, low-first.
    pub entry_mask: u64,
    /// The present members, ascending by member index.
    pub entries: Vec<CodecTransmogReplicatedStateEntry>,
}

/// One present member of a [`CodecTransmogReplicatedStateGroup`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecTransmogReplicatedStateEntry {
    /// Group 0 member 0, `capturedArmorAppearances`.
    CapturedArmorAppearances(CodecTransmogAppearanceMap),
    /// Group 0 member 1, `capturedWeaponAppearances`.
    CapturedWeaponAppearances(CodecTransmogAppearanceList),
    /// Group 0 member 2, `ownedArmorAppearances`.
    OwnedArmorAppearances(CodecTransmogAppearanceMap),
    /// Group 0 member 3, `ownedWeaponAppearances`.
    OwnedWeaponAppearances(CodecTransmogAppearanceMap),
    /// Group 0 member 4, `inventoryServicesReady`.
    InventoryServicesReady(CodecTransmogInventoryReady),
}

impl CodecTransmogReplicatedState {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.transmog-replicated-state";

    /// Decode one `codec.transmog-replicated-state` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, outside a bound
    /// the card states, or its mask selects a group or member the card does
    /// not declare.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, or a mask selects a group
    /// or member the card does not declare.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let group_mask = u64::from(reader.u8("group_mask")?);
        let unknown = group_mask & !0b1;
        if unknown != 0 {
            return Err(WireError::UnknownPresence {
                what: "group",
                index: u64::from(unknown.trailing_zeros()),
            });
        }
        let mut groups = Vec::new();
        if group_mask & 0b1 != 0 {
            let mut entry_mask = 0_u64;
            let mut shift = 0_u32;
            loop {
                let byte = reader.u8("entry_mask")?;
                entry_mask |= u64::from(byte & 0x7f) << shift;
                if byte & 0x80 == 0 {
                    break;
                }
                shift += 7;
            }
            let unknown = entry_mask & !0b1_1111;
            if unknown != 0 {
                return Err(WireError::UnknownPresence {
                    what: "member",
                    index: u64::from(unknown.trailing_zeros()),
                });
            }
            let mut entries = Vec::new();
            if entry_mask & (1_u64 << 0) != 0 {
                let value = CodecTransmogAppearanceMap::read_from(reader)?;
                entries.push(CodecTransmogReplicatedStateEntry::CapturedArmorAppearances(
                    value,
                ));
            }
            if entry_mask & (1_u64 << 1) != 0 {
                let value = CodecTransmogAppearanceList::read_from(reader)?;
                entries.push(CodecTransmogReplicatedStateEntry::CapturedWeaponAppearances(value));
            }
            if entry_mask & (1_u64 << 2) != 0 {
                let value = CodecTransmogAppearanceMap::read_from(reader)?;
                entries.push(CodecTransmogReplicatedStateEntry::OwnedArmorAppearances(
                    value,
                ));
            }
            if entry_mask & (1_u64 << 3) != 0 {
                let value = CodecTransmogAppearanceMap::read_from(reader)?;
                entries.push(CodecTransmogReplicatedStateEntry::OwnedWeaponAppearances(
                    value,
                ));
            }
            if entry_mask & (1_u64 << 4) != 0 {
                let value = CodecTransmogInventoryReady::read_from(reader)?;
                entries.push(CodecTransmogReplicatedStateEntry::InventoryServicesReady(
                    value,
                ));
            }
            groups.push(CodecTransmogReplicatedStateGroup {
                entry_mask,
                entries,
            });
        }
        Ok(Self { group_mask, groups })
    }

    /// Encode one `codec.transmog-replicated-state` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u8(self.group_mask as u8);
        for group in &self.groups {
            let mut rest = group.entry_mask;
            loop {
                let byte = (rest & 0x7f) as u8;
                rest >>= 7;
                if rest != 0 {
                    writer.u8(byte | 0x80);
                } else {
                    writer.u8(byte);
                }
                if rest == 0 {
                    break;
                }
            }
            for entry in &group.entries {
                match entry {
                    CodecTransmogReplicatedStateEntry::CapturedArmorAppearances(value)
                    | CodecTransmogReplicatedStateEntry::OwnedArmorAppearances(value)
                    | CodecTransmogReplicatedStateEntry::OwnedWeaponAppearances(value) => {
                        value.write_to(writer)?;
                    }
                    CodecTransmogReplicatedStateEntry::CapturedWeaponAppearances(value) => {
                        value.write_to(writer)?;
                    }
                    CodecTransmogReplicatedStateEntry::InventoryServicesReady(value) => {
                        value.write_to(writer)?;
                    }
                }
            }
        }
        Ok(())
    }
}

/// `codec.worn-item` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecWornItem {
    /// Body field `packed` (`u64be`); meaning unnamed.
    pub packed: u64,
    /// Body field `durability` (`prefix_varint`).
    pub durability: u64,
    /// Body field `serial` (`prefix_varint`); meaning unnamed.
    pub serial: u64,
    /// Body field `gearScore` (`prefix_varint`).
    pub gear_score: u64,
    /// Body field `perk1` (`prefix_varint`).
    pub perk1: u64,
    /// Body field `perk2` (`prefix_varint`).
    pub perk2: u64,
    /// Body field `perk3` (`prefix_varint`).
    pub perk3: u64,
    /// Body field `perk4` (`prefix_varint`).
    pub perk4: u64,
    /// Body field `perk5` (`prefix_varint`).
    pub perk5: u64,
    /// Body field `reservedBeforeInstance` (`u32be`); meaning unnamed.
    pub reserved_before_instance: u32,
    /// Body field `instance` (`guid16`).
    pub instance: [u8; 16],
    /// Body field `flags` (`u8`); meaning unnamed.
    pub flags: u8,
    /// Body field `reservedAfterInstance` (`u64be`); meaning unnamed.
    pub reserved_after_instance: u64,
}

impl CodecWornItem {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.worn-item";

    /// Decode one `codec.worn-item` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            packed: reader.u64be("packed")?,
            durability: reader.prefix_varint("durability")?,
            serial: reader.prefix_varint("serial")?,
            gear_score: reader.prefix_varint("gearScore")?,
            perk1: reader.prefix_varint("perk1")?,
            perk2: reader.prefix_varint("perk2")?,
            perk3: reader.prefix_varint("perk3")?,
            perk4: reader.prefix_varint("perk4")?,
            perk5: reader.prefix_varint("perk5")?,
            reserved_before_instance: reader.u32be("reservedBeforeInstance")?,
            instance: reader.guid16("instance")?,
            flags: reader.u8("flags")?,
            reserved_after_instance: reader.u64be("reservedAfterInstance")?,
        })
    }

    /// Encode one `codec.worn-item` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.u64be(self.packed);
        writer.prefix_varint(self.durability)?;
        writer.prefix_varint(self.serial)?;
        writer.prefix_varint(self.gear_score)?;
        writer.prefix_varint(self.perk1)?;
        writer.prefix_varint(self.perk2)?;
        writer.prefix_varint(self.perk3)?;
        writer.prefix_varint(self.perk4)?;
        writer.prefix_varint(self.perk5)?;
        writer.u32be(self.reserved_before_instance);
        writer.raw(&self.instance);
        writer.u8(self.flags);
        writer.u64be(self.reserved_after_instance);
        Ok(())
    }
}

/// `codec.worn-item-list` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecWornItemList {
    /// Body field `deltaCount` (`prefix_varint`); meaning unnamed.
    pub delta_count: u64,
    /// Body field `delta` (`optional(prefix_varint)`); meaning unnamed.
    pub delta: Option<u64>,
    /// Body field `elements` (`counted(nested(codec.worn-item))`).
    pub elements: Vec<CodecWornItem>,
}

impl CodecWornItemList {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.worn-item-list";

    /// Decode one `codec.worn-item-list` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            delta_count: {
                let value = reader.prefix_varint("deltaCount")?;
                if value > 0 {
                    return Err(WireError::OutOfRange {
                        field: "deltaCount",
                        max: 0,
                        value,
                    });
                }
                value
            },
            delta: {
                let flag = reader.u8("delta")?;
                if flag > 1 {
                    return Err(WireError::NotBoolean {
                        field: "delta",
                        value: flag,
                    });
                }
                if flag == 1 {
                    Some(reader.prefix_varint("delta")?)
                } else {
                    None
                }
            },
            elements: {
                let count = reader.prefix_varint("elements")?;
                let mut value = Vec::new();
                for _ in 0..count {
                    value.push(CodecWornItem::read_from(reader)?);
                }
                value
            },
        })
    }

    /// Encode one `codec.worn-item-list` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.prefix_varint(self.delta_count)?;
        match &self.delta {
            Some(value) => {
                writer.u8(1);
                writer.prefix_varint(*value)?;
            }
            None => {
                writer.u8(0);
            }
        }
        writer.prefix_varint(self.elements.len() as u64)?;
        for value in &self.elements {
            value.write_to(writer)?;
        }
        Ok(())
    }
}

/// `codec.worn-item-visual` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecWornItemVisual {
    /// Body field `number` (`prefix_varint`).
    pub number: u64,
    /// Body field `flags` (`u8`); meaning unnamed.
    pub flags: u8,
    /// Body field `reserved` (`u64be`); meaning unnamed.
    pub reserved: u64,
}

impl CodecWornItemVisual {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.worn-item-visual";

    /// Decode one `codec.worn-item-visual` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            number: reader.prefix_varint("number")?,
            flags: reader.u8("flags")?,
            reserved: reader.u64be("reserved")?,
        })
    }

    /// Encode one `codec.worn-item-visual` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.prefix_varint(self.number)?;
        writer.u8(self.flags);
        writer.u64be(self.reserved);
        Ok(())
    }
}

/// `codec.worn-item-visual-list` — one Atlas card.
///
/// Nested sub-codec card (no wire id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecWornItemVisualList {
    /// Body field `deltaCount` (`prefix_varint`); meaning unnamed.
    pub delta_count: u64,
    /// Body field `delta` (`optional(prefix_varint)`); meaning unnamed.
    pub delta: Option<u64>,
    /// Body field `elements` (`counted(nested(codec.worn-item-visual))`).
    pub elements: Vec<CodecWornItemVisual>,
}

impl CodecWornItemVisualList {
    /// The Atlas card id.
    pub const UID: &'static str = "codec.worn-item-visual-list";

    /// Decode one `codec.worn-item-visual-list` body.
    ///
    /// # Errors
    /// Returns [`WireError`] when the body is shorter, longer, or outside
    /// a bound the card states.
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(body);
        let value = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(value)
    }

    /// Read one body from the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a field is truncated or outside a bound the
    /// card states.
    pub fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            delta_count: {
                let value = reader.prefix_varint("deltaCount")?;
                if value > 0 {
                    return Err(WireError::OutOfRange {
                        field: "deltaCount",
                        max: 0,
                        value,
                    });
                }
                value
            },
            delta: {
                let flag = reader.u8("delta")?;
                if flag > 1 {
                    return Err(WireError::NotBoolean {
                        field: "delta",
                        value: flag,
                    });
                }
                if flag == 1 {
                    Some(reader.prefix_varint("delta")?)
                } else {
                    None
                }
            },
            elements: {
                let count = reader.prefix_varint("elements")?;
                let mut value = Vec::new();
                for _ in 0..count {
                    value.push(CodecWornItemVisual::read_from(reader)?);
                }
                value
            },
        })
    }

    /// Encode one `codec.worn-item-visual-list` body, appending to `out`.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)
    }

    /// Write one body into the middle of a larger record.
    ///
    /// # Errors
    /// Returns [`WireError`] when a value exceeds a width the card states.
    pub fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        writer.prefix_varint(self.delta_count)?;
        match &self.delta {
            Some(value) => {
                writer.u8(1);
                writer.prefix_varint(*value)?;
            }
            None => {
                writer.u8(0);
            }
        }
        writer.prefix_varint(self.elements.len() as u64)?;
        for value in &self.elements {
            value.write_to(writer)?;
        }
        Ok(())
    }
}
