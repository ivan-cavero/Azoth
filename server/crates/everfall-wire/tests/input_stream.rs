//! Read-only parser tests for the client channel-1 0x635 input stream.
//!
//! The fixtures in `fixtures/action_list_inputs.rs` are real captured channel-1
//! bytes ported from `services/world/tests/test_alc.py` and
//! `services/world/tests/test_rep.py` (see that file for the exact sources).
//! The 1.460 installed build is `30fe6461...`; the lab fixtures predate and do
//! not carry that SHA, so they are cited by their source test, not by build.

include!("fixtures/action_list_inputs.rs");

use everfall_wire::{
    ACTION_LIST_INPUT_BODY_ID, ActionListInput, InputError, MOVEMENT_BLOCK_SIZE,
    MOVEMENT_FRAME_OFFSET, MOVEMENT_MARKER, MOVEMENT_PITCH_OFFSET, MOVEMENT_X_OFFSET,
    MOVEMENT_Y_OFFSET, MOVEMENT_YAW_OFFSET, parse_action_list_input,
};

const OBSERVED_ACTOR_GUID: [u8; 16] = [
    0x1a, 0x95, 0x4a, 0xbc, 0x4b, 0x31, 0x85, 0xbf, 0xbe, 0x37, 0xc3, 0xd8, 0x59, 0x26, 0x18, 0xe0,
];

fn hex_bytes(hex: &str) -> Vec<u8> {
    let clean: String = hex.chars().filter(char::is_ascii_hexdigit).collect();
    assert!(
        clean.len().is_multiple_of(2),
        "odd hex length: {}",
        clean.len()
    );
    (0..clean.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&clean[index..index + 2], 16).expect("hex digit pair"))
        .collect()
}

fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let lsb = crc & 1;
            crc = (crc >> 1) ^ (0xEDB8_8320 & lsb.wrapping_neg());
        }
    }
    !crc
}

/// Wrap a body in the measured client container with a valid CRC and length.
fn wrap_body(body: &[u8]) -> Vec<u8> {
    let mut frame = Vec::with_capacity(body.len() + 20);
    frame.extend_from_slice(&OBSERVED_ACTOR_GUID);
    frame.extend_from_slice(&[0x00, 0x01]);
    frame.extend_from_slice(&[0xb5, 0x18]);
    frame.extend_from_slice(body);
    let mut payload = Vec::with_capacity(frame.len() + 8);
    payload.extend_from_slice(&crc32_ieee(&frame).to_be_bytes());
    payload.extend_from_slice(&(frame.len() as u32).to_be_bytes());
    payload.extend_from_slice(&frame);
    payload
}

fn reseal(payload: &mut [u8]) {
    let computed = crc32_ieee(&payload[8..]);
    payload[..4].copy_from_slice(&computed.to_be_bytes());
}

fn assert_close(got: f32, want: f32, tolerance: f32, what: &str) {
    assert!(
        (got - want).abs() <= tolerance,
        "{what}: got {got}, want {want}"
    );
}

fn movement(input: &ActionListInput) -> &everfall_wire::InputMovement {
    input.movement.as_ref().expect("movement block")
}

#[test]
fn the_measured_offsets_are_pinned() {
    assert_eq!(MOVEMENT_YAW_OFFSET, 4);
    assert_eq!(MOVEMENT_PITCH_OFFSET, 8);
    assert_eq!(MOVEMENT_X_OFFSET, 12);
    assert_eq!(MOVEMENT_Y_OFFSET, 16);
    assert_close(MOVEMENT_FRAME_OFFSET.0, -2.2002, 0.000_1, "frame offset x");
    assert_close(MOVEMENT_FRAME_OFFSET.1, 3.3777, 0.000_1, "frame offset y");
}

