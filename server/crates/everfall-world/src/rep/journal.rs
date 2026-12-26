//! The session's trial player journal: client record containers into the world.

use everfall_sim::{ActorId, Decision, ObjectiveId, ObjectiveRequest};
use everfall_wire::generated::{
    MsgObjectivesUpdateTrackedObjectives, MsgServerEquipItem, MsgServerUnequipItem,
};
use everfall_wire::{MessageRecord, RECORD_TYPE_MARKER, Reader, WireError, read_actor_frame};

use crate::dispatcher::check_actor;
use crate::inventory::{Inventory, InventoryDecision, InventoryRecord};
use crate::{DecisionRecord, DispatchError, FrameError, World};

use super::RepSession;

#[derive(Debug)]
pub(super) struct Journal {
    pub(super) guid: [u8; 16],
    pub(super) actor: ActorId,
    pub(super) world: World,
    pub(super) last_sequence: Option<u16>,
    /// The character's live worn items and backpack, seeded once the client's
    /// character is known (the registration answer); empty until then, so an
    /// equip or unequip that somehow arrived before that point refuses on an
    /// empty inventory rather than panicking.
    pub(super) inventory: Inventory,
}

/// Bytes of the client channel-0 container: `[u32 BE crc32][u32 BE len]`.
const CLIENT_CONTAINER_HEADER: usize = 8;

/// Offset of the typed marker inside an actor frame: 16-byte GUID + marker.
const ACTOR_FRAME_MARKER_AT: usize = 16;

/// CRC-32 of the client's record container: IEEE 802.3 reflected, zlib `crc32`.
fn crc32_ieee(bytes: &[u8]) -> u32 {
    const POLYNOMIAL: u32 = 0xEDB8_8320;
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let lsb = crc & 1;
            crc = (crc >> 1) ^ (POLYNOMIAL & lsb.wrapping_neg());
        }
    }
    !crc
}

/// Decode one actor frame without a length prefix: GUID, marker, wire id, body.
fn read_actor_frame_body(frame: &[u8]) -> Result<([u8; 16], u32, &[u8]), WireError> {
    let mut reader = Reader::new(frame);
    let mut guid = [0; 16];
    guid.copy_from_slice(reader.take("actor_id", 16)?);
    if reader.take("marker", RECORD_TYPE_MARKER.len())? != RECORD_TYPE_MARKER {
        return Err(WireError::Unexpected { field: "marker" });
    }
    let wire_id = u32::try_from(reader.prefix_varint("wire_id")?)
        .map_err(|_| WireError::Unexpected { field: "wire_id" })?;
    let remaining = reader.remaining();
    let body = reader.take("body", remaining)?;
    Ok((guid, wire_id, body))
}

/// Whether a channel-0 payload uses the client container or the legacy
/// `prefix_varint length` frame list.
fn is_client_container(payload: &[u8]) -> bool {
    if payload.len() < CLIENT_CONTAINER_HEADER {
        return false;
    }
    let declared = u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]) as usize;
    let remaining = payload.len() - CLIENT_CONTAINER_HEADER;
    let marker_at = CLIENT_CONTAINER_HEADER + ACTOR_FRAME_MARKER_AT;
    declared == remaining
        || payload
            .get(marker_at..marker_at + RECORD_TYPE_MARKER.len())
            .is_some_and(|marker| marker == RECORD_TYPE_MARKER)
}

/// Parse one frame from the client container: CRC, length, then the frame.
fn parse_client_container(payload: &[u8]) -> Result<([u8; 16], u32, &[u8]), FrameError> {
    let declared_crc = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
    let declared_len = u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]);
    let frame = &payload[CLIENT_CONTAINER_HEADER..];
    if declared_len as usize != frame.len() {
        return Err(FrameError::LengthMismatch {
            declared: declared_len,
            actual: frame.len(),
        });
    }
    let computed = crc32_ieee(frame);
    if computed != declared_crc {
        return Err(FrameError::CrcMismatch {
            declared: declared_crc,
            computed,
        });
    }
    if frame.is_empty() {
        return Err(FrameError::Empty);
    }
    read_actor_frame_body(frame).map_err(FrameError::Frame)
}

