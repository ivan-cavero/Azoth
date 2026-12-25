//! The frames of the client's `0x635` input, over payloads a private client sent to this
//! server on 2026-12-24.

use everfall_wire::{InputAction, parse_action_list_input};

/// A player who attacks.
const ATTACK: &str = "c581b0620000017500112233445566778899aabbccddeeff0001b518b3bf6f92d6e4be75776655443322110000\
    0000000014000001840effffffffffffffff0120031657000000aa034f05f70800049ee04f40200f01004413ff\
    000000000000000800f80000000040f00001000400f80000000020ff0000000100000004ff0000000800000204\
    ff000000000008000200808080803d4ccccd40405db93d3c89d34611f68c452e465f2c10030000000101800000\
    049d1300000000000000ff0000000800000204ff000000000000000200808080804611f68c452e465f2c100300\
    000001800000049c1300000000000000ff0000000800000204ff000000000000000200808080804611f68c452e\
    465f2c110300000001800000049b1300000000000000ff0000000800000204ff00000000000000020080808080\
    4611f68c452e465f2c110300000001800000049a1300000000000000ff0000000800000204ff00000000000000\
    0200808080804611f68c452e465f2c110300000001";

/// A player who opened the inventory two steps ago.
const INVENTORY: &str = "b988cf910000015a1a954abc4b3185bfbe37c3d8592618e00001b518fbde4b9a600d428fbf85314bbc4a951a00\
    000000000a0000018304ffffffffffffffff01200b283f000000a0033705f70800022de04f40200f0100d91300\
    00000000e000001000ff0000000800000204ff000000000000000204808080803d4ccccdc02c107e8000000046\
    1202e5452df4812c06030000000101000000022c130000000000e000001000ff0000000800000204ff00000000\
    0000000204808080800300000001800000022b130000000000fe0000000000000800ff0000000800000204ff00\
    0000000000000200808080804612031a452df3b32c0a0300000001800000022a1300000000000000ff00000008\
    00000204ff000000000000000200808080804612031a452df3b32c0a0300000001800000022913000000000000\
    00ff0000000800000204ff000000000000000200808080804612031a452df3b32c0a0300000001";

fn hex_bytes(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).expect("hex digit pair"))
        .collect()
}

/// Write the length and the CRC-32 a container with this content has.
fn reseal(payload: &mut [u8]) {
    let length = payload.len() as u32 - 8;
    payload[4..8].copy_from_slice(&length.to_be_bytes());
    let mut crc = u32::MAX;
    for &byte in &payload[8..] {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    payload[..4].copy_from_slice(&(!crc).to_be_bytes());
}

#[test]
fn five_frames_come_newest_first_with_their_camera() {
    let input = parse_action_list_input(&hex_bytes(ATTACK)).expect("payload");
    let movement = input.movement.expect("movement block");
    let frames = input.frames.expect("frames");
    let ids: Vec<u16> = frames.iter().map(|frame| frame.id).collect();
    assert_eq!(ids, [1182, 1181, 1180, 1179, 1178]);
    let newest = frames[0];
    assert_eq!(newest.yaw.to_bits(), movement.yaw.to_bits());
    assert_eq!(newest.pitch.to_bits(), movement.pitch.to_bits());
    let place = [movement.newest.x, movement.newest.y, movement.height];
    assert_eq!(newest.camera.map(f32::to_bits), place.map(f32::to_bits));
}

#[test]
fn a_key_is_in_the_frame_it_was_pressed_in_and_in_no_other() {
    for (payload, action, place) in [
        (ATTACK, InputAction::AttackPressed, 0),
        (INVENTORY, InputAction::Inventory, 2),
    ] {
        let input = parse_action_list_input(&hex_bytes(payload)).expect("payload");
        let frames = input.frames.expect("frames");
        for (index, frame) in frames.iter().enumerate() {
            let pressed = frame.actions.contains(action);
            assert_eq!(pressed, index == place, "{action:?} in frame {index}");
        }
    }
}

#[test]
fn an_input_with_a_byte_missing_or_left_over_gives_no_frames() {
    let whole = hex_bytes(ATTACK);
    let mut longer = whole.clone();
    longer.push(0);
    for mut payload in [whole[..whole.len() - 1].to_vec(), longer] {
        reseal(&mut payload);
        let input = parse_action_list_input(&payload).expect("container");
        assert!(input.frames.is_err());
    }
}
