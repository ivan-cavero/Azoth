//! The type-0x08 spawn baseline bundle: decode one real body, name the two
//! identity spans, then reproduce it byte for byte.
//!
//! The body is the wire-bodies entry `wire_id: 8` (source
//! `corpus:0x2a_T0x8_R.bin`), 46,404 bytes without its `00 01 08` header. The
//! 48 fragment widths come from `research/derived/spawn-fragments.json`; the
//! test parses that file and checks the library constant against it.
//!
//! Fragments 17 (key 9, type 3935, `local_player_uuid`), 22 (key 61, type 1755,
//! the owner's backpack), 23 (key 0, type 10, `actor_id`) and 30 (key 62, type
//! 3183, the owner's worn items) are typed. The rest stay `Unrecovered` runs,
//! including fragment 8 (key 76), which shares type index 1755 with the backpack
//! but is a different, 7-byte shape -- see `codec.container-component-replicated-state`.

use std::fs;
use std::path::{Path, PathBuf};

use everfall_wire::{
    Bundle, BundleError, Fragment, FragmentExtent, FragmentPayload, LocalPlayerState,
    SPAWN_BASELINE_EXTENTS, SpawnBaselineState, SpawnGdeMetadata, SpawnPlayerComponent,
    StateComponent, UNRECOVERED_FRAGMENT_PAYLOAD,
};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn read(relative: &str) -> String {
    let path = repo_root().join(Path::new(relative));
    fs::read_to_string(&path).expect("read the committed fixture file")
}

fn hex_bytes(hex: &str) -> Vec<u8> {
    assert!(hex.len().is_multiple_of(2), "odd hex length: {}", hex.len());
    (0..hex.len() / 2)
        .map(|index| {
            u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).expect("hex digit pair")
        })
        .collect()
}

fn number(field: &str) -> u64 {
    field
        .trim_end_matches(',')
        .parse()
        .expect("a number in the measured layout")
}

/// The 48 fragment extents the client probe measured for the spawn record.
fn measured_extents() -> Vec<FragmentExtent> {
    let text = read("research/derived/spawn-fragments.json");
    let start = text
        .find("\"fragments\": [")
        .expect("fragments array present");
    let rest = &text[start..];
    let end = rest.find("\n  ],").expect("fragments array end");
    let section = &rest[..end];
    let mut out: Vec<FragmentExtent> = Vec::new();
    let mut current: Option<FragmentExtent> = None;
    for line in section.lines() {
        let line = line.trim();
        if line == "{" {
            current = Some(FragmentExtent {
                key: 0,
                type_index: 0,
                payload_len: 0,
            });
        } else if line.starts_with('}') {
            if let Some(done) = current.take() {
                out.push(done);
            }
        } else if let (Some(rest), Some(slot)) = (line.strip_prefix("\"key\": "), current.as_mut())
        {
            slot.key = number(rest);
        } else if let (Some(rest), Some(slot)) =
            (line.strip_prefix("\"type_index\": "), current.as_mut())
        {
            slot.type_index = number(rest);
        } else if let (Some(rest), Some(slot)) =
            (line.strip_prefix("\"payload_length\": "), current.as_mut())
        {
            slot.payload_len = number(rest) as usize;
        }
    }
    assert_eq!(out.len(), 48, "the spawn record carries 48 fragments");
    out
}

/// The committed spawn body, without its `00 01 08` record header.
fn spawn_body() -> Vec<u8> {
    let text = read("research/fixtures/wire/wire-bodies.json");
    let at = text.find("\"wire_id\": 8,").expect("wire id 8 present");
    let after_id = &text[at..];
    let body_key = "\"body\": \"";
    let body_at = after_id.find(body_key).expect("body key after wire id") + body_key.len();
    let after_body = &after_id[body_at..];
    let end = after_body.find('"').expect("closing quote after body");
    hex_bytes(&after_body[..end])
}

fn full_spawn() -> Vec<u8> {
    let body = spawn_body();
    assert_eq!(
        body.len(),
        46_404,
        "the committed spawn body is 46,404 bytes"
    );
    let mut full = vec![0x00, 0x01, 0x08];
    full.extend_from_slice(&body);
    full
}

