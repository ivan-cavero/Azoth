//! The pose members of the ALC replicated state: which animation plays, since
//! when, and which way the body and the head point.
//!
//! See `codec.alc-replicated-state`. Header names use build
//! 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033.

use crate::framing::{Reader, WireError, Writer};

/// A unit quaternion in up to four bytes (reader `0x14087aa70`).
///
/// The flag byte says which component is left out because the other three give
/// it, its sign, and which components are zero. The rest take one byte each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PackedQuaternion {
    flags: u8,
    bytes: [u8; 3],
}

impl PackedQuaternion {
    const OMITTED_NEGATIVE: u8 = 1;
    const FIRST_ZERO: u8 = 1 << 1;
    const ZERO_MASK: u8 = 0b0001_1110;
    const OMITTED_SHIFT: u8 = 5;
    /// Sent components lie in `-LIMIT..=LIMIT`: a larger one would be the omitted one.
    const LIMIT: f32 = core::f32::consts::FRAC_1_SQRT_2;
    const STEPS: f32 = 255.0;

    /// The rotation of a body that stands upright and faces `yaw` radians from +Y.
    #[must_use]
    pub fn from_yaw(yaw: f32) -> Self {
        let half = yaw / 2.0;
        Self::pack([0.0, 0.0, half.sin(), half.cos()])
    }

    /// A direction, as `lookDir` carries it: the vector with a zero fourth component.
    #[must_use]
    pub fn from_direction([x, y, z]: [f32; 3]) -> Self {
        Self::pack([x, y, z, 0.0])
    }

    /// Pack `[x, y, z, w]`, which must have length 1.
    fn pack(components: [f32; 4]) -> Self {
        let mut omitted = 0_u8;
        let mut largest = 0.0_f32;
        for (index, component) in (0_u8..).zip(components) {
            if component.abs() > largest {
                omitted = index;
                largest = component.abs();
            }
        }
        let mut flags = omitted << Self::OMITTED_SHIFT;
        let mut bytes = [0; 3];
        let mut next = bytes.iter_mut();
        for (index, component) in (0_u8..).zip(components) {
            if index == omitted {
                if component < 0.0 {
                    flags |= Self::OMITTED_NEGATIVE;
                }
            } else if component == 0.0 {
                flags |= Self::FIRST_ZERO << index;
            } else if let Some(byte) = next.next() {
                let steps = (component + Self::LIMIT) / (2.0 * Self::LIMIT) * Self::STEPS;
                *byte = steps.round() as u8;
            }
        }
        Self { flags, bytes }
    }

    /// The `[x, y, z, w]` the client reads from these bytes.
    #[must_use]
    pub fn components(self) -> [f32; 4] {
        let omitted = usize::from(self.flags >> Self::OMITTED_SHIFT & 3);
        let mut out = [0.0; 4];
        let mut bytes = self.bytes.into_iter();
        for (index, component) in out.iter_mut().enumerate() {
            if index != omitted
                && self.flags & Self::FIRST_ZERO << index == 0
                && let Some(byte) = bytes.next()
            {
                *component = f32::from(byte) / Self::STEPS * 2.0 * Self::LIMIT - Self::LIMIT;
            }
        }
        let rest: f32 = out.iter().map(|component| component * component).sum();
        let size = (1.0 - rest).max(0.0).sqrt();
        out[omitted] = if self.flags & Self::OMITTED_NEGATIVE == 0 {
            size
        } else {
            -size
        };
        out
    }

    /// How many component bytes follow the flag byte.
    const fn sent(flags: u8) -> usize {
        3_usize.saturating_sub((flags & Self::ZERO_MASK).count_ones() as usize)
    }

    pub(crate) fn read_from(
        reader: &mut Reader<'_>,
        field: &'static str,
    ) -> Result<Self, WireError> {
        let flags = reader.u8(field)?;
        let mut bytes = [0; 3];
        for byte in &mut bytes[..Self::sent(flags)] {
            *byte = reader.u8(field)?;
        }
        Ok(Self { flags, bytes })
    }

