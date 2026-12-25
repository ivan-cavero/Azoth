//! Codec falsification ported from the retired Python generator tests.
//!
//! Proves the same facts without running Python:
//! - every ready wire body in `wire-bodies.json` decodes and re-encodes
//!   byte-for-byte;
//! - the measured state component fixtures decode, check named values and
//!   round-trip;
//! - `msg.update` (0x6a) prefixed bytes round-trip and refuse truncation or a
//!   trailing byte;
//! - `msg.request-spend-attribute-points` (0x5de) is emitted but has no body.

use std::fs;
use std::path::PathBuf;

use everfall_wire::Opaque;
use everfall_wire::generated::{
    CodecAlcReplicatedState, CodecAlcReplicatedStateEntry, CodecEntitlementReplicatedState,
    CodecEntitlementReplicatedStateEntry, CodecSeasonsRewardsReplicatedState,
    CodecSeasonsRewardsReplicatedStateEntry, CodecSeasonsRewardsTrackedStatReplicatedState,
    CodecSeasonsRewardsTrackedStatReplicatedStateEntry, CodecSeasonsRewardsU8List,
    CodecSocialReplicatedState, CodecSocialReplicatedStateEntry,
    CodecStatusEffectsComponentReplicatedState, CodecStatusEffectsComponentReplicatedStateEntry,
    CodecTransmogReplicatedState, CodecTransmogReplicatedStateEntry,
    FlowWorldEntryRungCalendarConnected, FlowWorldEntryRungCoatlicueTiming,
    FlowWorldEntryRungLevelInfo, FlowWorldEntryRungPing, FlowWorldEntryRungRegistration,
    FlowWorldEntryRungSelfIdentification, MsgClientAddEntry,
    MsgContractsLookupContractsByParticipant, MsgContractsOnLookupContractsByParticipant,
    MsgEventNotificationSyncNotifications, MsgGridTrackingUpdatePhasing,
    MsgObjectivesNotifyOpenUiScreen, MsgObjectivesSetObjectiveAutoPinning,
    MsgObjectivesUpdateTrackedObjectives, MsgReceiveSettingsFromClient,
    MsgRequestSpendAttributePoints, MsgServerEquipItem, MsgServerUnequipItem,
    MsgSetReplicateStorage, MsgTerritoryDetectorAttemptTerritoryUnlock, MsgTimeSyncDayPhase,
    MsgTimeSyncTimeChange, MsgTimeSyncToClient, MsgTimeSynch0x14f, MsgUpdate,
};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn fixture_text(relative: &str) -> String {
    let path = repo_root().join(relative);
    fs::read_to_string(&path).expect("read committed fixture")
}

fn hex_bytes(hex: &str) -> Vec<u8> {
    assert!(hex.len().is_multiple_of(2), "odd hex length: {}", hex.len());
    (0..hex.len() / 2)
        .map(|index| {
            u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).expect("hex digit pair")
        })
        .collect()
}

fn hex_body(relative: &str) -> Vec<u8> {
    let text = fixture_text(relative);
    let hex: String = text
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .flat_map(|line| line.chars().filter(|c| !c.is_whitespace()))
        .collect();
    hex_bytes(&hex)
}

fn bodies_for(fixture: &str, wire_id: u32) -> Vec<Vec<u8>> {
    let needle = format!("\"wire_id\": {wire_id},");
    let body_key = "\"body\": \"";
    let mut out = Vec::new();
    let mut rest = fixture;
    while let Some(start) = rest.find(&needle) {
        let after_id = &rest[start..];
        let body_start = after_id.find(body_key).expect("body key after wire id") + body_key.len();
        let after_body = &after_id[body_start..];
        let end = after_body.find('"').expect("closing quote after body");
        out.push(hex_bytes(&after_body[..end]));
        rest = &after_body[end..];
    }
    out
}

