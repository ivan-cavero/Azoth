//! Client-side encoders for the two messages the simulated player sends.
//!
//! The wire crate stays a pure decoder/Atlas codec; these encoders live with the
//! simulated player. The opaque reference bytes come from committed fixtures and
//! are for test use only; their meaning is unknown.

use everfall_wire::{
    ACTION_LIST_INPUT_WIRE_ID, BuildTag, InputAction, InputActions, InputFrame,
    MOVEMENT_BUFFER_MAX_SAMPLES, RECORD_TYPE_MARKER, WireError, Writer, height_to_wire,
};

/// Measured local facet id in the shared message head of every captured 0x635.
const ACTION_LIST_LOCAL_FACET_ID: u64 = 0xfbde_4b9a_600d_428f;

/// Opaque reference bytes from fixture `STREAM_1460_311` body `0x10..0x2d`
/// (`reference_state_block`); meaning unknown, test use only.
const ACTION_REFERENCE_STATE_BLOCK: [u8; 29] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0x35, 0x00, 0x00, 0x01, 0x85, 0x03, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xff, 0xff, 0xff, 0x01, 0x20, 0x04, 0x23, 0x56, 0x00, 0x00, 0x00, 0xa7, 0x03,
];

/// Opaque reference byte from the same fixture (body `0x2d`, `frame_flags`);
/// meaning unknown, test use only.
const ACTION_FRAME_FLAGS: u8 = 0x34;

/// Opaque reference bytes of the V3 request `prelude` from the captured retry
/// fixture; meaning unknown, test use only. Marker `00 01 13` sits at offset 24.
const REGISTRATION_PRELUDE: [u8; 32] = [
    0x89, 0x0b, 0xd9, 0x29, 0x00, 0x00, 0x09, 0x9d, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x13, 0x97, 0x0c, 0x0a, 0x5d, 0x06,
];

const BUILD_TAG_COUNT: usize = 6;
const ACTION_WORDS: usize = 19;

const NAMED_ACTIONS: [InputAction; 18] = [
    InputAction::Forward,
    InputAction::Back,
    InputAction::Left,
    InputAction::Right,
    InputAction::AttackPressed,
    InputAction::AttackHeld,
    InputAction::Block,
    InputAction::Crouch,
    InputAction::Prone,
    InputAction::Walk,
    InputAction::Jump,
    InputAction::Dodge,
    InputAction::Inventory,
    InputAction::Sheathe,
    InputAction::FirstWeapon,
    InputAction::SecondWeapon,
    InputAction::ZoomIn,
    InputAction::ZoomOut,
];

