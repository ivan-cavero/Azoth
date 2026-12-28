//! Read-only parser for the client's channel-1 action-list input stream.
//!
//! The wire id is `0x635` (`ActionListComponentServerFacet_ReceiveInputFromClient`).
//! The client container is the measured `[u32 BE crc32][u32 BE len][16-byte target]
//! [00 01][prefix-varint type][body]` form, where `crc32` is the zlib/IEEE CRC-32 of
//! everything after the eight-byte header and `len` is its exact byte count.
//!
//! Two body regions are named here because they were measured over real channel-1
//! payloads (`services/world/src/azoth_world/javelin/alc.py` and
//! `services/world/tests/test_alc.py`, 2026-10-14 and 2026-10-18 captures):
//!
//! * the movement block, located by the unique f32 BE marker `0.05` (`3d 4c cc cd`)
//!   anywhere in the body. It is not at a fixed offset because the body is
//!   variable-length (measured at body offsets 91 and 93 in two fixtures);
//!   after the marker come four f32 BE values: camera yaw at `+4`, camera pitch
//!   at `+8`, world x at `+12`, world y at `+16`, then the height as u16 BE at
//!   `+20` (`world_height`). The yaw is measured from +Y
//!   (forward is `(-sin(yaw), cos(yaw))`);
//! * the newest-first movement buffer anchored at `marker + 12`: the anchor or
//!   newest `(x, y)` pair followed by up to five samples at variable strides.
//!   Each further entry carries its `(x, y)` pair; yaw and pitch belong to the
//!   block head. The named block ends at `marker + 22`; bytes `+22..+28` are an
//!   unnamed variable trailer kept inside the `MOVEMENT_BLOCK_SIZE` cut bound.
//!
//! [`crate::input_frame`] reads the same body in full. The marker search stays for the
//! movement policy, which was measured with it. The body also stays as one [`Opaque`]
//! run with its Atlas id. A body with no marker is a valid idle or
//! pre-load form and yields `movement: None`; more than one marker, a cut block,
//! a non-finite value or an implausible coordinate is an error, never guessed.
//!
//! Evidence: the movement layout was first measured on the 2026-10-14/18 lab
//! captures (client code 1.400-era). The installed 1.460 build
//! (`30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`)
//! captured in `.azoth/logs/runs/run-20261203-python-raw/python-stream.jsonl`
//! pins the loaded 311-byte shape (body 283, marker 91, one anchor: 1,424 of
//! 2,069 channel-1 records) and moving 400-556-byte shapes with up to five
//! samples at measured strides 51..122 B (e.g. 488 B body 460 marker 112 strides
//! 81/80/80/80; 521 B body 493 marker 117 strides 88/87/87/87). Its trailer bytes
//! vary (`2bc1030000000101`, `2bd3030000000101`). Run F1b
//! (`.azoth/logs/runs/run-20261219-f1b-movement/`) measured 119/121-byte idle
//! records with bodies 91/93 and markers 63/65.

use crate::framing::{RECORD_TYPE_MARKER, Reader, WireError};
use crate::input_frame::{InputFrame, is_look, read_input_frames};
use crate::opaque::Opaque;
use crate::world_height::height_from_wire;

/// The client's channel-1 input message wire id (`ActionListComponentServerFacet_ReceiveInputFromClient`).
pub const ACTION_LIST_INPUT_WIRE_ID: u32 = 0x635;

/// Atlas id for the opaque remainder of the input body.
pub const ACTION_LIST_INPUT_BODY_ID: &str = "msg.action-list-receive-input-from-client.body";

/// Bytes of the client container header before the target and typed frame.
const CLIENT_CONTAINER_HEADER: usize = 8;

/// Bytes of the 16-byte actor target that follows the container header.
const TARGET_LEN: usize = 16;

/// Bytes of the shared two-u64 facet head at the start of every input body.
/// Measured on the 1.460 card and every lab payload; a shorter body cannot be one.
const INPUT_BODY_HEAD_LEN: usize = 16;