macro_rules! round_trip_bodies {
    ($fixture:expr, $id:expr, $ty:ty, $checked:expr) => {{
        let bodies = bodies_for($fixture, $id);
        assert!(!bodies.is_empty(), "wire {:#x} has no committed body", $id);
        for body in &bodies {
            let decoded = <$ty>::decode(body).expect("committed body decodes");
            let mut encoded = Vec::new();
            decoded.encode(&mut encoded).expect("decode output encodes");
            assert_eq!(&encoded, body, "wire {:#x} did not round-trip", $id);
            $checked += 1;
        }
    }};
}

#[test]
fn every_committed_ready_wire_body_round_trips() {
    let fixture = fixture_text("research/fixtures/wire/wire-bodies.json");
    let mut checked = 0_u32;
    round_trip_bodies!(&fixture, 0x3, FlowWorldEntryRungRegistration, checked);
    round_trip_bodies!(&fixture, 0xa4, MsgClientAddEntry, checked);
    round_trip_bodies!(&fixture, 0x14f, MsgTimeSynch0x14f, checked);
    round_trip_bodies!(&fixture, 0x15d, FlowWorldEntryRungPing, checked);
    round_trip_bodies!(&fixture, 0x183, MsgSetReplicateStorage, checked);
    round_trip_bodies!(&fixture, 0x1be, FlowWorldEntryRungCoatlicueTiming, checked);
    round_trip_bodies!(
        &fixture,
        0x40a,
        FlowWorldEntryRungCalendarConnected,
        checked
    );
    round_trip_bodies!(
        &fixture,
        0x5b2,
        MsgObjectivesUpdateTrackedObjectives,
        checked
    );
    round_trip_bodies!(
        &fixture,
        0x65c,
        FlowWorldEntryRungSelfIdentification,
        checked
    );
    round_trip_bodies!(&fixture, 0x663, FlowWorldEntryRungLevelInfo, checked);
    round_trip_bodies!(
        &fixture,
        0x8e6,
        MsgContractsOnLookupContractsByParticipant,
        checked
    );
    round_trip_bodies!(
        &fixture,
        0x8f9,
        MsgTerritoryDetectorAttemptTerritoryUnlock,
        checked
    );
    round_trip_bodies!(&fixture, 0x9d3, MsgReceiveSettingsFromClient, checked);
    round_trip_bodies!(
        &fixture,
        0x9fc,
        MsgContractsLookupContractsByParticipant,
        checked
    );
    round_trip_bodies!(&fixture, 0xa39, MsgObjectivesNotifyOpenUiScreen, checked);
    round_trip_bodies!(
        &fixture,
        0xa95,
        MsgObjectivesSetObjectiveAutoPinning,
        checked
    );
    round_trip_bodies!(
        &fixture,
        0xca4,
        MsgEventNotificationSyncNotifications,
        checked
    );
    round_trip_bodies!(&fixture, 0xf37, MsgServerEquipItem, checked);
    round_trip_bodies!(&fixture, 0x1096, MsgTimeSyncTimeChange, checked);
    round_trip_bodies!(&fixture, 0x1097, MsgTimeSyncDayPhase, checked);
    round_trip_bodies!(&fixture, 0x1098, MsgTimeSyncToClient, checked);
    round_trip_bodies!(&fixture, 0x18a6, MsgGridTrackingUpdatePhasing, checked);
    assert_eq!(checked, 48, "every ready extracted body was checked");
    assert!(
        bodies_for(&fixture, 0x5de).is_empty(),
        "0x5de has no committed body"
    );
    assert_eq!(MsgRequestSpendAttributePoints::WIRE_ID, 0x5de);
    assert_eq!(
        MsgRequestSpendAttributePoints::UID,
        "msg.request-spend-attribute-points"
    );
    assert_eq!(FlowWorldEntryRungLevelInfo::WIRE_ID, 0x663);
    assert_eq!(
        FlowWorldEntryRungLevelInfo::decode(&bodies_for(&fixture, 0x663)[0])
            .expect("0x663 decodes")
            .level_bounds,
        [2048.0_f32, 16.0, 12272.0, 10250.0],
        "literal-count vec field is four big-endian floats"
    );
}

