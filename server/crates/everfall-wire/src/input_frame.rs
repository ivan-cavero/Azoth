//! The input frames inside the body of `0x635`: what one client did in each of its
//! last simulation steps.
//!
//! The encoder is `0x142a26320` / `0x142a26340` in build
//! 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033. The body holds a
//! head and then up to five frames, newest first. Each frame carries only what differs
//! from the one before it in the message, and the first one what differs from zero.

use crate::action_list_input::is_place;
use crate::framing::{Reader, WireError};
use crate::input_action::InputActions;
use crate::world_height::height_from_wire;

/// What a client did in one simulation step of 50 ms.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputFrame {
    /// The number of the step. It wraps.
    pub id: u16,
    /// The keys and buttons that acted in this step.
    pub actions: InputActions,
    /// Camera yaw in radians, from +Y.
    pub yaw: f32,
    /// Camera pitch in radians, positive downwards.
    pub pitch: f32,
    /// World position of the camera, not of the player.
    pub camera: [f32; 3],
    /// Metres per second that are left of a run into a melee attack; zero at all other times.
    /// What the attack or a dodge itself adds is not in it (`field.input.velocity`).
    pub velocity: [f32; 3],
}

/// The furthest a client's camera turns: half a circle either way. 7.7 million recorded inputs
/// go up to 3.1407.
const YAW_MAX: f32 = 3.2;
/// The furthest it looks up or down: straight. Recordings go up to 0.4042.
const PITCH_MAX: f32 = core::f32::consts::FRAC_PI_2;

/// Whether a client's camera can look this way.
pub(crate) fn is_look(yaw: f32, pitch: f32) -> bool {
    yaw.abs() <= YAW_MAX && pitch.abs() <= PITCH_MAX
}

impl InputFrame {
    /// Whether a client can have sent this. No comparison holds for what is not a number.
    #[must_use]
    pub fn is_plausible(&self) -> bool {
        let [x, y, height] = self.camera;
        let numbers = [height, self.velocity[0], self.velocity[1], self.velocity[2]];
        is_look(self.yaw, self.pitch)
            && is_place(x)
            && is_place(y)
            && numbers.iter().all(|number| number.abs() <= HALF_MAX)
    }
}

/// The members of a frame that decide which other members follow.
#[derive(Clone, Copy)]
struct Previous {
    options: u64,
    has_target: bool,
    frame: InputFrame,
}

/// A position: two floats and a packed height.
const POSITION: usize = 10;
/// A 16-byte entity id and the `u64` that goes with it.
const ENTITY: usize = 24;
/// The largest half float, and more than any height the wire holds.
const HALF_MAX: f32 = 65_504.0;
/// Bytes of one entry in each of the three lists of hits, whose decoders are
/// `0x142a1b2b0`, `0x142a1b070` and `0x142a1ae00`. The second one is a shot.
const HIT_LISTS: [usize; 3] = [104, 192, 96];

/// Reads the presence bits of the members that are not always declared: a bit is
/// spent only when the member's option is on.
struct Presence {
    mask: u32,
    next: u32,
}

impl Presence {
    const FIRST: u32 = 9;

    const fn take(&mut self) -> bool {
        let present = self.mask >> self.next & 1 != 0;
        self.next += 1;
        present
    }
}

/// Read every frame of an input body, newest first.
///
/// # Errors
/// Returns a [`WireError`] when the body ends early, has bytes left over or holds a
/// member whose layout was never seen.
pub(crate) fn read_input_frames(body: &[u8]) -> Result<Vec<InputFrame>, WireError> {
    let mut reader = Reader::new(body);
    skip_head(&mut reader)?;
    let count = reader.u8("frame_count")?;
    let mut previous = Previous {
        options: 0,
        has_target: false,
        frame: InputFrame {
            id: 0,
            actions: InputActions::NONE,
            yaw: 0.0,
            pitch: 0.0,
            camera: [0.0; 3],
            velocity: [0.0; 3],
        },
    };
    let mut frames = Vec::new();
    for _ in 0..count {
        previous = read_frame(&mut reader, previous)?;
        frames.push(previous.frame);
    }
    reader.finish()?;
    Ok(frames)
}