/// The four-byte f32 BE marker `0.05` that locates the movement block.
pub const MOVEMENT_MARKER: [u8; 4] = [0x3d, 0x4c, 0xcc, 0xcd];

/// Offset from the marker to the camera yaw f32 BE.
pub const MOVEMENT_YAW_OFFSET: usize = 4;

/// Offset from the marker to the camera pitch f32 BE.
pub const MOVEMENT_PITCH_OFFSET: usize = 8;

/// Offset from the marker to the newest world x f32 BE.
pub const MOVEMENT_X_OFFSET: usize = 12;

/// Offset from the marker to the newest world y f32 BE.
/// Measured over 197,810 samples: the block is marker, yaw, pitch, x, y.
pub const MOVEMENT_Y_OFFSET: usize = 16;

/// Offset from the marker to the height, u16 BE.
const MOVEMENT_HEIGHT_OFFSET: usize = 20;

/// Conservative 28-byte cut bound from the marker, matching `alc.py::MOVEMENT_BLOCK_SIZE`.
/// The named fields occupy `+4..+22` (yaw, pitch, x, y, height); `+22..+28` is
/// an unnamed variable trailer measured on 1.460 payloads (`030000000101`). It is
/// required present by the cut bound and neither named nor exposed.
pub const MOVEMENT_BLOCK_SIZE: usize = 28;

/// Minimum distance between consecutive buffer entries' x offsets.
const MOVEMENT_BUFFER_MIN_GAP: usize = 50;

/// Exclusive upper bound on the search window for the next entry.
/// Measured 1.460 strides span 51..122 bytes across the python-stream
/// payloads; 128 is the bounded window above every measured stride.
const MOVEMENT_BUFFER_MAX_WINDOW: usize = 128;

/// Largest planar step between consecutive buffer entries, in wire units.
pub const MOVEMENT_BUFFER_MAX_STEP: f32 = 20.0;

/// Measured capacity of the sliding movement buffer at 20 Hz.
pub const MOVEMENT_BUFFER_MAX_SAMPLES: usize = 5;

/// Smallest plausible wire coordinate; matches the measured validation window.
pub const POSITION_MIN: f32 = 0.0;

/// Largest plausible wire coordinate; matches the measured validation window.
pub const POSITION_MAX: f32 = 65_536.0;

/// Measured frame offset: `wire = accessor + MOVEMENT_FRAME_OFFSET`.
///
/// The server stays in the wire frame; the constant exists only to compare with
/// the client's own position accessor.
pub const MOVEMENT_FRAME_OFFSET: (f32, f32) = (-2.2002, 3.3777);

/// One measured `(x, y)` movement sample in wire frame, big-endian f32 on the wire.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputMovementSample {
    /// World x in the wire frame.
    pub x: f32,
    /// World y in the wire frame.
    pub y: f32,
}

impl InputMovementSample {
    /// Convert this wire-frame position to the client accessor frame.
    #[must_use]
    pub fn to_accessor_frame(self) -> (f32, f32) {
        (
            self.x - MOVEMENT_FRAME_OFFSET.0,
            self.y - MOVEMENT_FRAME_OFFSET.1,
        )
    }
}

/// The named movement block and its newest-first buffer.
#[derive(Debug, Clone, PartialEq)]
pub struct InputMovement {
    /// Body-relative byte offset of the `0.05` marker.
    pub marker_offset: usize,
    /// Camera yaw in radians at `marker + 4`, measured from +Y.
    pub yaw: f32,
    /// Camera pitch in radians at `marker + 8`, not used for planar movement.
    pub pitch: f32,
    /// Newest sample at `marker + 12`; also `buffer[0]`.
    pub newest: InputMovementSample,
    /// Height of the newest sample, at `marker + 20`. Like `x` and `y` it is the
    /// camera's position, not the player's.
    pub height: f32,
    /// Sliding buffer, newest first. Idle anchor form has one entry; moving up to five.
    pub buffer: Vec<InputMovementSample>,
}

