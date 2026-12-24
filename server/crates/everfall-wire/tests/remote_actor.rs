//! Records 88 and 90 in the redacted replay. Capture build unknown; header names use
//! 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033.
//! See envelope.state-bundle.remote-actor. Widths apply only to this fixture.

use everfall_wire::{
    Bundle, BundleError, FragmentExtent, PackedQuaternion, REMOTE_ACTOR_RECORD_ID, Reader,
    RemoteActorState, SequenceTime, SlayerLayer, SpawnGdeMetadata,
};
use std::fs;
use std::path::Path;

fn captured(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../research/fixtures/replay/messages-redacted.txt");
    let text = fs::read_to_string(path).expect("redacted replay");
    let header = format!("file: {name}");
    let mut lines = text.lines();
    lines.find(|line| *line == header).expect("capture header");
    lines.find(|line| *line == "raw:").expect("raw body");
    let mut body = Vec::new();
    for line in lines.take_while(|line| !line.is_empty()) {
        let (hex, _) = line.split_once('|').expect("hex dump row");
        let mut words = hex.split_whitespace();
        let offset = usize::from_str_radix(words.next().expect("offset"), 16).expect("hex offset");
        assert_eq!(offset, body.len());
        // Match ReplayStore's placeholder for the redacted character UUID.
        body.extend(words.map(|word| match word {
            "XX" | "xx" => 0,
            _ => u8::from_str_radix(word, 16).expect("hex byte"),
        }));
    }
    body
}

fn extents() -> [FragmentExtent; 16] {
    [
        (29, 6234, 10),
        (43, 1525, 12),
        (9, 3935, 55),
        (41, 15, 48),
        (44, 4236, 97),
        (12, 1195, 25),
        (14, 1528, 7),
        (70, 899, 6),
        (49, 3152, 6),
        (71, 4878, 10),
        (39, 5620, 12),
        (16, 11, 108),
        (0, 10, 38),
        (55, 4176, 7),
        (62, 3183, 174),
        (13, 603, 3),
    ]
    .map(|(key, type_index, payload_len)| FragmentExtent {
        key,
        type_index,
        payload_len,
    })
}

#[test]
fn remote_actor_bundle_round_trips_and_edits_only_actor_and_position() {
    let body = captured("0x8a_T0x8_R.bin");
    let mut bundle =
        Bundle::<RemoteActorState>::decode(&body, &RemoteActorState::EXTENTS).expect("record 90");
    let record = &bundle.records()[0];
    assert_eq!(record.record_id(), REMOTE_ACTOR_RECORD_ID);
    assert_eq!(record.fragments().len(), 16);
    assert_eq!(bundle.encode().expect("round trip"), body);

    let original_actor = bundle
        .components()
        .find_map(RemoteActorState::gde_metadata)
        .expect("actor metadata")
        .actor_id();
    let (original_x, original_y) = bundle
        .components()
        .find_map(RemoteActorState::alc)
        .expect("alc movement")
        .position();
    assert_eq!(original_x.to_bits(), 0x4612_0a19);
    assert_eq!(original_y.to_bits(), 0x4529_f355);
    let original_height = bundle
        .components()
        .find_map(RemoteActorState::alc)
        .expect("alc movement")
        .height();
    assert!(
        (original_height - 82.69).abs() < 0.01,
        "height {original_height}"
    );

    let replacement = [0x42; 16];
    let (new_x, new_y) = (9342.75_f32, 2787.5_f32);
    for component in bundle.components_mut() {
        if let Some(gde) = component.gde_metadata_mut() {
            gde.set_actor_id(replacement);
        }
        if let Some(alc) = component.alc_mut() {
            alc.set_position(new_x, new_y, 87.5);
        }
    }
    let encoded = bundle.encode().expect("edited bake");
    assert_eq!(encoded.len(), body.len());
    let decoded =
        Bundle::<RemoteActorState>::decode(&encoded, &RemoteActorState::EXTENTS).expect("edited");
    let actor = decoded
        .components()
        .find_map(RemoteActorState::gde_metadata)
        .expect("actor metadata")
        .actor_id();
    assert_eq!(actor, replacement);
    assert_ne!(actor, original_actor);
    let (x, y) = decoded
        .components()
        .find_map(RemoteActorState::alc)
        .expect("alc movement")
        .position();
    assert_eq!(x.to_bits(), new_x.to_bits());
    assert_eq!(y.to_bits(), new_y.to_bits());
    let height = decoded
        .components()
        .find_map(RemoteActorState::alc)
        .expect("alc movement")
        .height();
    assert!((height - 87.5).abs() < 0.01, "height {height}");
    let changed: Vec<usize> = body
        .iter()
        .zip(&encoded)
        .enumerate()
        .filter_map(|(index, (a, b))| (a != b).then_some(index))
        .collect();
    assert!(!changed.is_empty());
    let payload = body.len() - 665;
    assert!(
        changed.iter().all(|index| {
            (*index >= payload + 456 && *index < payload + 472)
                || (*index >= payload + 374 && *index < payload + 384)
                || (*index >= payload + 347 && *index < payload + 350)
        }),
        "unexpected changed offsets: {changed:?}"
    );
}