    pub(crate) fn write_to(self, writer: &mut Writer<'_>) {
        writer.u8(self.flags);
        for &byte in &self.bytes[..Self::sent(self.flags)] {
            writer.u8(byte);
        }
    }
}

/// How long a sequence has played, in seconds: a half float plus a fine part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SequenceTime {
    rel: u8,
    /// IEEE half float (reader `0x14087b030`).
    abs: u16,
}

impl SequenceTime {
    /// The `rel` byte that adds nothing.
    const REL_ZERO: f32 = 127.0;
    /// Inferred from two captured states 0.25 s apart; the client's constant was not read.
    const REL_STEPS_PER_SECOND: f32 = 64.0;
    const HALF_MAX: f32 = 65504.0;

    /// The closest time the wire can carry. Less than zero counts as zero.
    #[must_use]
    pub fn from_seconds(seconds: f32) -> Self {
        let seconds = seconds.clamp(0.0, Self::HALF_MAX);
        let abs = half_from_f32(seconds);
        let rel = Self::REL_ZERO + (seconds - half_to_f32(abs)) * Self::REL_STEPS_PER_SECOND;
        Self {
            rel: rel.round() as u8,
            abs,
        }
    }

    /// The time in seconds.
    #[must_use]
    pub fn seconds(self) -> f32 {
        half_to_f32(self.abs) + (f32::from(self.rel) - Self::REL_ZERO) / Self::REL_STEPS_PER_SECOND
    }

    pub(crate) fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            rel: reader.u8("slayerSeqTimeRel")?,
            abs: reader.u16be("slayerSeqTimeAbs")?,
        })
    }

    pub(crate) fn write_to(self, writer: &mut Writer<'_>) {
        writer.u8(self.rel);
        writer.u16be(self.abs);
    }
}

/// What one layer of the player's slayer script does.
///
/// The ids are the positions in the client's `player` script. The wire carries
/// them plus one, and zero for none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlayerLayer {
    /// `slayerStateId`.
    pub state: Option<u16>,
    /// `slayerStateIdStarted`: the number of the ALC state in which `state` began.
    pub started: u16,
    /// `slayerSequenceId`.
    pub sequence: Option<u16>,
}

impl SlayerLayer {
    pub(crate) fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            state: read_id(reader, "slayerStateId")?,
            started: reader.u16be("slayerStateIdStarted")?,
            sequence: read_id(reader, "slayerSequenceId")?,
        })
    }

    pub(crate) fn write_to(self, writer: &mut Writer<'_>) -> Result<(), WireError> {
        write_id(writer, self.state)?;
        writer.u16be(self.started);
        write_id(writer, self.sequence)
    }
}

fn read_id(reader: &mut Reader<'_>, field: &'static str) -> Result<Option<u16>, WireError> {
    match reader.prefix_varint(field)?.checked_sub(1) {
        None => Ok(None),
        Some(id) => u16::try_from(id)
            .map(Some)
            .map_err(|_| WireError::OutOfRange {
                field,
                max: u64::from(u16::MAX) + 1,
                value: id + 1,
            }),
    }
}

fn write_id(writer: &mut Writer<'_>, id: Option<u16>) -> Result<(), WireError> {
    writer.prefix_varint(id.map_or(0, |id| u64::from(id) + 1))
}

/// The closest half float to a value in `0.0..=65504.0`.
fn half_from_f32(value: f32) -> u16 {
    const SMALLEST_NORMAL: f32 = 1.0 / 16384.0;
    if value < SMALLEST_NORMAL {
        return (value * 16_777_216.0).round() as u16;
    }
    // Rounding up a full mantissa carries into the exponent, which is the right value.
    let rebased = value.to_bits() - ((127 - 15) << 23);
    ((rebased + (1 << 12)) >> 13) as u16
}

