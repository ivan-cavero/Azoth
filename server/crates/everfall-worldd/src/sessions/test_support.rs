//! Fixtures shared by the `sessions` unit tests.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicU16, Ordering};

use everfall_world::{
    InputAction, InputActions, InputFrame, InputObservation, PostV3Ladder, ReceivedRecord,
};

use super::{Outgoing, Sessions, TrialConfig};

/// A plaintext V3 registration request for one character UUID.
///
/// Same measured identity prefix as the captured V3 fixture; used by tests that
/// need two peers to register distinct characters.
pub(crate) fn v3_registration(character_id: &str) -> Vec<u8> {
    v3_registration_in_world(character_id, "00000000-0000-4000-8000-000000000001")
}

/// A plaintext V3 registration request for a character in a chosen world UUID.
pub(crate) fn v3_registration_in_world(character_id: &str, world_id: &str) -> Vec<u8> {
    use everfall_wire::{Compression, Datagram, Envelope, MessageRecord};
    let mut payload = vec![0_u8; 32];
    payload[24..27].copy_from_slice(&[0x00, 0x01, 0x13]);
    for (tag, text) in [
        (4_u32, "6033"),
        (3, "460"),
        (2, "1"),
        (1, "Javelin"),
        (5, "6024067"),
        (0, "[RETAIL]"),
    ] {
        payload.extend_from_slice(&tag.to_be_bytes());
        payload.push(text.len() as u8);
        payload.extend_from_slice(text.as_bytes());
    }
    payload.push(0);
    for text in [
        "sig:14ebb013-eba6-473e-88e4-85f6d45a63d0",
        "127.0.0.1:9000",
        world_id,
        character_id,
    ] {
        payload.push(text.len() as u8);
        payload.extend_from_slice(text.as_bytes());
    }
    let record = MessageRecord::new(0, payload)
        .with_reliable()
        .with_sequence(0)
        .with_reliable_sequence(0);
    Datagram::new(Envelope::new(6, Compression::Plaintext), vec![record])
        .encode()
        .expect("plaintext V3 registration encodes")
}

pub(crate) fn hex_bytes(value: &str) -> Vec<u8> {
    crate::corpus::hex_bytes(value).expect("valid hex fixture")
}

/// Real `SM_CONNECT_REQUEST` datagram, envelope sequence 2.
pub(crate) const CONNECT_REQUEST: &str =
    "80010002a00005030000ffff0000000501880006ffff000000050101880002ffff2006";

/// Real V3 registration request datagram, envelope sequence 5.
pub(crate) const V3_REGISTRATION: &str = "81010005f00205045b000300000000890bd9290000099d0c00090200f00e0113970c0a5d06000000040436303331000000030334303000000002010e00f00501074a6176656c696e00000005073630303431351800f23700085b52455441494c5d00287369673a31373134383230302d616238662d343032302d393934322d3666636338376362663966340e3132372e302e302e313a393030302430300200102d0700702d343030302d380500000f00030200333124310100102d08000b0500040200ff473d616d7a6e312e646576656c6f706572506572736f6e6149642e66633930366330372d343261322d326464312d663539662d39633536636634663231326300103b321137363536313139373936303238373933300024d300116000006ace96fe0400045701520a000001010d002f01015b0003af8620737465616d7c61350200ffffad506135613561";

pub(crate) const CLOCK_MS: u32 = 0x9947_9CB9;

pub(crate) fn peer(port: u16) -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], port))
}

pub(crate) fn answered_replies(outgoing: Outgoing) -> Vec<Vec<u8>> {
    assert!(matches!(outgoing, Outgoing::Answered { .. }));
    let Outgoing::Answered { answer, .. } = outgoing else {
        return Vec::new();
    };
    answer.replies
}

pub(crate) fn sessions_with_single_ladder(
    trial: TrialConfig,
    ladder: Option<PostV3Ladder>,
) -> Sessions {
    let ladders = match ladder {
        Some(ladder) => vec![(ladder.actor_guid(), Some(ladder))],
        None => Vec::new(),
    };
    Sessions::new(trial, ladders)
}

pub(crate) fn movement_observation(x: f32, y: f32) -> InputObservation {
    InputObservation::Movement {
        target: [0xab; 16],
        body_len: 283,
        marker_offset: 101,
        yaw: -2.6885,
        pitch: -0.0,
        x,
        y,
        height: 87.5,
        samples: 5,
        frames: Ok(Vec::new()),
    }
}

/// The record of a player who walks ahead and whose camera is at `(x, y)`.
pub(crate) fn walking_record(x: f32, y: f32) -> ReceivedRecord {
    static NEXT_FRAME: AtomicU16 = AtomicU16::new(0);
    let mut record = movement_record(x, y);
    if let Some(InputObservation::Movement {
        yaw,
        pitch,
        height,
        frames,
        ..
    }) = &mut record.input
    {
        *frames = Ok(vec![InputFrame {
            id: NEXT_FRAME.fetch_add(1, Ordering::Relaxed),
            actions: InputActions::of(&[InputAction::Forward]),
            yaw: *yaw,
            pitch: *pitch,
            camera: [x, y, *height],
            velocity: [0.0; 3],
        }]);
    }
    record
}

pub(crate) fn movement_record(x: f32, y: f32) -> ReceivedRecord {
    ReceivedRecord {
        index: 0,
        channel: 1,
        flags: 0x20,
        system_message_id: None,
        payload_len: 311,
        head: Vec::new(),
        verdict: everfall_world::ReceivedVerdict::NoAnswerNeeded,
        input: Some(movement_observation(x, y)),
        input_payload: None,
    }
}

/// As `walking_record`, for a player who presses nothing.
pub(crate) fn standing_record(x: f32, y: f32) -> ReceivedRecord {
    let mut record = walking_record(x, y);
    if let Some(InputObservation::Movement {
        frames: Ok(frames), ..
    }) = &mut record.input
    {
        for frame in frames {
            frame.actions = InputActions::of(&[]);
        }
    }
    record
}

pub(crate) fn a1_claim(index: u32) -> (f32, f32) {
    const START_X: f32 = 9341.434;
    const START_Y: f32 = 2790.1025;
    const END_X: f32 = 9351.501;
    const END_Y: f32 = 2769.4297;
    let fraction = f64::from(index) / 90.0;
    let x = (f64::from(START_X) + (f64::from(END_X) - f64::from(START_X)) * fraction) as f32;
    let y = (f64::from(START_Y) + (f64::from(END_Y) - f64::from(START_Y)) * fraction) as f32;
    (x, y)
}