fn decode_spawn(full: &[u8], extents: &[FragmentExtent]) -> Bundle<SpawnBaselineState> {
    Bundle::<SpawnBaselineState>::decode(full, extents).expect("the spawn baseline decodes")
}

#[test]
fn the_spawn_baseline_decodes_into_48_fragments_and_round_trips() {
    let full = full_spawn();
    let extents = measured_extents();
    assert_eq!(
        SPAWN_BASELINE_EXTENTS.as_slice(),
        extents.as_slice(),
        "the library extents match spawn-fragments.json"
    );
    assert_eq!(SpawnBaselineState::type_indices(), &[10, 1755, 3183, 3935]);
    for type_index in SpawnBaselineState::type_indices() {
        let recognized = extents
            .iter()
            .filter(|extent| SpawnBaselineState::recognizes(extent.key, extent.type_index))
            .filter(|extent| extent.type_index == *type_index)
            .count();
        assert_eq!(
            recognized, 1,
            "type index {type_index} recognized at one fragment"
        );
    }

    let bundle = decode_spawn(&full, &extents);
    assert_eq!(bundle.replication_seq(), 1);
    assert_eq!(bundle.records().len(), 1, "one record");
    let record = &bundle.records()[0];
    assert_eq!(record.record_id(), 1, "record 1 is the local player slot");
    assert_eq!(record.fragments().len(), 48, "48 fragments");

    let fragment = &record.fragments()[16];
    assert_eq!(fragment.key(), 9, "fragment 17 is key 9");
    assert_eq!(fragment.payload().type_index(), 3935);
    let player = match fragment.payload() {
        FragmentPayload::Component(state) => state.player(),
        FragmentPayload::Unrecovered { .. } => None,
    }
    .expect("fragment 17 carries the typed player component");
    assert_eq!(SpawnPlayerComponent::FRAGMENT_KEY, 9);
    assert_eq!(SpawnPlayerComponent::PAYLOAD_LEN, 88);
    assert_eq!(player.prefix().len(), 33);
    assert_eq!(
        player.prefix().describe(),
        "envelope.state-bundle.spawn-baseline.player-prefix[33]"
    );
    assert_eq!(player.local_player_uuid(), [0_u8; 16]);
    assert_eq!(player.suffix().len(), 39);
    assert_eq!(
        player.suffix().describe(),
        "envelope.state-bundle.spawn-baseline.player-suffix[39]"
    );

    let fragment = &record.fragments()[22];
    assert_eq!(fragment.key(), 0, "fragment 23 is key 0");
    assert_eq!(fragment.payload().type_index(), 10);
    let gde = match fragment.payload() {
        FragmentPayload::Component(state) => state.gde_metadata(),
        FragmentPayload::Unrecovered { .. } => None,
    }
    .expect("fragment 23 carries the typed gde component");
    assert_eq!(SpawnGdeMetadata::FRAGMENT_KEY, 0);
    assert_eq!(SpawnGdeMetadata::PAYLOAD_LEN, 38);
    assert_eq!(gde.prefix().len(), 22);
    assert_eq!(
        gde.actor_id(),
        [
            0x1a, 0x95, 0x4a, 0xbc, 0x4b, 0x31, 0x85, 0xbf, 0xbe, 0x37, 0xc3, 0xd8, 0x59, 0x26,
            0x18, 0xe0,
        ]
    );

    let typed: Vec<u64> = record
        .fragments()
        .iter()
        .filter(|fragment| matches!(fragment.payload(), FragmentPayload::Component(_)))
        .map(Fragment::key)
        .collect();
    assert_eq!(
        typed,
        [9, 61, 0, 62],
        "the two identity fragments, the owner's backpack and the owner's paperdoll are typed"
    );

    let mut unrecovered = 0;
    for fragment in record.fragments() {
        if let FragmentPayload::Unrecovered { type_index, run } = fragment.payload() {
            unrecovered += 1;
            let extent = extents
                .iter()
                .find(|extent| extent.key == fragment.key())
                .expect("every fragment has an extent");
            assert_eq!(run.id(), UNRECOVERED_FRAGMENT_PAYLOAD);
            assert_eq!(run.len(), extent.payload_len);
            assert_eq!(*type_index, extent.type_index);
        }
    }
    assert_eq!(unrecovered, 44, "the other 44 fragments stay runs");

    let encoded = bundle.encode().expect("the decoded bundle encodes");
    assert_eq!(
        encoded, full,
        "encode reproduces 00 01 08 + body byte for byte"
    );
    let mixed_nuts = b"\x0aMixed Nuts";
    assert_eq!(
        &encoded[3 + 11_810..3 + 11_810 + mixed_nuts.len()],
        mixed_nuts
    );
}