/// The value of a finite half float.
fn half_to_f32(half: u16) -> f32 {
    let sign = if half & 0x8000 == 0 { 1.0 } else { -1.0 };
    let exponent = i32::from(half >> 10 & 0x1f);
    let mantissa = f32::from(half & 0x3ff);
    if exponent == 0 {
        sign * mantissa / 16_777_216.0
    } else {
        sign * (1024.0 + mantissa) * 2.0_f32.powi(exponent - 25)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quaternion(bytes: &[u8]) -> PackedQuaternion {
        let mut reader = Reader::new(bytes);
        let value = PackedQuaternion::read_from(&mut reader, "test").expect("quaternion");
        assert!(reader.is_empty());
        value
    }

    #[test]
    fn captured_body_and_look_point_the_same_way() {
        // `0x84_T0x8_R.bin`: a player who walks where the camera looks.
        let [_, _, z, w] = quaternion(&[0x67, 0xab]).components();
        let yaw = 2.0 * z.atan2(w);
        let [x, y, _, w] = quaternion(&[0x30, 0xd3, 0x5f]).components();
        assert!(w.abs() < f32::EPSILON);
        assert!((-yaw.sin() - x / x.hypot(y)).abs() < 0.02, "yaw {yaw}");
        assert!((yaw.cos() - y / x.hypot(y)).abs() < 0.02, "yaw {yaw}");
    }

    #[test]
    fn every_heading_survives_the_wire() {
        for degrees in -360_i16..=360 {
            let yaw = f32::from(degrees).to_radians();
            let [x, y, z, w] = PackedQuaternion::from_yaw(yaw).components();
            assert!(x.abs() < f32::EPSILON && y.abs() < f32::EPSILON);
            let error = (2.0 * z.atan2(w) - yaw).sin().abs();
            assert!(error < 0.01, "{degrees} degrees: error {error}");
        }
    }

    #[test]
    fn a_direction_survives_the_wire() {
        let direction = [-0.6, 0.768, -0.224];
        let [x, y, z, w] = PackedQuaternion::from_direction(direction).components();
        assert!(w.abs() < f32::EPSILON);
        for (got, want) in [x, y, z].into_iter().zip(direction) {
            assert!((got - want).abs() < 0.01, "{got} {want}");
        }
    }

    #[test]
    fn captured_sequence_times_are_a_quarter_second_apart() {
        // `0x8a_T0x8_R.bin` and `0xac_T0x8_R.bin`, five states later.
        let [first, second] = [162, 178].map(|rel| SequenceTime { rel, abs: 0x5afa });
        assert!((first.seconds() - 223.8).abs() < 0.03);
        assert!((second.seconds() - first.seconds() - 0.25).abs() < 0.01);
    }

    #[test]
    fn the_wire_carries_a_sequence_id_plus_one_and_zero_for_none() {
        let mut encoded = Vec::new();
        write_id(&mut Writer::new(&mut encoded), Some(4844)).expect("id writes");
        let mut plus_one = Vec::new();
        Writer::new(&mut plus_one)
            .prefix_varint(4845)
            .expect("varint writes");
        assert_eq!(encoded, plus_one, "the wire value is the id plus one");
        let mut none = Vec::new();
        write_id(&mut Writer::new(&mut none), None).expect("none writes");
        assert_eq!(none, [0], "zero means no sequence");
    }

    #[test]
    fn sequence_times_survive_the_wire() {
        for seconds in [0.0, 0.00001, 0.02, 0.35, 1.0, 1.35, 15.999, 223.8, 4000.3] {
            let got = SequenceTime::from_seconds(seconds).seconds();
            assert!((got - seconds).abs() <= 1.0 / 64.0, "{seconds}: {got}");
        }
        assert_eq!(half_from_f32(1.0), 0x3c00);
        assert_eq!(half_from_f32(65504.0), 0x7bff);
        assert!(SequenceTime::from_seconds(-1.0).seconds().abs() < f32::EPSILON);
    }
}