#[test]
fn a_real_loaded_payload_parses_the_anchor_movement_block() {
    let payload = hex_bytes(LOADED_311);
    let input = parse_action_list_input(&payload).expect("real LOADED_311 parses");
    assert_eq!(input.target, OBSERVED_ACTOR_GUID);
    assert_eq!(input.body.id(), ACTION_LIST_INPUT_BODY_ID);
    assert_eq!(input.body.len(), 283);
    let block = movement(&input);
    assert_eq!(block.marker_offset, 91, "marker body offset measured at 91");
    assert_close(block.yaw, -2.93, 0.000_1, "camera yaw");
    assert_close(block.pitch, -0.012_2, 0.000_1, "camera pitch");
    assert_close(block.newest.x, 9_339.978, 0.001, "newest x");
    assert_close(block.newest.y, 2_804.696, 0.001, "newest y");
    assert_eq!(
        block.buffer.len(),
        1,
        "the idle anchor is one sample, not five"
    );
    assert_eq!(block.buffer[0], block.newest);
}

#[test]
fn the_marker_moves_with_the_body_length_so_no_fixed_offset_is_used() {
    let payload = hex_bytes(LOADED_313);
    let input = parse_action_list_input(&payload).expect("real LOADED_313 parses");
    assert_eq!(input.body.len(), 285);
    let block = movement(&input);
    assert_eq!(block.marker_offset, 93, "two bytes further than LOADED_311");
    assert_close(block.newest.x, 9_341.71, 0.001, "x");
    assert_close(block.newest.y, 2_790.116, 0.001, "y");
    assert_eq!(block.buffer.len(), 1);
}

#[test]
fn a_real_119_byte_channel_one_record_parses_its_anchor_and_frame_offset() {
    let payload = hex_bytes(CAPTURED_119);
    assert_eq!(payload.len(), 119);
    let input = parse_action_list_input(&payload).expect("real 119-byte record parses");
    assert_eq!(input.target, OBSERVED_ACTOR_GUID);
    assert_eq!(input.body.len(), 91);
    let block = movement(&input);
    assert_eq!(block.marker_offset, 63);
    assert_close(block.yaw, -2.6885, 0.000_1, "yaw");
    assert_close(block.pitch, 0.0, 0.000_1, "pitch");
    assert_close(block.newest.x, 9_341.441, 0.001, "anchor x");
    assert_close(block.newest.y, 2_790.11, 0.001, "anchor y");
    assert_eq!(block.buffer.len(), 1);
    let (ax, ay) = block.newest.to_accessor_frame();
    assert_close(ax, 9_343.642, 0.01, "accessor x");
    assert_close(ay, 2_786.733, 0.01, "accessor y");
}

#[test]
fn a_valid_preload_payload_without_the_marker_is_idle_not_an_error() {
    let payload = hex_bytes(PRELOAD_154);
    let input = parse_action_list_input(&payload).expect("real PRELOAD_154 parses");
    assert_eq!(input.body.len(), 126);
    assert!(
        input.movement.is_none(),
        "pre-load body has no movement marker"
    );
}

#[test]
fn the_measured_121_byte_idle_length_carries_marker_at_65_and_one_sample() {
    // Run F1b logged 119/121-byte channel-1 payloads with bodies 91/93 and
    // markers 63/65; the full 121-byte body was not captured, so this synthetic
    // body keeps the measured 93-byte length and marker offset 65.
    let mut body = vec![0u8; 93];
    body[65..69].copy_from_slice(&MOVEMENT_MARKER);
    place_pair(&mut body, 65 + 12, 9_341.5, 2_790.0);
    body[65 + 20..65 + 28].copy_from_slice(&[0x2c, 0x09, 0x03, 0, 0, 0, 0x01, 0x01]);
    let payload = wrap_body(&body);
    assert_eq!(payload.len(), 121);
    let input = parse_action_list_input(&payload).expect("121-byte idle payload parses");
    assert_eq!(input.target, OBSERVED_ACTOR_GUID);
    assert_eq!(input.body.len(), 93);
    let block = movement(&input);
    assert_eq!(block.marker_offset, 65);
    assert_close(block.newest.x, 9_341.5, 0.001, "newest x");
    assert_close(block.newest.y, 2_790.0, 0.001, "newest y");
    assert_eq!(block.buffer.len(), 1, "121-byte idle form keeps one sample");
    assert_eq!(block.buffer[0], block.newest);
}