/// Encode a client 0x635 channel-1 payload with a newest-first frame history.
///
/// Container: `[crc32 BE][len BE][actor][00 01][prefix-varint 0x635][body]`.
/// The first frame writes the 0.05 marker, yaw/pitch and camera place; later
/// frames are deltas against the previous frame in the message (newest first).
///
/// # Errors
/// Returns a [`WireError`] for no frames, or for more than a message holds.
pub fn encode_action_list_input(
    actor: [u8; 16],
    frames: &[InputFrame],
) -> Result<Vec<u8>, WireError> {
    if frames.is_empty() || frames.len() > MOVEMENT_BUFFER_MAX_SAMPLES {
        return Err(WireError::OutOfRange {
            field: "frame_count",
            max: MOVEMENT_BUFFER_MAX_SAMPLES as u64,
            value: frames.len() as u64,
        });
    }
    let mut body = Vec::new();
    let mut writer = Writer::new(&mut body);
    writer.u64be(ACTION_LIST_LOCAL_FACET_ID);
    let mut actor_word = [0_u8; 8];
    actor_word.copy_from_slice(&actor[..8]);
    writer.u64be(u64::from_le_bytes(actor_word));
    writer.raw(&ACTION_REFERENCE_STATE_BLOCK);
    writer.u8(ACTION_FRAME_FLAGS);
    writer.u8(frames.len() as u8);

    let mut previous = InputFrame {
        id: 0,
        actions: InputActions::NONE,
        yaw: 0.0,
        pitch: 0.0,
        camera: [0.0; 3],
        velocity: [0.0; 3],
    };
    for (index, frame) in frames.iter().enumerate() {
        let mut mask = 0_u32;
        if index == 0 {
            mask |= 1 << 5;
        }
        if index == 0
            || frame.yaw.to_bits() != previous.yaw.to_bits()
            || frame.pitch.to_bits() != previous.pitch.to_bits()
        {
            mask |= 1 << 6;
        }
        if frame.camera.map(f32::to_bits) != previous.camera.map(f32::to_bits) {
            mask |= 1 << 7;
        }
        writer.u8((mask & 0xff) as u8);
        writer.u8(((mask >> 8) & 0xff) as u8);
        writer.u8(((mask >> 16) & 0xff) as u8);
        writer.u16be(frame.id);
        write_actions(&mut writer, frame.actions)?;
        writer.raw(&[0x80; 4]);
        if mask & (1 << 5) != 0 {
            writer.f32be(0.05);
        }
        if mask & (1 << 6) != 0 {
            writer.f32be(frame.yaw);
            writer.f32be(frame.pitch);
        }
        if mask & (1 << 7) != 0 {
            writer.f32be(frame.camera[0]);
            writer.f32be(frame.camera[1]);
            writer.u16be(height_to_wire(frame.camera[2]));
        }
        writer.u8(3);
        for _ in 0..3 {
            writer.prefix_varint64(0)?;
        }
        previous = *frame;
    }

    let mut frame = Vec::with_capacity(20 + body.len());
    frame.extend_from_slice(&actor);
    frame.extend_from_slice(&RECORD_TYPE_MARKER);
    Writer::new(&mut frame).prefix_varint(u64::from(ACTION_LIST_INPUT_WIRE_ID))?;
    frame.extend_from_slice(&body);
    let len = u32::try_from(frame.len()).map_err(|_| WireError::OutOfRange {
        field: "container.len",
        max: u64::from(u32::MAX),
        value: frame.len() as u64,
    })?;
    let mut payload = Vec::with_capacity(8 + frame.len());
    payload.extend_from_slice(&crc32_ieee(&frame).to_be_bytes());
    payload.extend_from_slice(&len.to_be_bytes());
    payload.extend_from_slice(&frame);
    Ok(payload)
}

fn write_actions(writer: &mut Writer<'_>, actions: InputActions) -> Result<(), WireError> {
    let mut words = [0_u32; ACTION_WORDS];
    for action in NAMED_ACTIONS {
        if actions.contains(action) {
            let bit = action as usize;
            words[bit / 32] |= 1 << (bit % 32);
        }
    }
    writer.u8(ACTION_WORDS as u8);
    for pair in words.chunks(2) {
        let low = u64::from(pair[0]);
        let high = pair.get(1).map_or(0, |word| u64::from(*word));
        writer.prefix_varint64(low | (high << 32))?;
    }
    Ok(())
}

/// Encode the measured identity prefix of a client V3 registration request.
///
/// Opaque prelude bytes are the captured fixture value; fields from build tags
/// through character id are the card's identity prefix. The request ends there.
pub(crate) fn encode_registration_request(
    build_tags: &[BuildTag],
    client_signature: &str,
    client_endpoint: &str,
    world_id: &str,
    character_id: &str,
) -> Result<Vec<u8>, WireError> {
    let mut out = Vec::new();
    let mut writer = Writer::new(&mut out);
    writer.raw(&REGISTRATION_PRELUDE);
    let mut seen = 0_u8;
    for build in build_tags {
        let bit = u8::try_from(build.tag)
            .ok()
            .filter(|tag| usize::from(*tag) < BUILD_TAG_COUNT)
            .ok_or(WireError::OutOfRange {
                field: "build_tag.tag",
                max: BUILD_TAG_COUNT as u64 - 1,
                value: u64::from(build.tag),
            })?;
        if seen & (1 << bit) != 0 {
            return Err(WireError::Unexpected {
                field: "build_tag.set",
            });
        }
        seen |= 1 << bit;
        writer.u32be(build.tag);
        write_short_string(&mut writer, "build_tag.text", &build.text)?;
    }
    if seen != (1 << BUILD_TAG_COUNT) - 1 {
        return Err(WireError::Unexpected {
            field: "build_tag.set",
        });
    }
    writer.u8(0);
    for text in [client_signature, client_endpoint, world_id, character_id] {
        write_short_string(&mut writer, "registration.string", text)?;
    }
    Ok(out)
}

