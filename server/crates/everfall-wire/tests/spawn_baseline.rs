//! The type-0x08 spawn baseline bundle: decode one real body, name the two
//! identity spans, then reproduce it byte for byte.
//!
//! The body is the wire-bodies entry `wire_id: 8` (source
//! `corpus:0x2a_T0x8_R.bin`), 46,404 bytes without its `00 01 08` header. The
//! 48 fragment widths come from `research/derived/spawn-fragments.json`; the
//! test parses that file and checks the library constant against it.
//!
//! Only fragments 17 (key 9, type 3935, `local_player_uuid`) and 23 (key 0,
//! type 10, `actor_id`) are typed. The rest stay `Unrecovered` runs.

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
    assert_eq!(SpawnBaselineState::type_indices(), &[10, 3935]);
    for type_index in SpawnBaselineState::type_indices() {
        assert_eq!(
            extents
                .iter()
                .filter(|extent| extent.type_index == *type_index)
                .count(),
            1,
            "typed type index {type_index} appears in exactly one fragment"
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
    assert_eq!(typed, [9, 0], "only the two identity fragments are typed");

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
    assert_eq!(unrecovered, 46, "the other 46 fragments stay runs");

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