#[test]
fn msg_server_unequip_item_is_a_synthetic_29_byte_round_trip() {
    // No live 0xf38 record exists yet (research/findings/2026-10-28-paperdoll-
    // serverunequip-0xf38-layout.md): this body is built by hand from the
    // statically decoded layout, not extracted from a capture.
    assert_eq!(MsgServerUnequipItem::WIRE_ID, 0xf38);
    assert_eq!(MsgServerUnequipItem::UID, "msg.server-unequip-item");

    let mut body = Vec::new();
    body.extend_from_slice(&0x307d_f08e_15b8_5dab_u64.to_be_bytes()); // local_facet_id
    body.extend_from_slice(&0xbf85_314b_bc4a_951a_u64.to_be_bytes()); // local_actor_id_word0
    body.extend_from_slice(&0x18_u32.to_be_bytes()); // paperdoll_slot
    body.extend_from_slice(&(-1_i32).to_be_bytes()); // backpack_place: any free place
    body.extend_from_slice(&1_u32.to_be_bytes()); // quantity
    body.push(0); // field_f, unnamed bool
    assert_eq!(body.len(), 29);

    let decoded = MsgServerUnequipItem::decode(&body).expect("synthetic body decodes");
    assert_eq!(decoded.local_facet_id, 0x307d_f08e_15b8_5dab);
    assert_eq!(decoded.local_actor_id_word0, 0xbf85_314b_bc4a_951a);
    assert_eq!(decoded.paperdoll_slot, 0x18);
    assert_eq!(decoded.backpack_place, -1);
    assert_eq!(decoded.quantity, 1);
    assert!(!decoded.field_f);

    let mut encoded = Vec::new();
    decoded
        .encode(&mut encoded)
        .expect("synthetic body encodes");
    assert_eq!(encoded, body);

    assert!(
        MsgServerUnequipItem::decode(&body[..28]).is_err(),
        "truncated body is refused"
    );
    let mut trailing = body.clone();
    trailing.push(0);
    assert!(
        MsgServerUnequipItem::decode(&trailing).is_err(),
        "trailing byte is refused"
    );
}

#[test]
fn msg_update_prefixed_bytes_round_trips_and_refuses_truncation_or_tail() {
    let body = [5_u8, b'h', b'e', b'l', b'l', b'o'];
    let decoded = MsgUpdate::decode(&body).expect("prefixed bytes body");
    assert_eq!(MsgUpdate::WIRE_ID, 106);
    assert_eq!(
        decoded.blob,
        Opaque::new("msg.update.blob", b"hello".to_vec())
    );
    let mut encoded = Vec::new();
    decoded.encode(&mut encoded).expect("encode prefixed bytes");
    assert_eq!(encoded, body);
    assert!(
        MsgUpdate::decode(&[5_u8, b'h', b'e', b'l', b'l']).is_err(),
        "truncated"
    );
    let mut trailing = body.to_vec();
    trailing.push(b'x');
    assert!(MsgUpdate::decode(&trailing).is_err(), "trailing byte");
}

#[test]
fn measured_alc_body_round_trips_and_checks_values() {
    let body = hex_body("research/fixtures/wire/state-fragment-11.hex");
    assert_eq!(body.len(), 49);
    assert_eq!(&body[..2], &[0x01, 0xFD]);
    let decoded = CodecAlcReplicatedState::decode(&body).expect("ALC body");
    assert_eq!(decoded.group_mask, 0x01);
    assert_eq!(decoded.groups[0].entry_mask, 0x0001_8010_05FF_F7FF);
    assert_eq!(decoded.groups[0].entries.len(), 28);
    let mut id_rel = None;
    let mut world_pos = None;
    let mut slayer_state = None;
    let mut slayer_sequence = None;
    let mut layers = None;
    for entry in &decoded.groups[0].entries {
        match entry {
            CodecAlcReplicatedStateEntry::IdRel(v) => id_rel = Some(*v),
            CodecAlcReplicatedStateEntry::WorldPosRel(v) => world_pos = Some(v.clone()),
            CodecAlcReplicatedStateEntry::SlayerStateId0(v) => slayer_state = Some(*v),
            CodecAlcReplicatedStateEntry::SlayerSequenceId0(v) => slayer_sequence = Some(*v),
            CodecAlcReplicatedStateEntry::SlayerScriptLayers(v) => layers = Some(*v),
            _ => {}
        }
    }
    assert_eq!(id_rel, Some(0x09));
    assert_eq!(
        world_pos,
        Some(Opaque::new(
            "codec.alc-replicated-state.worldPosRel",
            vec![0x7f, 0x7f, 0x7f]
        ))
    );
    assert_eq!(slayer_state, Some(31));
    assert_eq!(slayer_sequence, Some(1081));
    assert_eq!(layers, Some(0x04));
    let mut encoded = Vec::new();
    decoded.encode(&mut encoded).expect("ALC encode");
    assert_eq!(encoded, body);
}