#[test]
fn a_real_1460_stream_loaded_311_payload_keeps_one_anchor() {
    let payload = hex_bytes(STREAM_1460_311);
    assert_eq!(payload.len(), 311);
    let input = parse_action_list_input(&payload).expect("1.460 311 B payload parses");
    assert_eq!(input.target, OBSERVED_ACTOR_GUID);
    assert_eq!(input.body.len(), 283);
    let block = movement(&input);
    assert_eq!(block.marker_offset, 91);
    assert_close(block.yaw, -0.745_631, 0.000_1, "yaw");
    assert_close(block.pitch, -0.292_299, 0.000_1, "pitch");
    assert_close(block.newest.x, 9_341.41, 0.001, "newest x");
    assert_close(block.newest.y, 2_783.58, 0.001, "newest y");
    assert_close(block.height, 88.01, 0.01, "height");
    assert_eq!(block.buffer.len(), 1, "loaded 311 B form is one anchor");
    assert_eq!(block.buffer[0], block.newest);
}

#[test]
fn real_1460_stream_moving_payloads_yield_five_samples_across_the_new_window() {
    let cases = [
        (
            "488 B",
            STREAM_1460_488,
            488,
            460,
            112,
            -2.693_323_f32,
            0.093_352_f32,
            9_342.005_f32,
            2_784.732_f32,
            9_342.128_f32,
            2_784.822_f32,
        ),
        (
            "521 B",
            STREAM_1460_521,
            521,
            493,
            117,
            -0.826_802_f32,
            -0.220_849_f32,
            9_341.542_f32,
            2_783.896_f32,
            9_341.25_f32,
            2_783.649_f32,
        ),
    ];
    for (
        name,
        hex,
        payload_len,
        body_len,
        marker,
        yaw,
        pitch,
        newest_x,
        newest_y,
        oldest_x,
        oldest_y,
    ) in cases
    {
        let payload = hex_bytes(hex);
        assert_eq!(payload.len(), payload_len, "{name} payload length");
        let input = parse_action_list_input(&payload).expect("1.460 moving payload parses");
        assert_eq!(input.body.len(), body_len, "{name} body length");
        let block = movement(&input);
        assert_eq!(block.marker_offset, marker, "{name} marker offset");
        assert_close(block.yaw, yaw, 0.000_1, "yaw");
        assert_close(block.pitch, pitch, 0.000_1, "pitch");
        assert_close(block.newest.x, newest_x, 0.001, "newest x");
        assert_close(block.newest.y, newest_y, 0.001, "newest y");
        assert_eq!(
            block.buffer.len(),
            5,
            "{name} has five samples newest first"
        );
        assert_eq!(block.buffer[0], block.newest);
        assert_close(block.buffer[4].x, oldest_x, 0.001, "oldest x");
        assert_close(block.buffer[4].y, oldest_y, 0.001, "oldest y");
        for pair in block.buffer.windows(2) {
            let dx = pair[1].x - pair[0].x;
            let dy = pair[1].y - pair[0].y;
            let step = (dx * dx + dy * dy).sqrt();
            assert!(step > 0.0 && step < 1.0, "{name} consecutive step {step}");
        }
    }
}