/// The members before the frames. None of them has a known meaning.
fn skip_head(reader: &mut Reader<'_>) -> Result<(), WireError> {
    reader.take("head", 16 + 4)?;
    for _ in 0..3 {
        reader.prefix_varint64("head")?;
    }
    reader.u8("head")?;
    if reader.bool_byte("head")? {
        reader.prefix_varint64("head")?;
    }
    reader.take("head", 8 + 1)?;
    for _ in 0..3 {
        reader.prefix_varint64("head")?;
    }
    reader.u8("head")?;
    for _ in 0..reader.prefix_varint64("head")? {
        reader.prefix_varint64("head")?;
        reader.prefix_varint64("head")?;
    }
    for _ in 0..4 {
        reader.prefix_varint64("head")?;
    }
    Ok(())
}

fn read_frame(reader: &mut Reader<'_>, previous: Previous) -> Result<Previous, WireError> {
    const FIELD: &str = "input_frame";
    let mut now = previous;
    let [low, middle, high] = [reader.u8(FIELD)?, reader.u8(FIELD)?, reader.u8(FIELD)?];
    let mask = u32::from_le_bytes([low, middle, high, 0]);
    let has = |bit: u32| mask >> bit & 1 != 0;
    now.frame.id = reader.u16be("id")?;
    if has(0) {
        now.options = reader.prefix_varint64("options")?;
    }
    for bit in 1..=3 {
        if has(bit) {
            reader.u8(FIELD)?;
        }
    }
    if has(4) {
        reader.u16be(FIELD)?;
    }
    now.frame.actions = InputActions::read_from(reader)?;
    reader.take("axes", 4)?;
    if has(5) {
        reader.f32be("step_seconds")?;
    }
    if has(6) {
        (now.frame.yaw, now.frame.pitch) = read_look(reader)?;
    }
    if has(7) {
        now.frame.camera = read_camera(reader)?;
    }
    // Three says that this member is absent.
    if reader.u8(FIELD)? != 3 {
        reader.take(FIELD, 1 + POSITION + 6)?;
    }
    if has(8) {
        return Err(WireError::Unexpected {
            field: "input_frame.box",
        });
    }
    let option = |bit: u32| now.options >> bit & 1 != 0;
    if option(0) {
        for _ in 0..3 {
            reader.prefix_varint64(FIELD)?;
        }
    }
    let mut presence = Presence {
        mask,
        next: Presence::FIRST,
    };
    if option(11) && presence.take() {
        reader.take(FIELD, POSITION)?;
    }
    if option(8) {
        if presence.take() {
            reader.take(FIELD, POSITION)?;
        }
        if presence.take() {
            reader.take(FIELD, ENTITY)?;
        }
    }
    if presence.take() {
        now.has_target = reader.bool_byte(FIELD)?;
    }
    if now.has_target {
        if presence.take() {
            reader.take(FIELD, POSITION)?;
        }
        if presence.take() {
            reader.take(FIELD, ENTITY + 8)?;
        }
    }
    if option(14) && presence.take() {
        reader.take(FIELD, 8)?;
    }
    for entry in HIT_LISTS {
        for _ in 0..reader.prefix_varint64("hits")? {
            reader.take("hits", entry)?;
        }
    }
    if option(15) && presence.take() {
        reader.take(FIELD, POSITION)?;
    }
    if presence.take() {
        now.frame.velocity = read_velocity(reader)?;
    }
    if option(16) {
        reader.take(FIELD, 8)?;
    }
    if option(18) {
        reader.u8(FIELD)?;
    }
    if presence.take() {
        reader.u8(FIELD)?;
    }
    if presence.take() {
        reader.take(FIELD, 4)?;
    }
    if option(0) && presence.take() {
        reader.take(FIELD, 2)?;
    }
    Ok(now)
}

/// Numbers no client sends would put the player nowhere, so they make the whole input unreadable.
fn read_look(reader: &mut Reader<'_>) -> Result<(f32, f32), WireError> {
    let (yaw, pitch) = (reader.f32be("yaw")?, reader.f32be("pitch")?);
    if is_look(yaw, pitch) {
        Ok((yaw, pitch))
    } else {
        Err(WireError::Unexpected { field: "look" })
    }
}

fn read_camera(reader: &mut Reader<'_>) -> Result<[f32; 3], WireError> {
    let (x, y) = (reader.f32be("camera.x")?, reader.f32be("camera.y")?);
    let height = height_from_wire(reader.u16be("camera.z")?);
    if is_place(x) && is_place(y) {
        Ok([x, y, height])
    } else {
        Err(WireError::Unexpected { field: "camera" })
    }
}