impl Journal {
    pub(super) fn receive(
        &mut self,
        record: &MessageRecord,
        decisions: &mut Vec<Result<DecisionRecord, DispatchError>>,
        inventory: &mut Vec<Result<InventoryRecord, DispatchError>>,
    ) {
        if record.channel() != 0 || record.num_chunks() != 1 || !record.is_reliable() {
            return;
        }
        // One reliable sequence is used once, whichever family it carries: a
        // retry in a fresh envelope must not re-apply an older request.
        let sequence = record.reliable_sequence();
        if self
            .last_sequence
            .is_some_and(|last| sequence.wrapping_sub(last).cast_signed() <= 0)
        {
            return;
        }
        let payload = record.payload();
        if payload.is_empty() {
            decisions.push(Err(DispatchError::InvalidFrame {
                source: FrameError::Empty,
            }));
            return;
        }
        if is_client_container(payload) {
            match parse_client_container(payload) {
                Ok((guid, wire_id, body)) => {
                    self.dispatch_frame(guid, wire_id, body, sequence, decisions, inventory);
                }
                Err(error) => {
                    decisions.push(Err(DispatchError::InvalidFrame { source: error }));
                }
            }
            return;
        }
        let mut frames = Reader::new(payload);
        while !frames.is_empty() {
            match read_actor_frame(&mut frames) {
                Ok((guid, wire_id, body)) => {
                    self.dispatch_frame(guid, wire_id, body, sequence, decisions, inventory);
                }
                Err(error) => {
                    decisions.push(Err(DispatchError::InvalidFrame {
                        source: FrameError::Frame(error),
                    }));
                    break;
                }
            }
        }
    }

    fn dispatch_frame(
        &mut self,
        guid: [u8; 16],
        wire_id: u32,
        body: &[u8],
        sequence: u16,
        decisions: &mut Vec<Result<DecisionRecord, DispatchError>>,
        inventory: &mut Vec<Result<InventoryRecord, DispatchError>>,
    ) {
        match wire_id {
            MsgObjectivesUpdateTrackedObjectives::WIRE_ID => {
                if guid != self.guid {
                    decisions.push(Err(DispatchError::ActorMismatch));
                    return;
                }
                let result = self.world.dispatch(self.actor, wire_id, body);
                if result.is_ok() {
                    self.last_sequence = Some(sequence);
                }
                decisions.push(result);
            }
            MsgServerEquipItem::WIRE_ID | MsgServerUnequipItem::WIRE_ID => {
                if guid != self.guid {
                    inventory.push(Err(DispatchError::ActorMismatch));
                    return;
                }
                let result = self.dispatch_inventory(wire_id, body);
                if result.is_ok() {
                    self.last_sequence = Some(sequence);
                }
                inventory.push(result);
            }
            _ => {}
        }
    }

    /// Decode and apply one equip or unequip request against the live inventory.
    fn dispatch_inventory(
        &mut self,
        wire_id: u32,
        body: &[u8],
    ) -> Result<InventoryRecord, DispatchError> {
        match wire_id {
            MsgServerEquipItem::WIRE_ID => {
                let decoded = MsgServerEquipItem::decode(body)
                    .map_err(|source| DispatchError::Malformed { wire_id, source })?;
                check_actor(self.actor, decoded.local_actor_id_word0)?;
                let place = u16::try_from(decoded.backpack_place).map_err(|_| {
                    DispatchError::Malformed {
                        wire_id,
                        source: WireError::OutOfRange {
                            field: "backpack_place",
                            max: u64::from(u16::MAX),
                            value: u64::from(decoded.backpack_place),
                        },
                    }
                })?;
                let decision = match self.inventory.equip(
                    decoded.item_id,
                    place,
                    decoded.paperdoll_slot,
                    decoded.quantity,
                ) {
                    Ok(()) => InventoryDecision::Accepted,
                    Err(error) => InventoryDecision::Rejected(error),
                };
                Ok(InventoryRecord {
                    card: MsgServerEquipItem::UID,
                    facet_id: decoded.local_facet_id,
                    actor: self.actor,
                    slot: decoded.paperdoll_slot,
                    place: Some(place),
                    decision,
                })
            }
            MsgServerUnequipItem::WIRE_ID => {
                let decoded = MsgServerUnequipItem::decode(body)
                    .map_err(|source| DispatchError::Malformed { wire_id, source })?;
                check_actor(self.actor, decoded.local_actor_id_word0)?;
                let place = if decoded.backpack_place < 0 {
                    None
                } else {
                    Some(u16::try_from(decoded.backpack_place).map_err(|_| {
                        DispatchError::Malformed {
                            wire_id,
                            source: WireError::OutOfRange {
                                field: "backpack_place",
                                max: u64::from(u16::MAX),
                                value: u64::try_from(decoded.backpack_place).unwrap_or(u64::MAX),
                            },
                        }
                    })?)
                };
                let decision =
                    match self
                        .inventory
                        .unequip(decoded.paperdoll_slot, place, decoded.quantity)
                    {
                        Ok(()) => InventoryDecision::Accepted,
                        Err(error) => InventoryDecision::Rejected(error),
                    };
                Ok(InventoryRecord {
                    card: MsgServerUnequipItem::UID,
                    facet_id: decoded.local_facet_id,
                    actor: self.actor,
                    slot: decoded.paperdoll_slot,
                    place,
                    decision,
                })
            }
            other => Err(DispatchError::UnsupportedWireId { wire_id: other }),
        }
    }
}