#[test]
fn measured_entitlement_body_round_trips_and_checks_values() {
    let body = hex_body("research/fixtures/wire/state-fragment-3133.hex");
    assert_eq!(body.len(), 3892);
    assert_eq!(&body[..2], &[0x01, 0x07]);
    let decoded = CodecEntitlementReplicatedState::decode(&body).expect("entitlement body");
    assert_eq!(decoded.group_mask, 0x01);
    assert_eq!(decoded.groups[0].entry_mask, 0x07);
    let mut entitlements = None;
    let mut balances = None;
    let mut received = None;
    for entry in &decoded.groups[0].entries {
        match entry {
            CodecEntitlementReplicatedStateEntry::Entitlements(v) => entitlements = Some(v),
            CodecEntitlementReplicatedStateEntry::Balances(v) => balances = Some(v),
            CodecEntitlementReplicatedStateEntry::EntitlementsReceived(v) => received = Some(v),
        }
    }
    let entitlements = entitlements.expect("entitlements");
    let balances = balances.expect("balances");
    assert_eq!(entitlements.delta, Some(11));
    assert_eq!(entitlements.elements.len(), 423);
    assert_eq!(balances.delta, Some(11));
    assert_eq!(balances.elements.len(), 432);
    assert_eq!(balances.elements[0].left, 1_424_557_555);
    assert_eq!(balances.elements[0].right, 1);
    assert!(received.expect("entitlementsReceived").received);
    let mut encoded = Vec::new();
    decoded.encode(&mut encoded).expect("entitlement encode");
    assert_eq!(encoded, body);
}

#[test]
fn measured_transmog_body_round_trips_and_checks_values() {
    let mut body = hex_body("research/fixtures/wire/state-fragment-5691.hex");
    assert_eq!(body.len(), 834);
    assert_eq!(&body[..2], &[0x01, 0x13]);
    let decoded = CodecTransmogReplicatedState::decode(&body).expect("transmog body");
    assert_eq!(decoded.group_mask, 0x01);
    assert_eq!(decoded.groups[0].entry_mask, 0x13);
    let mut armor = None;
    let mut weapon = None;
    let mut ready = None;
    for entry in &decoded.groups[0].entries {
        match entry {
            CodecTransmogReplicatedStateEntry::CapturedArmorAppearances(v) => armor = Some(v),
            CodecTransmogReplicatedStateEntry::CapturedWeaponAppearances(v) => weapon = Some(v),
            CodecTransmogReplicatedStateEntry::InventoryServicesReady(v) => ready = Some(v),
            _ => {}
        }
    }
    let armor = armor.expect("capturedArmorAppearances");
    let weapon = weapon.expect("capturedWeaponAppearances");
    assert_eq!(armor.elements.len(), 39);
    assert_eq!(armor.elements[0].id, 0);
    assert_eq!(armor.elements[0].delta, Some(17));
    assert_eq!(armor.elements[0].value, 113_979_878_627_278_848);
    assert_eq!(armor.elements[1].id, 1);
    assert_eq!(armor.elements[1].delta, Some(0));
    assert_eq!(weapon.delta, Some(17));
    assert_eq!(weapon.elements.len(), 49);
    assert_eq!(weapon.elements[0], 0x0040_0000_0000_0000);
    assert!(ready.expect("inventoryServicesReady").ready);
    let mut encoded = Vec::new();
    decoded.encode(&mut encoded).expect("transmog encode");
    assert_eq!(encoded, body);
    assert_eq!(body[3], 0xFF);
    body[3] = 0xFE;
    assert!(
        CodecTransmogReplicatedState::decode(&body).is_err(),
        "a clear modular element mask bit is refused"
    );
}