/// One parsed channel-1 `0x635` input record.
#[derive(Debug, Clone, PartialEq)]
pub struct ActionListInput {
    /// The 16-byte actor target from the client container.
    pub target: [u8; 16],
    /// The input body after the container head, kept opaque with its Atlas id.
    pub body: Opaque,
    /// The measured movement block, or `None` for the idle/pre-load body with no marker.
    pub movement: Option<InputMovement>,
    /// What the client did in its last steps, newest first, or why it cannot be read.
    pub frames: Result<Vec<InputFrame>, WireError>,
}

/// Why a channel-1 payload is not a readable `0x635` input record.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum InputError {
    /// The payload is shorter than the eight-byte container header.
    TruncatedContainer {
        /// Bytes the container header needs.
        need: usize,
        /// Bytes present.
        have: usize,
    },
    /// The container length field does not equal the bytes after its header.
    LengthMismatch {
        /// Declared frame length.
        declared: u32,
        /// Actual bytes after the header.
        actual: usize,
    },
    /// The container CRC-32 does not match the frame.
    CrcMismatch {
        /// Declared CRC.
        declared: u32,
        /// Computed IEEE 802.3 reflected CRC-32.
        computed: u32,
    },
    /// A field inside the typed frame ran past the frame end.
    Frame(WireError),
    /// The typed marker was not the measured `00 01`.
    MarkerMismatch,
    /// The typed frame carried a wire id other than `0x635`.
    WrongWireId {
        /// Wire id found after the marker.
        wire_id: u64,
    },
    /// The body is shorter than the measured 16-byte shared head.
    BodyTooShort {
        /// Bytes in the body.
        len: usize,
    },
    /// The body carried more than one `0.05` marker.
    AmbiguousMovementMarker,
    /// The movement marker was present but the 28-byte cut bound did not fit.
    TruncatedMovementBlock {
        /// Body-relative marker offset.
        marker_offset: usize,
        /// Body length.
        body_len: usize,
    },
    /// A movement float was non-finite or outside its measured window.
    InvalidCoordinate {
        /// Which measured field failed.
        field: &'static str,
    },
}

impl std::fmt::Display for InputError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TruncatedContainer { need, have } => {
                write!(f, "input container needs {need} byte(s), {have} present")
            }
            Self::LengthMismatch { declared, actual } => {
                write!(
                    f,
                    "input container length {declared} != {actual} frame bytes"
                )
            }
            Self::CrcMismatch { declared, computed } => {
                write!(
                    f,
                    "input container crc {declared:#010x} != {computed:#010x}"
                )
            }
            Self::Frame(source) => write!(f, "input frame: {source}"),
            Self::MarkerMismatch => f.write_str("input typed marker is not 00 01"),
            Self::WrongWireId { wire_id } => {
                write!(f, "input wire id {wire_id:#x} is not 0x635")
            }
            Self::BodyTooShort { len } => {
                write!(
                    f,
                    "input body has {len} byte(s), needs {INPUT_BODY_HEAD_LEN}"
                )
            }
            Self::AmbiguousMovementMarker => {
                f.write_str("input body carries more than one 0.05 movement marker")
            }
            Self::TruncatedMovementBlock {
                marker_offset,
                body_len,
            } => write!(
                f,
                "movement block at {marker_offset} is cut in a {body_len}-byte body"
            ),
            Self::InvalidCoordinate { field } => {
                write!(f, "movement field {field} is not a plausible finite value")
            }
        }
    }
}

impl std::error::Error for InputError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Frame(source) => Some(source),
            _ => None,
        }
    }
}

impl From<WireError> for InputError {
    fn from(source: WireError) -> Self {
        Self::Frame(source)
    }
}