#[test]
fn setting_local_player_uuid_changes_only_the_16_uuid_bytes() {
    let full = full_spawn();
    let extents = measured_extents();
    let mut bundle = decode_spawn(&full, &extents);
    for state in bundle.components_mut() {
        if let Some(player) = state.player_mut() {
            player.set_local_player_uuid([0x11; 16]);
        }
    }
    assert_eq!(
        bundle
            .components()
            .find_map(SpawnBaselineState::player)
            .expect("player component present")
            .local_player_uuid(),
        [0x11; 16]
    );

    let encoded = bundle.encode().expect("mutated bundle encodes");
    assert_eq!(encoded.len(), full.len());
    let changed: Vec<usize> = (0..full.len())
        .filter(|&index| encoded[index] != full[index])
        .collect();
    let expected: Vec<usize> = (3 + 11_794..3 + 11_810).collect();
    assert_eq!(changed, expected);
    assert_eq!(&encoded[3 + 11_794..3 + 11_810], &[0x11; 16]);
}

#[test]
fn setting_actor_id_changes_only_the_16_actor_bytes() {
    let full = full_spawn();
    let extents = measured_extents();
    let mut bundle = decode_spawn(&full, &extents);
    for state in bundle.components_mut() {
        if let Some(gde) = state.gde_metadata_mut() {
            gde.set_actor_id([0x22; 16]);
        }
    }
    assert_eq!(
        bundle
            .components()
            .find_map(SpawnBaselineState::gde_metadata)
            .expect("gde metadata component present")
            .actor_id(),
        [0x22; 16]
    );

    let encoded = bundle.encode().expect("mutated bundle encodes");
    assert_eq!(encoded.len(), full.len());
    let changed: Vec<usize> = (0..full.len())
        .filter(|&index| encoded[index] != full[index])
        .collect();
    let expected: Vec<usize> = (3 + 29_742..3 + 29_758).collect();
    assert_eq!(changed, expected);
    assert_eq!(&encoded[3 + 29_742..3 + 29_758], &[0x22; 16]);
    assert_eq!(
        &encoded[3 + 29_738..3 + 29_742],
        &[0x00, 0x00, 0x00, 0x02],
        "the anchor before actor_id is untouched"
    );
}

#[test]
fn wrong_extents_fail_closed_and_local_player_state_refuses_the_spawn() {
    let full = full_spawn();
    let extents = measured_extents();

    let mut wrong_width = extents.clone();
    wrong_width
        .iter_mut()
        .find(|extent| extent.key == 9)
        .expect("key 9 extent")
        .payload_len = 87;
    assert!(matches!(
        Bundle::<SpawnBaselineState>::decode(&full, &wrong_width),
        Err(BundleError::ComponentWidth {
            key: 9,
            expected: 87,
            consumed: 88
        })
    ));

    let missing: Vec<FragmentExtent> = extents
        .iter()
        .copied()
        .filter(|extent| extent.key != 9)
        .collect();
    assert!(matches!(
        Bundle::<SpawnBaselineState>::decode(&full, &missing),
        Err(BundleError::NoExtent { key: 9 })
    ));

    let mut wrong_type = extents.clone();
    wrong_type
        .iter_mut()
        .find(|extent| extent.key == 9)
        .expect("key 9 extent")
        .type_index = 3934;
    assert!(matches!(
        Bundle::<SpawnBaselineState>::decode(&full, &wrong_type),
        Err(BundleError::ExtentMismatch {
            key: 9,
            field: "type_index",
            expected: 3934,
            found: 3935
        })
    ));

    let err = Bundle::<LocalPlayerState>::decode(&full, &extents)
        .expect_err("LocalPlayerState must refuse the spawn layout");
    assert!(
        matches!(
            err,
            BundleError::ComponentWidth { .. } | BundleError::Wire(_)
        ),
        "unexpected LocalPlayerState error: {err:?}"
    );
}