#[test]
fn measured_social_body_round_trips_and_checks_values() {
    let body = hex_body("research/fixtures/wire/state-fragment-4176.hex");
    assert_eq!(body.len(), 55);
    assert_eq!(&body[..2], &[0x02, 0x38]);
    let decoded = CodecSocialReplicatedState::decode(&body).expect("social body");
    assert_eq!(decoded.group_mask, 0x02);
    assert_eq!(decoded.groups[0].entry_mask, 0x38);
    let mut reset = None;
    let mut friends = None;
    let mut invites = None;
    for entry in &decoded.groups[0].entries {
        match entry {
            CodecSocialReplicatedStateEntry::LastDailyResetTime(v) => reset = Some(*v),
            CodecSocialReplicatedStateEntry::Friends(v) => friends = Some(v),
            CodecSocialReplicatedStateEntry::FriendInvites(v) => invites = Some(v),
        }
    }
    assert_eq!(reset, Some(0x18AB_B402_9A5C_FB9C));
    let friends = friends.expect("friends");
    assert_eq!(friends.delta_count, 0);
    assert_eq!(friends.delta, Some(7));
    assert_eq!(friends.elements.len(), 1);
    assert_eq!(friends.elements[0].value, "\0".repeat(36));
    let invites = invites.expect("friendInvites");
    assert_eq!(invites.delta, Some(7));
    assert!(invites.elements.is_empty());
    let mut encoded = Vec::new();
    decoded.encode(&mut encoded).expect("social encode");
    assert_eq!(encoded, body);
}

#[test]
fn measured_status_effects_body_round_trips_and_checks_values() {
    let body = hex_body("research/fixtures/wire/state-fragment-4236.hex");
    assert_eq!(body.len(), 26);
    assert_eq!(&body[..2], &[0x02, 0x02]);
    let decoded = CodecStatusEffectsComponentReplicatedState::decode(&body).expect("status body");
    assert_eq!(decoded.group_mask, 0x02);
    assert_eq!(decoded.groups[0].entry_mask, 0x02);
    let CodecStatusEffectsComponentReplicatedStateEntry::MLightweightLocalEffectsMap(effects) =
        &decoded.groups[0].entries[0];
    assert_eq!(effects.delta_count, 0);
    assert_eq!(effects.delta, Some(8));
    assert_eq!(effects.elements.len(), 2);
    assert_eq!(effects.elements[0].u16_a00, 0x0728);
    assert_eq!(effects.elements[0].u64_a08, 0xFFE5);
    assert_eq!(effects.elements[1].u16_a00, 0x010F);
    assert_eq!(effects.elements[1].u64_a08, 0xFFE5);
    let mut encoded = Vec::new();
    decoded.encode(&mut encoded).expect("status encode");
    assert_eq!(encoded, body);
}