fn read_velocity(reader: &mut Reader<'_>) -> Result<[f32; 3], WireError> {
    let mut velocity = [0.0; 3];
    for part in &mut velocity {
        let bits = reader.u16be("velocity")?;
        *part = half(bits).ok_or(WireError::Unexpected { field: "velocity" })?;
    }
    Ok(velocity)
}

/// An IEEE half as the client's `0x1408774e0` writes it, or `None` if it is not a number.
fn half(bits: u16) -> Option<f32> {
    let (exponent, mantissa) = (bits >> 10 & 0x1f, bits & 0x3ff);
    let size = match exponent {
        0 => f32::from(mantissa) / 16_777_216.0,
        0x1f => return None,
        _ => f32::from_bits((u32::from(exponent) + 112) << 23 | u32::from(mantissa) << 13),
    };
    Some(if bits >> 15 == 0 { size } else { -size })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame that tells nothing but, if any, a velocity.
    fn frame(velocity: Option<[u16; 3]>) -> Vec<u8> {
        // The bit before it is that of the target.
        let mask: u32 = velocity.map_or(0, |_| 1 << (Presence::FIRST + 1));
        let mut bytes = mask.to_le_bytes()[..3].to_vec();
        bytes.extend([0, 7, 0, 0, 0, 0, 0, 3, 0, 0, 0]);
        bytes.extend(velocity.into_iter().flatten().flat_map(u16::to_be_bytes));
        bytes
    }

    fn decoded(bytes: &[u8], previous: Previous) -> Result<Previous, WireError> {
        let mut reader = Reader::new(bytes);
        let now = read_frame(&mut reader, previous)?;
        reader.finish()?;
        Ok(now)
    }

    fn nothing() -> Previous {
        Previous {
            options: 0,
            has_target: false,
            frame: InputFrame {
                id: 0,
                actions: InputActions::of(&[]),
                yaw: 0.0,
                pitch: 0.0,
                camera: [0.0; 3],
                velocity: [0.0; 3],
            },
        }
    }

    #[test]
    fn a_velocity_is_three_halves_and_stays_until_another_comes() {
        let bits = |frame: Previous| frame.frame.velocity.map(f32::to_bits);
        let told = decoded(&frame(Some([0x4500, 0xbe00, 0x0001])), nothing()).expect("a frame");
        let expected = [5.0, -1.5, 1.0 / 16_777_216.0].map(f32::to_bits);
        assert_eq!(bits(told), expected);
        let older = decoded(&frame(None), told).expect("a frame");
        assert_eq!(bits(older), expected);
        let none = decoded(&frame(None), nothing()).expect("a frame");
        assert_eq!(bits(none), [0; 3]);
    }

    /// The members of a frame that tells where the camera is and looks.
    fn seen(view: [f32; 2], camera: [f32; 2]) -> Vec<u8> {
        let mask: u32 = 1 << 6 | 1 << 7;
        let mut bytes = mask.to_le_bytes()[..3].to_vec();
        bytes.extend([0, 7, 0, 0, 0, 0, 0]);
        bytes.extend(view.into_iter().chain(camera).flat_map(f32::to_be_bytes));
        bytes.extend([0x2b, 0xc1, 3, 0, 0, 0]);
        bytes
    }

    #[test]
    fn a_look_or_a_place_no_camera_has_is_refused() {
        // The furthest ones that were recorded, and the corners of the world.
        for (view, camera) in [
            ([3.1407, 0.4042], [9_352.57, 2_806.94]),
            ([-3.1407, -0.4042], [9_335.54, 2_782.5]),
            ([0.0, 1.5], [0.0, 14_336.0]),
            // While the world loads.
            ([0.0, 0.0], [0.0, 0.0]),
        ] {
            assert!(decoded(&seen(view, camera), nothing()).is_ok(), "{view:?}");
        }
        let (view, camera) = ([0.0; 2], [9_340.0, 2_790.0]);
        for wild in [
            3e38,
            -3e38,
            1e9,
            -7.0,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ] {
            for bytes in [
                seen([wild, view[1]], camera),
                seen([view[0], wild], camera),
                seen(view, [wild, camera[1]]),
                seen(view, [camera[0], wild]),
            ] {
                assert!(decoded(&bytes, nothing()).is_err(), "{wild}");
            }
        }
    }

    #[test]
    fn a_velocity_that_is_not_a_number_is_refused() {
        for bits in [0x7c00, 0xfc00, 0x7e00] {
            assert!(decoded(&frame(Some([0, bits, 0])), nothing()).is_err());
        }
    }
}