/// Parse one channel-1 payload as the client's `0x635` action-list input.
///
/// Validates the client container (length, CRC-32, 16-byte target, `00 01`
/// marker, prefix-varint type `0x635`) and extracts the marker-located movement
/// block and buffer when present. A body with no marker is an idle/pre-load
/// record and yields `Ok` with `movement: None`; malformed or ambiguous input
/// fails closed with an [`InputError`].
///
/// # Errors
/// Returns an [`InputError`] when the container is truncated or corrupt, the
/// wire id is not `0x635`, the body is shorter than the 16-byte shared head, or
/// the movement marker is duplicated, cut short or carries implausible values.
pub fn parse_action_list_input(payload: &[u8]) -> Result<ActionListInput, InputError> {
    if payload.len() < CLIENT_CONTAINER_HEADER {
        return Err(InputError::TruncatedContainer {
            need: CLIENT_CONTAINER_HEADER,
            have: payload.len(),
        });
    }
    let declared_crc = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
    let declared_len = u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]);
    let frame = &payload[CLIENT_CONTAINER_HEADER..];
    if declared_len as usize != frame.len() {
        return Err(InputError::LengthMismatch {
            declared: declared_len,
            actual: frame.len(),
        });
    }
    let computed = crc32_ieee(frame);
    if computed != declared_crc {
        return Err(InputError::CrcMismatch {
            declared: declared_crc,
            computed,
        });
    }

    let mut reader = Reader::new(frame);
    let raw_target = reader.take("target", TARGET_LEN)?;
    let mut target = [0u8; TARGET_LEN];
    target.copy_from_slice(raw_target);
    if reader.take("marker", RECORD_TYPE_MARKER.len())? != RECORD_TYPE_MARKER {
        return Err(InputError::MarkerMismatch);
    }
    let wire_id = reader.prefix_varint("wire_id")?;
    if wire_id != u64::from(ACTION_LIST_INPUT_WIRE_ID) {
        return Err(InputError::WrongWireId { wire_id });
    }
    let body_len = reader.remaining();
    let body_slice = reader.take("body", body_len)?;
    if body_slice.len() < INPUT_BODY_HEAD_LEN {
        return Err(InputError::BodyTooShort {
            len: body_slice.len(),
        });
    }
    let movement = parse_movement(body_slice)?;
    let frames = read_input_frames(body_slice);
    let body = Opaque::new(ACTION_LIST_INPUT_BODY_ID, body_slice.to_vec());
    Ok(ActionListInput {
        target,
        body,
        movement,
        frames,
    })
}

/// Read one big-endian f32 from an already-bounds-checked body offset.
fn read_f32_be(body: &[u8], offset: usize) -> Option<f32> {
    if offset.checked_add(4)? > body.len() {
        return None;
    }
    let bytes = [
        body[offset],
        body[offset + 1],
        body[offset + 2],
        body[offset + 3],
    ];
    Some(f32::from_be_bytes(bytes))
}

/// Read an `(x, y)` pair at `offset` if both values are in the measured window.
fn read_plausible_pair(body: &[u8], offset: usize) -> Option<InputMovementSample> {
    let x = read_f32_be(body, offset)?;
    let y = read_f32_be(body, offset + 4)?;
    (is_place(x) && is_place(y)).then_some(InputMovementSample { x, y })
}

/// The measured plausibility window for a wire coordinate. It holds the whole world, whose ground
/// ends at 14,336 m, and the origin, where the camera is while the world loads.
pub(crate) fn is_place(value: f32) -> bool {
    value.is_finite() && (POSITION_MIN..=POSITION_MAX).contains(&value)
}