#[test]
fn measured_rewards_and_tracked_stat_bodies_round_trip_and_check_values() {
    let body = hex_body("research/fixtures/wire/state-fragment-5485.hex");
    assert_eq!(body.len(), 194);
    assert_eq!(&body[..3], &[0x01, 0xFD, 0x06]);
    let decoded = CodecSeasonsRewardsReplicatedState::decode(&body).expect("rewards body");
    assert_eq!(decoded.group_mask, 0x01);
    assert_eq!(decoded.groups[0].entry_mask, 0x37D);
    let mut card_template = None;
    let mut stamped = None;
    let mut tasks = None;
    let mut stamp_count = None;
    let mut award_bound = None;
    for entry in &decoded.groups[0].entries {
        match entry {
            CodecSeasonsRewardsReplicatedStateEntry::CardTemplate(v) => card_template = Some(v),
            CodecSeasonsRewardsReplicatedStateEntry::StampedSquares(v) => stamped = Some(v),
            CodecSeasonsRewardsReplicatedStateEntry::ActivitiesTasks(v) => tasks = Some(v),
            CodecSeasonsRewardsReplicatedStateEntry::WildStampCount(v) => stamp_count = Some(*v),
            CodecSeasonsRewardsReplicatedStateEntry::WildStampAwardBound(v) => {
                award_bound = Some(*v);
            }
            _ => {}
        }
    }
    let card_template: &CodecSeasonsRewardsU8List = card_template.expect("cardTemplate");
    assert_eq!(card_template.delta_count, 0);
    assert_eq!(card_template.delta, Some(8));
    assert_eq!(card_template.elements.len(), 1);
    assert_eq!(card_template.elements[0].value, 0);
    let stamped: &CodecSeasonsRewardsU8List = stamped.expect("stampedSquares");
    assert_eq!(stamped.delta_count, 0);
    assert_eq!(stamped.delta, None);
    assert_eq!(stamped.elements.len(), 1);
    assert_eq!(stamped.elements[0].value, 8);
    let tasks = tasks.expect("activitiesTasks");
    assert_eq!(tasks.elements.len(), 21);
    assert_eq!(tasks.elements[0], 0xDBD3_EB38_0D7C_9468);
    assert_eq!(stamp_count, Some(0x1806_8693));
    assert_eq!(award_bound, Some(0x654F_3038));
    let mut encoded = Vec::new();
    decoded.encode(&mut encoded).expect("rewards encode");
    assert_eq!(encoded, body);

    let tracked_body = hex_body("research/fixtures/wire/state-fragment-5606.hex");
    assert_eq!(tracked_body.len(), 337);
    assert_eq!(&tracked_body[..2], &[0x01, 0x1F]);
    let tracked = CodecSeasonsRewardsTrackedStatReplicatedState::decode(&tracked_body)
        .expect("tracked stat body");
    assert_eq!(tracked.group_mask, 0x01);
    assert_eq!(tracked.groups[0].entry_mask, 0x1F);
    let mut initialized = None;
    let mut group_list = None;
    let mut group_counts = None;
    let mut stat_index = None;
    let mut stat_value = None;
    for entry in &tracked.groups[0].entries {
        match entry {
            CodecSeasonsRewardsTrackedStatReplicatedStateEntry::Initialized(v) => {
                initialized = Some(*v);
            }
            CodecSeasonsRewardsTrackedStatReplicatedStateEntry::GroupList(v) => {
                group_list = Some(v);
            }
            CodecSeasonsRewardsTrackedStatReplicatedStateEntry::GroupCountList(v) => {
                group_counts = Some(v);
            }
            CodecSeasonsRewardsTrackedStatReplicatedStateEntry::GroupStatIndex(v) => {
                stat_index = Some(v);
            }
            CodecSeasonsRewardsTrackedStatReplicatedStateEntry::GroupStatValue(v) => {
                stat_value = Some(v);
            }
        }
    }
    assert_eq!(initialized, Some(true));
    let group_list = group_list.expect("groupList");
    assert_eq!(group_list.delta, Some(8));
    assert_eq!(group_list.elements, [572_611_289, 2_365_596_905]);
    assert_eq!(group_counts.expect("groupCountList").elements, [30, 21]);
    assert_eq!(stat_index.expect("groupStatIndex").elements.len(), 51);
    assert_eq!(stat_value.expect("groupStatValue").elements.len(), 51);
    let mut encoded_tracked = Vec::new();
    tracked
        .encode(&mut encoded_tracked)
        .expect("tracked encode");
    assert_eq!(encoded_tracked, tracked_body);
}