#[test]
fn mutated_spawn_baseline_round_trips_through_decode() {
    let full = full_spawn();
    let extents = measured_extents();
    let mut bundle = decode_spawn(&full, &extents);
    for state in bundle.components_mut() {
        if let Some(player) = state.player_mut() {
            player.set_local_player_uuid([0x11; 16]);
        }
        if let Some(gde) = state.gde_metadata_mut() {
            gde.set_actor_id([0x22; 16]);
        }
    }

    let encoded = bundle.encode().expect("mutated bundle encodes");
    let decoded = decode_spawn(&encoded, &extents);
    assert_eq!(decoded, bundle);
    assert_eq!(decoded.encode().expect("re-encode"), encoded);
    assert_eq!(
        decoded
            .components()
            .find_map(SpawnBaselineState::player)
            .expect("player component present")
            .local_player_uuid(),
        [0x11; 16]
    );
    assert_eq!(
        decoded
            .components()
            .find_map(SpawnBaselineState::gde_metadata)
            .expect("gde metadata component present")
            .actor_id(),
        [0x22; 16]
    );
}

#[test]
fn what_the_captured_player_wears_is_read_and_written_byte_for_byte() {
    let full = full_spawn();
    let mut bundle = decode_spawn(&full, &measured_extents());
    let worn = bundle.worn().expect("the captured paperdoll");

    assert_eq!(worn.len(), 28);
    let head = &worn[0];
    assert!(head.is_visible());
    assert_eq!((head.slot, head.item.number), (0, 17893));
    assert_eq!((head.item.gear_score, head.item.max_durability), (673, 750));
    let potions = worn.iter().find(|worn| worn.slot == 14).expect("a slot");
    assert_eq!(potions.item.quantity, 80);

    bundle.set_worn(&worn).expect("the same items");
    assert_eq!(bundle.encode().expect("a bundle"), full);
}

#[test]
fn a_player_can_wear_less_than_the_captured_one() {
    let mut bundle = decode_spawn(&full_spawn(), &measured_extents());
    let mut worn = bundle.worn().expect("the captured paperdoll");
    worn.retain(|worn| worn.slot != 0 && worn.slot != 14);
    bundle.set_worn(&worn).expect("fewer items");
    assert_eq!(bundle.worn().expect("a paperdoll"), worn);
}

#[test]
fn the_captured_backpack_is_read_and_written_byte_for_byte() {
    let full = full_spawn();
    let mut bundle = decode_spawn(&full, &measured_extents());
    let backpack = bundle.backpack().expect("the captured backpack");

    assert_eq!(backpack.len(), 341, "341 of 341 captured backpack stacks");
    for (index, item) in backpack.iter().enumerate() {
        assert_eq!(
            item.place,
            Some(index as u16),
            "stack {index} names its own place in the backpack"
        );
    }
    assert!(
        bundle
            .worn()
            .expect("the captured paperdoll")
            .iter()
            .all(|worn| worn.item.place.is_none()),
        "every worn item's place is None, not the 501 sentinel"
    );

    bundle.set_backpack(&backpack).expect("the same stacks");
    assert_eq!(bundle.encode().expect("a bundle"), full);
}

#[test]
fn a_player_can_carry_fewer_stacks_than_the_captured_one() {
    let mut bundle = decode_spawn(&full_spawn(), &measured_extents());
    let mut backpack = bundle.backpack().expect("the captured backpack");
    backpack.retain(|item| item.place != Some(0) && item.place != Some(340));
    bundle.set_backpack(&backpack).expect("fewer stacks");
    assert_eq!(bundle.backpack().expect("a backpack"), backpack);
}

#[test]
fn the_unrelated_7_byte_fragment_at_key_76_stays_an_unrecovered_run() {
    let full = full_spawn();
    let extents = measured_extents();
    let bundle = decode_spawn(&full, &extents);
    let fragment = bundle.records()[0]
        .fragments()
        .iter()
        .find(|fragment| fragment.key() == 76)
        .expect("fragment key 76 is present");
    assert_eq!(
        fragment.payload().type_index(),
        1755,
        "shares the backpack's type index"
    );
    let FragmentPayload::Unrecovered { run, .. } = fragment.payload() else {
        unreachable!("key 76 must not be decoded as the backpack card: it is a different shape")
    };
    assert_eq!(run.len(), 7);
}