#[test]
fn a_real_moving_body_wrapped_in_the_measured_container_yields_five_samples() {
    let body = hex_bytes(MOVING_BODY);
    assert_eq!(body.len(), 381);
    let payload = wrap_body(&body);
    assert_eq!(payload.len(), 409, "measured moving payload 403..412 B");
    let input = parse_action_list_input(&payload).expect("moving payload parses");
    let block = movement(&input);
    assert_eq!(block.marker_offset, 101);
    assert_close(block.yaw, -2.6885, 0.000_1, "yaw");
    assert_close(block.newest.x, 9_344.765, 0.001, "newest x");
    assert_close(block.newest.y, 2_783.276, 0.001, "newest y");
    assert_eq!(block.buffer.len(), 5, "five samples newest first");
    assert_close(block.buffer[4].x, 9_344.284, 0.001, "oldest x");
    assert_close(block.buffer[4].y, 2_784.265, 0.001, "oldest y");
    for pair in block.buffer.windows(2) {
        let dx = pair[1].x - pair[0].x;
        let dy = pair[1].y - pair[0].y;
        let step = (dx * dx + dy * dy).sqrt();
        assert!(step > 0.0 && step < 1.0, "consecutive step {step}");
    }
}

#[test]
fn the_container_fails_closed_on_length_crc_marker_and_type() {
    let mut payload = hex_bytes(LOADED_311);
    assert!(matches!(
        parse_action_list_input(&[]),
        Err(InputError::TruncatedContainer { need: 8, have: 0 })
    ));

    let mut wrong_length = payload.clone();
    wrong_length[7] = 0x2e;
    assert!(matches!(
        parse_action_list_input(&wrong_length),
        Err(InputError::LengthMismatch {
            declared: 302,
            actual: 303
        })
    ));

    let mut wrong_crc = payload.clone();
    wrong_crc[0] ^= 0xff;
    assert!(matches!(
        parse_action_list_input(&wrong_crc),
        Err(InputError::CrcMismatch { .. })
    ));

    // Recompute CRC after changing only the typed marker / wire id so those
    // checks are reached rather than a CRC error hiding them.
    payload[24] = 0xff;
    reseal(&mut payload);
    assert!(matches!(
        parse_action_list_input(&payload),
        Err(InputError::MarkerMismatch)
    ));

    let mut wrong_type = hex_bytes(LOADED_311);
    wrong_type[26] = 0xb6; // prefix varint 0xb6 0x18 = 0x636
    wrong_type[27] = 0x18;
    reseal(&mut wrong_type);
    assert!(matches!(
        parse_action_list_input(&wrong_type),
        Err(InputError::WrongWireId { wire_id: 0x636 })
    ));
}

#[test]
fn a_short_body_is_refused() {
    let payload = wrap_body(&[0u8; 8]);
    assert!(matches!(
        parse_action_list_input(&payload),
        Err(InputError::BodyTooShort { len: 8 })
    ));
}

#[test]
fn the_movement_block_fails_closed_on_ambiguity_truncation_and_bad_coordinates() {
    let loaded = hex_bytes(LOADED_311);
    let body = &loaded[28..];

    let mut doubled = body.to_vec();
    doubled.extend_from_slice(&[0x3d, 0x4c, 0xcc, 0xcd]);
    assert!(matches!(
        parse_action_list_input(&wrap_body(&doubled)),
        Err(InputError::AmbiguousMovementMarker)
    ));

    let truncated = &body[..91 + 12];
    assert!(matches!(
        parse_action_list_input(&wrap_body(truncated)),
        Err(InputError::TruncatedMovementBlock {
            marker_offset: 91,
            body_len: 103
        })
    ));

    let mut poisoned = body.to_vec();
    poisoned[91 + 12..91 + 16].copy_from_slice(&[0x71, 0x49, 0xf2, 0xca]);
    assert!(matches!(
        parse_action_list_input(&wrap_body(&poisoned)),
        Err(InputError::InvalidCoordinate { field: "x/y" })
    ));
}

#[test]
fn every_truncation_of_a_real_payload_is_an_error_not_a_panic() {
    let payload = hex_bytes(LOADED_311);
    for cut in 0..payload.len() {
        assert!(
            parse_action_list_input(&payload[..cut]).is_err(),
            "cut at {cut} must fail closed"
        );
    }
}