impl RepSession {
    /// Assign a single local trial player and the server's objective catalog.
    /// The actor bytes follow `ClientAddEntry` GUID order.
    pub fn with_journal(guid: [u8; 16], known: impl IntoIterator<Item = u64>) -> Self {
        let mut word = [0; 8];
        word.copy_from_slice(&guid[..8]);
        Self {
            journal: Some(Journal {
                guid,
                actor: ActorId::new(u64::from_le_bytes(word)),
                world: World::new(known.into_iter().map(ObjectiveId::new)),
                last_sequence: None,
                inventory: Inventory::default(),
            }),
            ..Self::new()
        }
    }

    /// Seed the session actor's tracked selection before any client request.
    ///
    /// The trial server owns the initial choice; a later accepted `0x5b2` still
    /// replaces it through the journal. Returns `None` when the session has no
    /// player journal. The decision reports whether the simulation accepted,
    /// corrected (duplicates or unknown ids) or rejected (over the limit) it.
    pub fn seed_tracked_objectives(
        &mut self,
        ids: impl IntoIterator<Item = u64>,
    ) -> Option<Decision> {
        let journal = self.journal.as_mut()?;
        let ids = ids.into_iter().map(ObjectiveId::new).collect();
        Some(
            journal
                .world
                .sim_mut()
                .decide(journal.actor, ObjectiveRequest::SetTrackedObjectives(ids)),
        )
    }

    /// Actor word assigned to this trial, independent of incoming requests.
    pub fn actor_word(&self) -> Option<u64> {
        self.journal.as_ref().map(|journal| journal.actor.word0())
    }

    /// The 16-byte actor GUID assigned to this trial, in wire order.
    #[must_use]
    pub fn actor_guid(&self) -> Option<[u8; 16]> {
        self.journal.as_ref().map(|journal| journal.guid)
    }

    /// What the character this trial plays currently wears, from the live
    /// inventory, once the journal has one. `None` before registration.
    #[must_use]
    pub fn live_outfit(&self) -> Option<crate::outfit::Outfit> {
        self.journal
            .as_ref()
            .map(|journal| crate::outfit::Outfit::from(&journal.inventory))
    }

