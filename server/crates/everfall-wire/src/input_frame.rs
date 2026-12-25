//! The input frames inside the body of `0x635`: what one client did in each of its
//! last simulation steps.
//!
//! The encoder is `0x142a26320` / `0x142a26340` in build
//! 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033. The body holds a
//! head and then up to five frames, newest first. Each frame carries only what differs
//! from the one before it in the message, and the first one what differs from zero.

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

#[expect(
    clippy::too_many_lines,
    reason = "one frame is one flat list of members, read in wire order"
)]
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
        now.frame.yaw = finite(reader, "yaw")?;
        now.frame.pitch = finite(reader, "pitch")?;
    }
    if has(7) {
        let (x, y) = (finite(reader, "camera.x")?, finite(reader, "camera.y")?);
        now.frame.camera = [x, y, height_from_wire(reader.u16be("camera.z")?)];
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
    for _ in 0..3 {
        // Lists of hits. No capture carries one, so their entries stay unread.
        if reader.prefix_varint64(FIELD)? != 0 {
            return Err(WireError::Unexpected {
                field: "input_frame.hits",
            });
        }
    }
    if option(15) && presence.take() {
        reader.take(FIELD, POSITION)?;
    }
    if presence.take() {
        reader.take(FIELD, 6)?;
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

fn finite(reader: &mut Reader<'_>, field: &'static str) -> Result<f32, WireError> {
    let value = reader.f32be(field)?;
    if value.is_finite() {
        Ok(value)
    } else {
        Err(WireError::Unexpected { field })
    }
}