/// A 44-byte synthetic body: 16-byte head, marker at 16, then six f32 BE
/// (yaw, pitch, x, y, zero, zero), the full measured 28-byte block.
fn movement_body(yaw: f32, pitch: f32, x: f32, y: f32) -> Vec<u8> {
    let mut body = vec![0u8; 16];
    body.extend_from_slice(&[0x3d, 0x4c, 0xcc, 0xcd]);
    for value in [yaw, pitch, x, y, 0.0, 0.0] {
        body.extend_from_slice(&value.to_be_bytes());
    }
    assert_eq!(body.len(), 16 + MOVEMENT_BLOCK_SIZE);
    body
}

fn place_pair(body: &mut [u8], offset: usize, x: f32, y: f32) {
    body[offset..offset + 4].copy_from_slice(&x.to_be_bytes());
    body[offset + 4..offset + 8].copy_from_slice(&y.to_be_bytes());
}

fn body_with_second_sample(gap: usize, second_x: f32) -> Vec<u8> {
    let mut body = movement_body(0.0, 0.0, 100.0, 200.0);
    let offset = 28 + gap;
    body.resize(offset + 8, 0xff);
    place_pair(&mut body, offset, second_x, 200.0);
    body
}

#[test]
fn coordinate_limits_are_inclusive_and_out_of_range_values_fail() {
    for (x, y) in [
        (0.0, 0.0),
        (0.0, 65_536.0),
        (65_536.0, 0.0),
        (65_536.0, 65_536.0),
    ] {
        let payload = wrap_body(&movement_body(0.0, 0.0, x, y));
        let input = parse_action_list_input(&payload).expect("bounds accepted");
        let block = movement(&input);
        assert_close(block.newest.x, x, 0.0, "boundary x");
        assert_close(block.newest.y, y, 0.0, "boundary y");
        assert_eq!(block.buffer.len(), 1);
    }
    for (x, y) in [(-0.01, 0.0), (0.0, -1.0), (65_536.5, 0.0), (0.0, 65_537.0)] {
        assert!(
            matches!(
                parse_action_list_input(&wrap_body(&movement_body(0.0, 0.0, x, y))),
                Err(InputError::InvalidCoordinate { field: "x/y" })
            ),
            "coordinate ({x}, {y}) must fail closed"
        );
    }
}

#[test]
fn nan_and_infinity_fail_closed_in_every_named_movement_field() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(
            matches!(
                parse_action_list_input(&wrap_body(&movement_body(bad, 0.0, 0.0, 0.0))),
                Err(InputError::InvalidCoordinate { field: "yaw" })
            ),
            "bad yaw {bad}"
        );
        assert!(
            matches!(
                parse_action_list_input(&wrap_body(&movement_body(0.0, bad, 0.0, 0.0))),
                Err(InputError::InvalidCoordinate { field: "pitch" })
            ),
            "bad pitch {bad}"
        );
        assert!(
            matches!(
                parse_action_list_input(&wrap_body(&movement_body(0.0, 0.0, bad, 0.0))),
                Err(InputError::InvalidCoordinate { field: "x/y" })
            ),
            "bad x {bad}"
        );
        assert!(
            matches!(
                parse_action_list_input(&wrap_body(&movement_body(0.0, 0.0, 0.0, bad))),
                Err(InputError::InvalidCoordinate { field: "x/y" })
            ),
            "bad y {bad}"
        );
    }
}

#[test]
fn the_buffer_step_limit_is_20_and_a_larger_step_is_not_a_sample() {
    let accepted = parse_action_list_input(&wrap_body(&body_with_second_sample(50, 120.0)))
        .expect("step 20 accepted");
    assert_eq!(
        movement(&accepted).buffer.len(),
        2,
        "step exactly 20 is kept"
    );

    let rejected = parse_action_list_input(&wrap_body(&body_with_second_sample(50, 121.0)))
        .expect("body still parses");
    assert_eq!(
        movement(&rejected).buffer.len(),
        1,
        "step 21 is not a consecutive sample"
    );
}