    /// The server-selected IDs, in order, after the initial server selection or
    /// the first valid tracking request.
    pub fn tracked_objectives(&self) -> Option<impl Iterator<Item = u64> + '_> {
        let journal = self.journal.as_ref()?;
        let tracked = journal.world.sim().tracked(journal.actor)?;
        Some(tracked.tracked().iter().map(|id| id.value()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rep::test_support::hex_bytes;
    use crate::rep::{InputObservation, RepAnswer};
    use everfall_wire::{Compression, Datagram, Envelope, InputError};

    fn tracking_frame(guid: [u8; 16], actor: u64, ids: &[u64]) -> Vec<u8> {
        let request = MsgObjectivesUpdateTrackedObjectives {
            local_facet_id: 7,
            local_actor_id_word0: actor,
            tracked_objective_ids: ids.to_vec(),
        };
        let mut frame = guid.to_vec();
        frame.extend(RECORD_TYPE_MARKER);
        everfall_wire::Writer::new(&mut frame)
            .prefix_varint(u64::from(MsgObjectivesUpdateTrackedObjectives::WIRE_ID))
            .expect("wire ID");
        request.encode(&mut frame).expect("tracking body");
        let mut payload = Vec::new();
        everfall_wire::Writer::new(&mut payload)
            .vlq32(frame.len() as u64)
            .expect("length");
        payload.extend(frame);
        payload
    }

    /// The actor GUID from the live journal run (`ClientAddEntry` wire order).
    const OBSERVED_ACTOR_GUID: [u8; 16] = [
        0x1a, 0x95, 0x4a, 0xbc, 0x4b, 0x31, 0x85, 0xbf, 0xbe, 0x37, 0xc3, 0xd8, 0x59, 0x26, 0x18,
        0xe0,
    ];

    /// The Objectives facet local id measured in live 0x5b2 bodies.
    const OBSERVED_FACET_ID: u64 = 0x180f_8d4e_5736_97c6;

    /// The first eight GUID bytes read little-endian, as the body carries it BE.
    const OBSERVED_ACTOR_WORD: u64 = 0xbf85_314b_bc4a_951a;

    /// The 45-byte live channel-0 payload shape: 8-byte container plus a 37-byte
    /// frame whose count is 0. The head matches the record at 15:52:18.939 in
    /// `.azoth/logs/runs/run-20261219-journal-D/netd.log`.
    const OBSERVED_45_BYTE_PAYLOAD: &str = "f9b3ea55000000251a954abc4b3185bfbe37c3d8592618e00001b216180f8d4e573697c6bf85314bbc4a951a00";

    fn client_tracking_payload(guid: [u8; 16], facet: u64, actor: u64, ids: &[u64]) -> Vec<u8> {
        let request = MsgObjectivesUpdateTrackedObjectives {
            local_facet_id: facet,
            local_actor_id_word0: actor,
            tracked_objective_ids: ids.to_vec(),
        };
        let mut frame = guid.to_vec();
        frame.extend(RECORD_TYPE_MARKER);
        everfall_wire::Writer::new(&mut frame)
            .prefix_varint(u64::from(MsgObjectivesUpdateTrackedObjectives::WIRE_ID))
            .expect("wire ID");
        request.encode(&mut frame).expect("tracking body");
        let mut payload = Vec::with_capacity(CLIENT_CONTAINER_HEADER + frame.len());
        payload.extend_from_slice(&crc32_ieee(&frame).to_be_bytes());
        payload.extend_from_slice(&(frame.len() as u32).to_be_bytes());
        payload.extend_from_slice(&frame);
        payload
    }

    fn deliver(session: &mut RepSession, payload: Vec<u8>, sequence: u16) -> RepAnswer {
        let record = MessageRecord::new(0, payload)
            .with_reliable()
            .with_reliable_sequence(sequence);
        let app = Datagram::new(Envelope::new(7, Compression::Plaintext), vec![record])
            .encode()
            .expect("datagram");
        session.on_app_data_reported(&app, 100).expect("REP")
    }

    #[test]
    fn the_client_container_crc_is_the_zlib_ieee_crc32() {
        assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
        let payload = hex_bytes(OBSERVED_45_BYTE_PAYLOAD);
        assert_eq!(crc32_ieee(&payload[CLIENT_CONTAINER_HEADER..]), 0xF9B3_EA55);
    }

    #[test]
    fn the_real_45_byte_container_payload_dispatches_and_clears_the_selection() {
        let payload = client_tracking_payload(
            OBSERVED_ACTOR_GUID,
            OBSERVED_FACET_ID,
            OBSERVED_ACTOR_WORD,
            &[],
        );
        assert_eq!(payload.len(), 45);
        assert_eq!(payload, hex_bytes(OBSERVED_45_BYTE_PAYLOAD));
        assert_eq!(
            &payload[..16],
            &hex_bytes("f9b3ea55000000251a954abc4b3185bf")[..]
        );

        let mut session = RepSession::with_journal(OBSERVED_ACTOR_GUID, [11, 12]);
        assert_eq!(
            session.seed_tracked_objectives([11, 12]),
            Some(Decision::Accepted)
        );
        session.handshake_done = true;
        session.v3_responded = true;
        let answer = deliver(&mut session, payload, 1);
        let record = answer.journal[0].as_ref().expect("decision");
        assert_eq!(record.card, MsgObjectivesUpdateTrackedObjectives::UID);
        assert_eq!(record.facet_id, OBSERVED_FACET_ID);
        assert_eq!(record.actor.word0(), OBSERVED_ACTOR_WORD);
        assert_eq!(record.decision, Decision::Accepted);
        assert_eq!(session.tracked_objectives().expect("state").count(), 0);
    }

    #[test]
    fn thirteen_consecutive_container_records_all_reach_the_journal_once() {
        let mut session = RepSession::with_journal(OBSERVED_ACTOR_GUID, [11]);
        session.handshake_done = true;
        session.v3_responded = true;
        for sequence in 1..=13u16 {
            let ids: &[u64] = if sequence % 2 == 0 { &[11] } else { &[] };
            let payload = client_tracking_payload(
                OBSERVED_ACTOR_GUID,
                OBSERVED_FACET_ID,
                OBSERVED_ACTOR_WORD,
                ids,
            );
            let answer = deliver(&mut session, payload, sequence);
            assert_eq!(answer.journal.len(), 1, "sequence {sequence}");
            assert_eq!(
                answer.journal[0].as_ref().expect("decision").decision,
                Decision::Accepted
            );
        }
        assert_eq!(session.tracked_objectives().expect("state").count(), 0);

        let duplicate = client_tracking_payload(
            OBSERVED_ACTOR_GUID,
            OBSERVED_FACET_ID,
            OBSERVED_ACTOR_WORD,
            &[11],
        );
        assert!(
            deliver(&mut session, duplicate.clone(), 13)
                .journal
                .is_empty()
        );
        assert!(deliver(&mut session, duplicate, 12).journal.is_empty());
        let next = client_tracking_payload(
            OBSERVED_ACTOR_GUID,
            OBSERVED_FACET_ID,
            OBSERVED_ACTOR_WORD,
            &[11],
        );
        let answer = deliver(&mut session, next, 14);
        assert_eq!(answer.journal.len(), 1);
        assert_eq!(
            session
                .tracked_objectives()
                .expect("state")
                .collect::<Vec<_>>(),
            [11]
        );
    }

    #[test]
    fn a_malformed_container_frame_is_reported_and_preserves_the_selection() {
        let mut session = RepSession::with_journal(OBSERVED_ACTOR_GUID, [11, 12]);
        session.handshake_done = true;
        session.v3_responded = true;
        assert_eq!(
            session.seed_tracked_objectives([11, 12]),
            Some(Decision::Accepted)
        );
        let payload = hex_bytes(OBSERVED_45_BYTE_PAYLOAD);

        let mut bad_len = payload.clone();
        bad_len[7] = 0x24;
        assert!(matches!(
            deliver(&mut session, bad_len, 1).journal.as_slice(),
            [Err(DispatchError::InvalidFrame {
                source: FrameError::LengthMismatch {
                    declared: 36,
                    actual: 37
                }
            })]
        ));

        let mut bad_crc = payload.clone();
        bad_crc[0] ^= 0x01;
        assert!(matches!(
            deliver(&mut session, bad_crc, 2).journal.as_slice(),
            [Err(DispatchError::InvalidFrame {
                source: FrameError::CrcMismatch { .. }
            })]
        ));

        let mut no_marker = payload.clone();
        no_marker[CLIENT_CONTAINER_HEADER + ACTOR_FRAME_MARKER_AT] ^= 0xFF;
        let crc = crc32_ieee(&no_marker[CLIENT_CONTAINER_HEADER..]);
        no_marker[..4].copy_from_slice(&crc.to_be_bytes());
        assert!(matches!(
            deliver(&mut session, no_marker, 3).journal.as_slice(),
            [Err(DispatchError::InvalidFrame {
                source: FrameError::Frame(WireError::Unexpected { field: "marker" })
            })]
        ));

        let truncated = payload[..payload.len() - 1].to_vec();
        assert!(matches!(
            deliver(&mut session, truncated, 4).journal.as_slice(),
            [Err(DispatchError::InvalidFrame {
                source: FrameError::LengthMismatch {
                    declared: 37,
                    actual: 36
                }
            })]
        ));
        assert_eq!(
            session
                .tracked_objectives()
                .expect("state")
                .collect::<Vec<_>>(),
            [11, 12]
        );
    }

    #[test]
    fn the_registered_session_resolves_the_same_frame_against_its_own_catalog() {
        let guid = 42u128.to_le_bytes();
        let frame = tracking_frame(guid, 42, &[11, 12]);
        for known in [11, 12] {
            let mut session = RepSession::with_journal(guid, [known]);
            session.handshake_done = true;
            assert!(deliver(&mut session, frame.clone(), 1).journal.is_empty());
            assert!(session.tracked_objectives().is_none());
            session.v3_responded = true;
            let answer = deliver(&mut session, frame.clone(), 1);
            let record = answer.journal[0].as_ref().expect("decision");
            assert!(matches!(
                record.decision,
                everfall_sim::Decision::Corrected(_)
            ));
            assert_eq!(
                session
                    .tracked_objectives()
                    .expect("state")
                    .collect::<Vec<_>>(),
                [known]
            );
        }
    }

    #[test]
    fn stale_malformed_and_foreign_updates_cannot_replace_the_selection() {
        let guid = 42u128.to_le_bytes();
        let mut session = RepSession::with_journal(guid, [11, 12]);
        session.handshake_done = true;
        session.v3_responded = true;
        let old = tracking_frame(guid, 42, &[11]);
        deliver(&mut session, old.clone(), u16::MAX);
        deliver(&mut session, tracking_frame(guid, 42, &[12]), 0);
        for sequence in [u16::MAX, 0] {
            assert!(
                deliver(&mut session, old.clone(), sequence)
                    .journal
                    .is_empty()
            );
        }
        let mut foreign = guid;
        foreign[15] = 1;
        for frame in [
            tracking_frame(foreign, 42, &[]),
            tracking_frame(guid, 43, &[]),
        ] {
            assert_eq!(
                deliver(&mut session, frame, 1).journal,
                [Err(DispatchError::ActorMismatch)]
            );
        }
        let mut short = old.clone();
        short[0] -= 1;
        assert!(matches!(
            deliver(&mut session, short, 1).journal.as_slice(),
            [
                Err(DispatchError::Malformed { .. }),
                Err(DispatchError::InvalidFrame { .. })
            ]
        ));
        assert_eq!(
            session
                .tracked_objectives()
                .expect("state")
                .collect::<Vec<_>>(),
            [12]
        );
        assert!(deliver(&mut session, tracking_frame(guid, 42, &[]), 1).journal[0].is_ok());
        assert_eq!(session.tracked_objectives().expect("cleared").count(), 0);
    }

    #[test]
    fn the_server_seeds_the_initial_selection_before_any_client_request() {
        let guid = 42u128.to_le_bytes();
        let mut session = RepSession::with_journal(guid, [11, 12]);
        assert_eq!(
            session.seed_tracked_objectives([11, 12]),
            Some(Decision::Accepted)
        );
        assert_eq!(
            session
                .tracked_objectives()
                .expect("seeded")
                .collect::<Vec<_>>(),
            [11, 12]
        );
        session.handshake_done = true;
        session.v3_responded = true;
        let answer = deliver(&mut session, tracking_frame(guid, 42, &[12]), 1);
        assert!(answer.journal[0].is_ok());
        assert_eq!(
            session
                .tracked_objectives()
                .expect("replaced")
                .collect::<Vec<_>>(),
            [12]
        );
    }

    #[test]
    fn seeding_reports_missing_journal_and_corrects_or_rejects_bad_lists() {
        let mut session = RepSession::new();
        assert_eq!(session.seed_tracked_objectives([11, 12]), None);

        let guid = 42u128.to_le_bytes();
        let mut session = RepSession::with_journal(guid, [11]);
        assert!(matches!(
            session.seed_tracked_objectives([11, 11, 99]),
            Some(Decision::Corrected(_))
        ));
        assert_eq!(
            session
                .tracked_objectives()
                .expect("corrected")
                .collect::<Vec<_>>(),
            [11]
        );

        let mut session = RepSession::with_journal(guid, [11, 12]);
        assert!(matches!(
            session.seed_tracked_objectives(1..=9),
            Some(Decision::Rejected(_))
        ));
        assert!(session.tracked_objectives().is_none());
    }

    /// Real 119-byte channel-1 `0x635` input record from
    /// `services/world/tests/test_rep.py::TestClientRecordContainer`.
    const CAPTURED_CHANNEL1_INPUT: &str = "3f331f2d0000006f1a954abc4b3185bfbe37c3d8592618e00001b518fbde4b9a600d428fbf85314bbc4a951a00000000003c00000135000000000007ffff01200c3d3e000000000f01f7080000d7e04f40200f01013300808080803d4ccccdc02c107e800000004611f5c4452e61c42c09030000000101";

    fn live_journal_session() -> RepSession {
        let mut session = RepSession::with_journal(OBSERVED_ACTOR_GUID, [11, 12]);
        session.handshake_done = true;
        session.v3_responded = true;
        session
    }

    fn deliver_channel_record(
        session: &mut RepSession,
        channel: u8,
        payload: Vec<u8>,
        sequence: u16,
    ) -> RepAnswer {
        let record = MessageRecord::new(channel, payload).with_sequence(sequence);
        let app = Datagram::new(Envelope::new(7, Compression::Plaintext), vec![record])
            .encode()
            .expect("datagram");
        session.on_app_data_reported(&app, 100).expect("REP")
    }

    #[test]
    fn a_channel_one_input_record_is_observed_without_touching_journal_or_reply() {
        let input_payload = hex_bytes(CAPTURED_CHANNEL1_INPUT);
        let mut session = live_journal_session();
        assert_eq!(
            session.seed_tracked_objectives([11, 12]),
            Some(Decision::Accepted)
        );
        let answer = deliver_channel_record(&mut session, 1, input_payload, 1);
        assert!(
            answer.journal.is_empty(),
            "channel 1 never enters the journal"
        );
        assert_eq!(
            session
                .tracked_objectives()
                .expect("state")
                .collect::<Vec<_>>(),
            vec![11, 12],
            "the journal selection is unchanged"
        );
        let record = &answer.records[0];
        assert_eq!(record.channel, 1);
        assert!(
            matches!(record.input, Some(InputObservation::Movement { .. })),
            "expected parsed movement observation, got {:?}",
            record.input
        );
        let observation = record.input.as_ref().expect("movement observation");
        let InputObservation::Movement {
            target,
            body_len,
            marker_offset,
            yaw,
            pitch,
            x,
            y,
            samples,
            ..
        } = observation
        else {
            return;
        };
        assert_eq!(*target, OBSERVED_ACTOR_GUID);
        assert_eq!(*body_len, 91);
        assert_eq!(*marker_offset, 63);
        assert!((*yaw - -2.6885).abs() < 0.0001, "yaw {yaw}");
        assert!((*pitch - 0.0).abs() < 0.0001, "pitch {pitch}");
        assert!((*x - 9_341.441).abs() < 0.001, "x {x}");
        assert!((*y - 2_790.11).abs() < 0.001, "y {y}");
        assert_eq!(*samples, 1, "one anchor sample, not the moving buffer");
    }

    #[test]
    fn a_malformed_channel_one_record_is_counted_quietly_and_gets_no_new_reply() {
        let input_payload = hex_bytes(CAPTURED_CHANNEL1_INPUT);
        let mut valid_session = live_journal_session();
        let valid = deliver_channel_record(&mut valid_session, 1, input_payload.clone(), 1);

        let mut malformed_payload = input_payload;
        malformed_payload[0] ^= 0xff;
        let mut bad_session = live_journal_session();
        let malformed = deliver_channel_record(&mut bad_session, 1, malformed_payload, 1);

        assert_eq!(
            malformed.replies, valid.replies,
            "a corrupt channel-1 payload does not change ACK/ignore behaviour"
        );
        assert_eq!(malformed.parse_error, None);
        assert!(malformed.journal.is_empty());
        assert_eq!(malformed.records.len(), 1);
        assert!(
            matches!(
                malformed.records[0].input,
                Some(InputObservation::Malformed {
                    error: InputError::CrcMismatch { .. }
                })
            ),
            "malformed input: {:?}",
            malformed.records[0].input
        );
        // The session survives and still accepts the next valid record.
        let next =
            deliver_channel_record(&mut bad_session, 1, hex_bytes(CAPTURED_CHANNEL1_INPUT), 2);
        assert!(matches!(
            next.records[0].input,
            Some(InputObservation::Movement { .. })
        ));
    }

    #[test]
    fn a_datagram_mixing_channel_zero_journal_and_channel_one_input_keeps_journal_behaviour() {
        let tracking = client_tracking_payload(
            OBSERVED_ACTOR_GUID,
            OBSERVED_FACET_ID,
            OBSERVED_ACTOR_WORD,
            &[11],
        );
        let input_payload = hex_bytes(CAPTURED_CHANNEL1_INPUT);
        let records = vec![
            MessageRecord::new(0, tracking)
                .with_reliable()
                .with_reliable_sequence(5),
            MessageRecord::new(1, input_payload).with_sequence(1),
        ];
        let app = Datagram::new(Envelope::new(7, Compression::Plaintext), records)
            .encode()
            .expect("datagram");

        let mut session = live_journal_session();
        assert_eq!(
            session.seed_tracked_objectives([11, 12]),
            Some(Decision::Accepted)
        );
        let answer = session.on_app_data_reported(&app, 100).expect("REP");

        assert_eq!(answer.journal.len(), 1, "the 0x5b2 is still dispatched");
        let decision = answer.journal[0].as_ref().expect("accepted decision");
        assert_eq!(decision.card, MsgObjectivesUpdateTrackedObjectives::UID);
        assert_eq!(decision.decision, Decision::Accepted);
        assert_eq!(
            session
                .tracked_objectives()
                .expect("state")
                .collect::<Vec<_>>(),
            vec![11],
            "only the channel-0 request changed the selection"
        );
        assert_eq!(answer.records.len(), 2);
        assert!(answer.records[0].input.is_none());
        assert!(matches!(
            answer.records[1].input,
            Some(InputObservation::Movement { .. })
        ));
    }

    fn equip_item(instance: [u8; 16]) -> everfall_wire::Item {
        everfall_wire::Item {
            number: 140,
            quantity: 1,
            max_durability: 0,
            durability: 0,
            serial: 0,
            gear_score: 0,
            perks: [0; 5],
            instance,
            flags: 0,
            place: Some(0),
        }
    }

    fn one_item_inventory(instance: [u8; 16], fits: &[u32]) -> Inventory {
        let mut backpack = std::collections::BTreeMap::new();
        backpack.insert(
            0,
            crate::inventory::Stored {
                item: equip_item(instance),
                fits: fits.to_vec(),
                takes_shield: false,
                weapon_kind: crate::weapon::WeaponKind::Unarmed,
                weight_tenths: 0,
            },
        );
        Inventory::new(std::collections::BTreeMap::new(), backpack, 6)
    }

    fn equip_frame(
        guid: [u8; 16],
        actor: u64,
        item_id: [u8; 16],
        backpack_place: u32,
        paperdoll_slot: u32,
        quantity: u32,
    ) -> Vec<u8> {
        let request = MsgServerEquipItem {
            local_facet_id: 7,
            local_actor_id_word0: actor,
            backpack_place,
            paperdoll_slot,
            quantity,
            item_id,
            field_g: false,
        };
        let mut frame = guid.to_vec();
        frame.extend(RECORD_TYPE_MARKER);
        everfall_wire::Writer::new(&mut frame)
            .prefix_varint(u64::from(MsgServerEquipItem::WIRE_ID))
            .expect("wire ID");
        request.encode(&mut frame).expect("equip body");
        let mut payload = Vec::new();
        everfall_wire::Writer::new(&mut payload)
            .vlq32(frame.len() as u64)
            .expect("length");
        payload.extend(frame);
        payload
    }

    fn unequip_frame(
        guid: [u8; 16],
        actor: u64,
        paperdoll_slot: u32,
        backpack_place: i32,
        quantity: u32,
    ) -> Vec<u8> {
        let request = MsgServerUnequipItem {
            local_facet_id: 7,
            local_actor_id_word0: actor,
            paperdoll_slot,
            backpack_place,
            quantity,
            field_f: false,
        };
        let mut frame = guid.to_vec();
        frame.extend(RECORD_TYPE_MARKER);
        everfall_wire::Writer::new(&mut frame)
            .prefix_varint(u64::from(MsgServerUnequipItem::WIRE_ID))
            .expect("wire ID");
        request.encode(&mut frame).expect("unequip body");
        let mut payload = Vec::new();
        everfall_wire::Writer::new(&mut payload)
            .vlq32(frame.len() as u64)
            .expect("length");
        payload.extend(frame);
        payload
    }

    #[test]
    fn an_accepted_equip_mutates_the_live_inventory_and_reports_it() {
        let guid = 42u128.to_le_bytes();
        let instance = [9; 16];
        let mut session = RepSession::with_journal(guid, []);
        session.handshake_done = true;
        session.v3_responded = true;
        session.journal.as_mut().expect("journal").inventory = one_item_inventory(instance, &[24]);

        let frame = equip_frame(guid, 42, instance, 0, 24, 1);
        let answer = deliver(&mut session, frame, 1);

        assert!(
            answer.journal.is_empty(),
            "0xf37 never reaches the journal vec"
        );
        let record = answer.inventory[0].as_ref().expect("decoded request");
        assert_eq!(record.card, MsgServerEquipItem::UID);
        assert_eq!(record.slot, 24);
        assert_eq!(record.place, Some(0));
        assert_eq!(record.decision, InventoryDecision::Accepted);
        let inventory = &session.journal.as_ref().expect("journal").inventory;
        assert_eq!(inventory.change(), 7);
        assert_eq!(inventory.worn_items()[0].item.instance, instance);
    }

    #[test]
    fn a_refused_equip_leaves_the_inventory_untouched_and_reports_why() {
        let guid = 42u128.to_le_bytes();
        let instance = [9; 16];
        let mut session = RepSession::with_journal(guid, []);
        session.handshake_done = true;
        session.v3_responded = true;
        // The item at place 0 only fits slot 24, not 27.
        session.journal.as_mut().expect("journal").inventory = one_item_inventory(instance, &[24]);

        let frame = equip_frame(guid, 42, instance, 0, 27, 1);
        let answer = deliver(&mut session, frame, 1);

        let record = answer.inventory[0].as_ref().expect("decoded request");
        assert_eq!(
            record.decision,
            InventoryDecision::Rejected(crate::inventory::InventoryError::DoesNotFit)
        );
        assert_eq!(
            session
                .journal
                .as_ref()
                .expect("journal")
                .inventory
                .change(),
            6,
            "a refusal never bumps the change number"
        );
    }

    #[test]
    fn an_unequip_with_any_place_moves_the_worn_item_to_the_first_free_one() {
        let guid = 42u128.to_le_bytes();
        let instance = [9; 16];
        let mut session = RepSession::with_journal(guid, []);
        session.handshake_done = true;
        session.v3_responded = true;
        let mut worn = std::collections::BTreeMap::new();
        worn.insert(
            24,
            crate::inventory::Stored {
                item: equip_item(instance),
                fits: vec![24],
                takes_shield: false,
                weapon_kind: crate::weapon::WeaponKind::Unarmed,
                weight_tenths: 0,
            },
        );
        session.journal.as_mut().expect("journal").inventory =
            Inventory::new(worn, std::collections::BTreeMap::new(), 6);

        let frame = unequip_frame(guid, 42, 24, -1, 1);
        let answer = deliver(&mut session, frame, 1);

        let record = answer.inventory[0].as_ref().expect("decoded request");
        assert_eq!(record.card, MsgServerUnequipItem::UID);
        assert_eq!(record.slot, 24);
        assert_eq!(record.place, None, "backpack_place -1 means any");
        assert_eq!(record.decision, InventoryDecision::Accepted);
        let inventory = &session.journal.as_ref().expect("journal").inventory;
        assert_eq!(inventory.change(), 7);
        assert!(inventory.worn_items().is_empty());
        assert_eq!(inventory.backpack_items()[0].instance, instance);
    }

    #[test]
    fn an_equip_request_for_a_different_actor_is_an_actor_mismatch_and_does_not_mutate() {
        let guid = 42u128.to_le_bytes();
        let instance = [9; 16];
        let mut session = RepSession::with_journal(guid, []);
        session.handshake_done = true;
        session.v3_responded = true;
        session.journal.as_mut().expect("journal").inventory = one_item_inventory(instance, &[24]);

        let mut foreign_guid = guid;
        foreign_guid[15] ^= 0xff;
        let frame = equip_frame(foreign_guid, 42, instance, 0, 24, 1);
        let answer = deliver(&mut session, frame, 1);

        assert_eq!(answer.inventory, [Err(DispatchError::ActorMismatch)]);
        assert_eq!(
            session
                .journal
                .as_ref()
                .expect("journal")
                .inventory
                .change(),
            6
        );
    }
}