/// Locate the unique marker and decode the block and its newest-first buffer.
///
/// Requires the `MOVEMENT_BLOCK_SIZE` 28-byte cut bound like `alc.py`, even
/// though only the named fields at `+4..+22` are exposed; a body cut at `marker+20..+27` therefore
/// fails closed as `TruncatedMovementBlock`.
fn parse_movement(body: &[u8]) -> Result<Option<InputMovement>, InputError> {
    let mut markers = body
        .windows(MOVEMENT_MARKER.len())
        .enumerate()
        .filter(|(_, window)| *window == MOVEMENT_MARKER);
    let Some((marker_offset, _)) = markers.next() else {
        return Ok(None);
    };
    if markers.next().is_some() {
        return Err(InputError::AmbiguousMovementMarker);
    }
    if marker_offset + MOVEMENT_BLOCK_SIZE > body.len() {
        return Err(InputError::TruncatedMovementBlock {
            marker_offset,
            body_len: body.len(),
        });
    }
    let yaw = read_f32_be(body, marker_offset + MOVEMENT_YAW_OFFSET)
        .filter(|&yaw| is_look(yaw, 0.0))
        .ok_or(InputError::InvalidCoordinate { field: "yaw" })?;
    let pitch = read_f32_be(body, marker_offset + MOVEMENT_PITCH_OFFSET)
        .filter(|&pitch| is_look(0.0, pitch))
        .ok_or(InputError::InvalidCoordinate { field: "pitch" })?;
    let newest = read_plausible_pair(body, marker_offset + MOVEMENT_X_OFFSET)
        .ok_or(InputError::InvalidCoordinate { field: "x/y" })?;

    let height = height_from_wire(u16::from_be_bytes([
        body[marker_offset + MOVEMENT_HEIGHT_OFFSET],
        body[marker_offset + MOVEMENT_HEIGHT_OFFSET + 1],
    ]));

    let mut buffer = Vec::with_capacity(MOVEMENT_BUFFER_MAX_SAMPLES);
    buffer.push(newest);
    let mut cursor = marker_offset + MOVEMENT_X_OFFSET;
    while buffer.len() < MOVEMENT_BUFFER_MAX_SAMPLES {
        let previous = buffer
            .last()
            .copied()
            .ok_or(InputError::InvalidCoordinate { field: "buffer" })?;
        let Some(found) = find_next_sample(body, cursor, previous) else {
            break;
        };
        cursor = found.offset;
        buffer.push(found.sample);
    }

    Ok(Some(InputMovement {
        marker_offset,
        yaw,
        pitch,
        newest,
        height,
        buffer,
    }))
}

/// Result of scanning for the next buffer pair after the current cursor.
struct FoundSample {
    offset: usize,
    sample: InputMovementSample,
}

/// Find the first plausible consecutive `(x, y)` pair in the measured window.
///
/// Equal pairs are accepted: the 1.460 loaded buffer repeats the same anchor
/// pair in consecutive frames at 51..53-byte strides while the player stands
/// still. Those are real buffer entries; motion classification is separate.
fn find_next_sample(
    body: &[u8],
    cursor: usize,
    previous: InputMovementSample,
) -> Option<FoundSample> {
    if body.len() < 8 {
        return None;
    }
    let start = cursor.checked_add(MOVEMENT_BUFFER_MIN_GAP)?;
    let end = cursor
        .checked_add(MOVEMENT_BUFFER_MAX_WINDOW)?
        .min(body.len() - 7);
    for offset in start..end {
        let Some(sample) = read_plausible_pair(body, offset) else {
            continue;
        };
        let dx = sample.x - previous.x;
        let dy = sample.y - previous.y;
        if dx * dx + dy * dy <= MOVEMENT_BUFFER_MAX_STEP * MOVEMENT_BUFFER_MAX_STEP {
            return Some(FoundSample { offset, sample });
        }
    }
    None
}

/// IEEE 802.3 reflected CRC-32, the `zlib.crc32` the client container carries.
fn crc32_ieee(bytes: &[u8]) -> u32 {
    const POLYNOMIAL: u32 = 0xEDB8_8320;
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let lsb = crc & 1;
            crc = (crc >> 1) ^ (POLYNOMIAL & lsb.wrapping_neg());
        }
    }
    !crc
}