fn write_short_string(
    writer: &mut Writer<'_>,
    field: &'static str,
    text: &str,
) -> Result<(), WireError> {
    let bytes = text.as_bytes();
    let len = u8::try_from(bytes.len()).map_err(|_| WireError::ValueTooLong {
        field,
        max: usize::from(u8::MAX),
        len: bytes.len(),
    })?;
    writer.u8(len);
    writer.raw(bytes);
    Ok(())
}

fn crc32_ieee(bytes: &[u8]) -> u32 {
    const POLYNOMIAL: u32 = 0xEDB8_8320;
    let mut crc = 0xFFFF_FFFF_u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let lsb = crc & 1;
            crc = (crc >> 1) ^ (POLYNOMIAL & lsb.wrapping_neg());
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;
    use everfall_wire::{RegistrationRequest, parse_action_list_input};

    #[test]
    fn action_payload_round_trips_with_measured_head_and_zero_angles() {
        let actor = [0x11; 16];
        let frames: Vec<InputFrame> = (0..5)
            .map(|index| InputFrame {
                id: 5 - index,
                actions: InputActions::of(&[InputAction::Forward]),
                yaw: 0.0,
                pitch: 0.0,
                camera: [9_344.142, 2_783.732_7 + f32::from(index) * 0.1, 87.5],
                velocity: [0.0; 3],
            })
            .collect();
        let payload = encode_action_list_input(actor, &frames).expect("encode");
        let body = &payload[28..];
        assert_eq!(&body[16..45], &ACTION_REFERENCE_STATE_BLOCK);
        assert_eq!(body[45], ACTION_FRAME_FLAGS);
        assert_eq!(body[46], 5);
        let input = parse_action_list_input(&payload).expect("parse");
        assert_eq!(input.target, actor);
        let movement = input.movement.expect("movement block");
        assert_eq!(movement.yaw.to_bits(), 0.0_f32.to_bits());
        assert_eq!(movement.pitch.to_bits(), 0.0_f32.to_bits());
        assert!((movement.newest.x - 9_344.142).abs() < 0.001);
        let decoded = input.frames.expect("frames");
        assert_eq!(decoded.len(), 5);
        assert_eq!(decoded[0].actions, frames[0].actions);
    }

    #[test]
    fn registration_prefix_round_trips_with_measured_prelude() {
        let tags: Vec<BuildTag> = ["[RETAIL]", "Javelin", "1", "460", "6033", "6024067"]
            .iter()
            .enumerate()
            .map(|(index, text)| BuildTag {
                tag: index as u32,
                text: (*text).to_owned(),
            })
            .collect();
        let payload = encode_registration_request(
            &tags,
            "sig:14ebb013-eba6-473e-88e4-85f6d45a63d0",
            "127.0.0.1:9000",
            "00000000-0000-4000-8000-000000000001",
            "11111111-1111-1111-1111-111111111111",
        )
        .expect("encode");
        assert_eq!(&payload[..32], &REGISTRATION_PRELUDE);
        assert_eq!(&payload[24..27], &[0x00, 0x01, 0x13]);
        let decoded = RegistrationRequest::decode(&payload).expect("decode");
        assert_eq!(decoded.build_tags, tags);
        assert_eq!(decoded.character_uuid(), Some([0x11; 16]));
    }
}