/// The two expected values are what a live client held for these bytes
/// (`run-20261224-two-actors-default`).
#[test]
fn state_id_and_time_read_as_the_client_reads_them_and_can_be_replaced() {
    let body = captured("0x8a_T0x8_R.bin");
    let mut bundle =
        Bundle::<RemoteActorState>::decode(&body, &RemoteActorState::EXTENTS).expect("record 90");
    let alc = bundle
        .components_mut()
        .find_map(RemoteActorState::alc_mut)
        .expect("alc");
    assert_eq!(alc.state_id(), 35_059);
    assert_eq!(alc.world_time_us(), 831_069_619_905_075);

    // The largest offset, one step before the anchor moves.
    alc.set_state_id(0x1234);
    alc.set_world_time_us(831_069_659_999_999);
    let encoded = bundle.encode().expect("edited bake");
    let decoded =
        Bundle::<RemoteActorState>::decode(&encoded, &RemoteActorState::EXTENTS).expect("edited");
    let alc = decoded
        .components()
        .find_map(RemoteActorState::alc)
        .expect("alc");
    assert_eq!(alc.state_id(), 0x1234);
    assert_eq!(
        alc.world_time_us(),
        831_069_659_999_000,
        "the wire keeps milliseconds"
    );
}

/// The captured player had stood for 4476 states of 50 ms, which is the time its
/// sequence had played.
#[test]
fn the_full_body_layer_reads_as_a_standing_player_and_can_be_replaced() {
    let body = captured("0x8a_T0x8_R.bin");
    let mut bundle =
        Bundle::<RemoteActorState>::decode(&body, &RemoteActorState::EXTENTS).expect("record 90");
    let alc = bundle
        .components_mut()
        .find_map(RemoteActorState::alc_mut)
        .expect("alc");
    let (layer, time) = alc.full_body();
    assert_eq!(
        layer,
        SlayerLayer {
            state: Some(30),
            started: 30_583,
            sequence: Some(1080),
        }
    );
    let played = f32::from(alc.state_id() - layer.started) / 20.0;
    assert!((time.seconds() - played).abs() < 0.05, "{time:?}");

    let running = SlayerLayer {
        state: Some(25),
        started: 35_059,
        sequence: Some(3049),
    };
    alc.set_full_body(running, SequenceTime::from_seconds(1.5));
    alc.set_rotation(PackedQuaternion::from_yaw(0.5));
    let encoded = bundle.encode().expect("edited bake");
    let decoded =
        Bundle::<RemoteActorState>::decode(&encoded, &RemoteActorState::EXTENTS).expect("edited");
    let (layer, time) = decoded
        .components()
        .find_map(RemoteActorState::alc)
        .expect("alc")
        .full_body();
    assert_eq!(layer, running);
    assert!((time.seconds() - 1.5).abs() < 0.01, "{time:?}");
}