#[test]
fn the_buffer_search_window_is_50_inclusive_and_128_exclusive() {
    for (gap, expected) in [(49, 1), (50, 2), (127, 2), (128, 1)] {
        let input = parse_action_list_input(&wrap_body(&body_with_second_sample(gap, 100.5)))
            .expect("window body parses");
        assert_eq!(
            movement(&input).buffer.len(),
            expected,
            "gap {gap} expected {expected} sample(s)"
        );
    }
}

#[test]
fn the_buffer_is_capped_at_five_measured_samples() {
    let mut body = movement_body(0.0, 0.0, 100.0, 200.0);
    body.resize(28 + 50 * 6 + 8, 0xff);
    for index in 1..=6u8 {
        place_pair(
            &mut body,
            28 + 50 * usize::from(index),
            100.0 - f32::from(index),
            200.0,
        );
    }
    let input = parse_action_list_input(&wrap_body(&body)).expect("chain parses");
    let block = movement(&input);
    assert_eq!(block.buffer.len(), 5, "cap is the measured five");
    assert_close(block.buffer[0].x, 100.0, 0.0, "newest");
    assert_close(block.buffer[4].x, 96.0, 0.0, "oldest kept");
}

#[test]
fn the_block_tail_is_an_unnamed_variable_trailer_inside_the_cut_bound() {
    let mut full = movement_body(0.0, 0.0, 100.0, 200.0);
    full[16 + 20..16 + 28].copy_from_slice(&[0x2c, 0x09, 0x03, 0, 0, 0, 0x01, 0x01]);
    let input = parse_action_list_input(&wrap_body(&full)).expect("nonzero trailer accepted");
    assert_eq!(movement(&input).buffer.len(), 1);
}

#[test]
fn cuts_at_block_tail_20_to_27_reject_with_valid_crc_and_length() {
    let full = movement_body(0.0, 0.0, 100.0, 200.0);
    assert_eq!(full.len(), 16 + MOVEMENT_BLOCK_SIZE, "28-byte cut bound");
    for cut in 20..MOVEMENT_BLOCK_SIZE {
        let payload = wrap_body(&full[..16 + cut]);
        let declared_len =
            u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]) as usize;
        assert_eq!(declared_len, payload.len() - 8, "container length is valid");
        let declared_crc = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
        assert_eq!(
            crc32_ieee(&payload[8..]),
            declared_crc,
            "container CRC is valid"
        );
        assert!(
            matches!(
                parse_action_list_input(&payload),
                Err(InputError::TruncatedMovementBlock {
                    marker_offset: 16,
                    body_len,
                }) if body_len == 16 + cut
            ),
            "cut at marker+{cut} must be a block error, not a container error"
        );
    }
    let complete = parse_action_list_input(&wrap_body(&full)).expect("28-byte block accepted");
    assert_eq!(movement(&complete).buffer.len(), 1);
}

#[test]
fn every_real_fixture_has_the_full_28_byte_block() {
    for (name, hex) in [
        ("LOADED_311", LOADED_311),
        ("LOADED_313", LOADED_313),
        ("CAPTURED_119", CAPTURED_119),
        ("MOVING_BODY", MOVING_BODY),
        ("STREAM_1460_311", STREAM_1460_311),
        ("STREAM_1460_488", STREAM_1460_488),
        ("STREAM_1460_521", STREAM_1460_521),
    ] {
        let payload = if name == "MOVING_BODY" {
            wrap_body(&hex_bytes(hex))
        } else {
            hex_bytes(hex)
        };
        let input = parse_action_list_input(&payload).expect("real fixture parses");
        let block = movement(&input);
        assert!(
            block.marker_offset + MOVEMENT_BLOCK_SIZE <= input.body.len(),
            "{name} body {} must hold marker {} + 28",
            input.body.len(),
            block.marker_offset
        );
    }
}
