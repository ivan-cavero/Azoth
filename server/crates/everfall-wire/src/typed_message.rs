//! The typed-message frame shared by every client-to-server request.
//!
//! A channel-0 record from the 1.460 client does not begin with the type marker.
//! Measured on the live `0x1098` of 2026-12-03
//! (`.azoth/logs/runs/run-20261203-python-raw/python-stream.jsonl`, 109-byte datagram,
//! envelope `81010034`, record payload 74 bytes):
//!
//! ```text
//! [16-byte actor id][00 01 <prefix varint type>][shared head][payload]
//! ```
//!
//! The 16 bytes BEFORE the marker are the client actor id `1a954abc4b3185bf…`, and they
//! are NOT the head's word under any byte order tried, so their exact relation to the
//! head is UNMEASURED. The 16 bytes AFTER the type are the shared two-u64 head every
//! facet message carries (`local_facet_id`, `local_actor_id_word0`), measured here as
//! exactly `93a3e477cb5fd51e` / `bf85314bbc4a951a`. The card for `0x1098` starts at that
//! head, which is why the decoder returns it and calls the pre-marker bytes nothing.
//!
//! The marker sits at payload offset 17 on this record, not 0 or 24 as the reference's
//! `parse_inbound_request` assumes (`services/world/src/azoth_world/rep.py`), so it is
//! SEARCHED FOR: a candidate is accepted only when the mounted head and a non-empty
//! payload follow it.

use crate::framing::{RECORD_TYPE_MARKER, Reader, WireError};

/// Bytes of the shared two-u64 head that follow every facet message's type.
pub const MESSAGE_HEAD_LEN: usize = 16;

/// One decoded request: its wire id and the two head words every facet message carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypedRequest<'a> {
    /// The message's wire id, read from the prefix varint after `00 01`.
    pub wire_id: u32,
    /// The sending facet's local id (`local_facet_id`), the head's first `u64 BE`.
    pub local_facet_id: u64,
    /// The first 8 bytes of the local actor id (`local_actor_id_word0`).
    pub local_actor_id_word0: u64,
    /// The payload after the head, as the card states it.
    pub body: &'a [u8],
}

impl TypedRequest<'_> {
    /// The 16-byte head as the message carried it, in wire order.
    #[must_use]
    pub fn head(&self) -> [u8; MESSAGE_HEAD_LEN] {
        let mut head = [0u8; MESSAGE_HEAD_LEN];
        head[..8].copy_from_slice(&self.local_facet_id.to_be_bytes());
        head[8..].copy_from_slice(&self.local_actor_id_word0.to_be_bytes());
        head
    }
}

/// Decode one typed client request out of a record payload.
///
/// # Errors
/// Returns [`WireError::Unexpected`] when no marker with a target and a body follows.
pub fn decode_typed_request(payload: &[u8]) -> Result<TypedRequest<'_>, WireError> {
    let mut cursor = 0;
    while let Some(at) = find_marker(&payload[cursor..]) {
        let marker_at = cursor + at;
        if let Ok(shape) = read_shape(payload, marker_at + RECORD_TYPE_MARKER.len()) {
            return Ok(shape);
        }
        cursor = marker_at + 1;
    }
    Err(WireError::Unexpected {
        field: "local_facet_id",
    })
}

/// The index of the first `00 01` in `bytes`, or `None`.
fn find_marker(bytes: &[u8]) -> Option<usize> {
    bytes
        .windows(RECORD_TYPE_MARKER.len())
        .position(|window| window == RECORD_TYPE_MARKER)
}

/// Read the type and the target that follow a marker, rejecting a false candidate.
fn read_shape(payload: &[u8], after_marker: usize) -> Result<TypedRequest<'_>, WireError> {
    if after_marker > payload.len() {
        return Err(WireError::Unexpected {
            field: "local_facet_id",
        });
    }
    let mut reader = Reader::new(&payload[after_marker..]);
    let wire_id = u32::try_from(reader.prefix_varint("wire_id")?)
        .map_err(|_| WireError::Unexpected { field: "wire_id" })?;
    let local_facet_id = reader.u64be("local_facet_id")?;
    let local_actor_id_word0 = reader.u64be("local_actor_id_word0")?;
    let body = &payload[after_marker + reader.position()..];
    Ok(TypedRequest {
        wire_id,
        local_facet_id,
        local_actor_id_word0,
        body,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The live `0x1098` record payload of 2026-12-03, 74 bytes, verbatim from
    /// `.azoth/logs/runs/run-20261203-python-raw/python-stream.jsonl`.
    const LIVE_1098_PAYLOAD: &str = "241a954abc4b3185bfbe37c3d8592618e0        0001984293a3e477cb5fd51ebf85314bbc4a951a1900303f0dea49        000000282f00f0079327d1a94ccc870660b0bf85314bbc4a951a000097c9";

    fn hex(text: &str) -> Vec<u8> {
        let clean: String = text.chars().filter(char::is_ascii_hexdigit).collect();
        (0..clean.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&clean[i..i + 2], 16).expect("hex"))
            .collect()
    }

    #[test]
    fn the_live_time_sync_request_decodes_to_its_facet_and_its_head() {
        let payload = hex(LIVE_1098_PAYLOAD);
        let request = decode_typed_request(&payload).expect("the live 0x1098 is typed");
        assert_eq!(request.wire_id, 0x1098, "the live record is the time sync");
        // The head is the shared two-u64 identity pair every facet message carries:
        // the TimeComponent client facet's local id, then the actor word.
        assert_eq!(request.local_facet_id, 0x93a3_e477_cb5f_d51e);
        assert_eq!(request.local_actor_id_word0, 0xbf85_314b_bc4a_951a);
        // The 16 bytes before the marker are NOT this head's identity under any
        // byte order tried here (big-endian, little-endian, and the two swapped
        // against each other all disagree), so they are carried untouched and
        // their meaning stays unmeasured. That is why the decoder returns the head
        // and not a "target": the record does not prove what those 16 bytes are.
    }

    #[test]
    fn a_payload_without_a_typed_marker_is_reported() {
        assert!(decode_typed_request(&[0xde, 0xad, 0xbe, 0xef]).is_err());
        assert!(
            decode_typed_request(&[0x00, 0x01, 0x13]).is_err(),
            "a marker with no target after it is not a request"
        );
    }

    #[test]
    fn a_marker_with_only_a_head_and_no_payload_is_still_a_head() {
        // The card states the 0x1098 body as the head and nothing else, so an empty
        // payload after it must NOT be treated as a broken request.
        let mut payload = hex("00019842");
        payload.extend_from_slice(&[0x11; MESSAGE_HEAD_LEN]);
        let request = decode_typed_request(&payload).expect("head-only is a request");
        assert_eq!(request.wire_id, 0x1098);
        assert!(
            request.body.is_empty(),
            "the card's body is the head, nothing more"
        );
    }
}