#[test]
fn remote_identity_is_independent_of_the_other_fifteen_fragments() {
    let body = captured("0x8a_T0x8_R.bin");
    let mut bundle = Bundle::<SpawnGdeMetadata>::decode(&body, &extents()).expect("record 90");
    assert_eq!(bundle.records().len(), 1);
    let record = &bundle.records()[0];
    assert_eq!(record.record_id(), 90);
    assert_eq!(record.fragments().len(), 16);
    assert_eq!(bundle.encode().expect("round trip"), body);
    assert_eq!(bundle.components().count(), 1);
    let actor = bundle.components_mut().next().expect("actor metadata");
    let start = body.len() - 665 + 456;
    assert_eq!(actor.actor_id(), body[start..start + 16]);
    let replacement = [0x42; 16];
    assert_ne!(actor.actor_id(), replacement);
    actor.set_actor_id(replacement);
    let mut expected = body;
    expected[start..start + 16].copy_from_slice(&replacement);
    assert_eq!(bundle.encode().expect("re-encode actor"), expected);
}

#[test]
fn variable_sequence_width_moves_the_same_position_by_one_byte() {
    // Payload offsets from the redacted replay, excluding the 13-byte envelope.
    for (name, start, offset, expected_bits) in [
        ("0x84_T0x8_R.bin", 300, 50, [0x4611_dfda, 0x4530_fe34]),
        ("0xa8_T0x8_R.bin", 300, 51, [0x4611_dfda, 0x4530_fe34]),
        ("0x8a_T0x8_R.bin", 324, 50, [0x4612_0a19, 0x4529_f355]),
        ("0xac_T0x8_R.bin", 324, 50, [0x4612_0a19, 0x4529_f355]),
    ] {
        let body = captured(name);
        let payload = &body[13..];
        assert_eq!(&payload[start - 2..start], &[16, 11], "{name}");
        let mut reader = Reader::new(&payload[start..]);
        assert_eq!(
            reader
                .u8("groups")
                .expect("complete remote movement fixture"),
            1
        );
        assert_eq!(
            reader
                .mask_varint("entry_mask")
                .expect("complete remote movement fixture"),
            0x0021_ff3f_afff_ffff
        );
        reader
            .take("remote_prefix", 22)
            .expect("complete remote movement fixture");
        for _ in 0..4 {
            reader
                .prefix_varint("slayerStateId")
                .expect("complete remote movement fixture");
            reader
                .u16be("slayerStateIdStarted")
                .expect("complete remote movement fixture");
            reader
                .prefix_varint("slayerSequenceId")
                .expect("complete remote movement fixture");
        }
        reader
            .take("remote_before_xy", 2)
            .expect("complete remote movement fixture");
        assert_eq!(reader.position(), offset, "{name}");
        let xy = [
            reader.f32be("x").expect("complete remote movement fixture"),
            reader.f32be("y").expect("complete remote movement fixture"),
        ];
        assert_eq!(xy.map(f32::to_bits), expected_bits, "{name}");
    }
}

#[test]
fn later_bundle_has_more_than_one_record() {
    let first = captured("0x8a_T0x8_R.bin");
    let later = captured("0xac_T0x8_R.bin");
    let initial = &first[first.len() - 665..];
    let payload = &later[later.len() - 962..];
    let differences: Vec<_> = initial
        .iter()
        .zip(payload)
        .enumerate()
        .filter_map(|(i, (a, b))| (a != b).then_some(i))
        .collect();
    assert_eq!(differences, [333, 334, 335, 373]);
    assert_eq!(&payload[665..667], &[24, 3]);
    assert!(matches!(
        Bundle::<SpawnGdeMetadata>::decode(&later, &extents()),
        Err(BundleError::NoExtent { key: 1 })
    ));
}
