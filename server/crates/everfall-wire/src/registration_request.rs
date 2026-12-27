//! The client's `RegistrationRequestV3Msg` (wire `0x13`): who is registering.
//!
//! The request is about 2.7 KB and arrives as a chunked record; the identity this
//! server needs sits in the FIRST record's payload. Its layout, measured on the
//! 1.400 corpus retry body (session `17148200-…`) and on the live 1.460 request
//! (`.azoth/logs/world-python-arm.log`, 2026-11-09, client SHA-256 `30fe6461…`),
//! the two agreeing byte for byte in shape:
//!
//! ```text
//! prelude          32 bytes; payload offset 24 holds the typed marker 00 01 13
//! build tags       6 x [tag:u32 BE][len:u8][text]  tags {0..5}, any order
//!                  (0 "[RETAIL]", 1 "Javelin", 2 "1", 3 "460", 4 "6033", 5 "6024067")
//! separator        1 byte
//! client_signature [len:u8][text]  "sig:<session uuid>"
//! client_endpoint  [len:u8][text]  "127.0.0.1:9000"
//! world_id         [len:u8][text]  a UUID
//! character_id     [len:u8][text]  a UUID
//! ```
//!
//! Everything after `character_id`, and the request's later chunks, is not
//! modelled: the server does not read it. The session uuid is the
//! `client_signature` without its `sig:` prefix; the reference
//! (`services/world/src/azoth_world/javelin/v3.py::parse_v3_request_retry`)
//! records that all 883 captured 1.400 retry bodies carry it there.

use std::fmt;

use crate::framing::{RECORD_TYPE_MARKER, Reader, WireError};
use crate::opaque::Opaque;

/// The registration request's wire id.
pub const REGISTRATION_REQUEST_WIRE_ID: u8 = 0x13;

/// Width of the prelude before the first build tag.
const PRELUDE_LEN: usize = 32;

/// Where the typed marker `00 01 13` sits inside the prelude.
const MARKER_OFFSET: usize = 24;

/// How many tagged build strings follow the prelude.
const BUILD_TAG_COUNT: usize = 6;

/// The prefix of `client_signature` in front of the session uuid.
const SIGNATURE_PREFIX: &str = "sig:";

/// One tagged build string: the client's own build identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildTag {
    /// The tag, `0..=5`.
    pub tag: u32,
    /// The text the client sent under it.
    pub text: String,
}

/// The identity part of the client's registration request.
#[derive(Clone, PartialEq, Eq)]
pub struct RegistrationRequest {
    /// The 32 bytes before the build tags. Unnamed apart from the typed marker.
    pub prelude: Opaque,
    /// The six tagged build strings, in wire order.
    pub build_tags: Vec<BuildTag>,
    /// `sig:<session uuid>`.
    pub client_signature: String,
    /// The endpoint the client believes it is talking to.
    pub client_endpoint: String,
    /// The world the client asks to enter.
    pub world_id: String,
    /// The character the client plays.
    pub character_id: String,
}

impl fmt::Debug for RegistrationRequest {
    /// The signature (session UUID) is redacted so debug output never carries it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RegistrationRequest")
            .field("prelude", &self.prelude)
            .field("build_tags", &self.build_tags)
            .field("client_signature", &"<redacted>")
            .field("client_endpoint", &self.client_endpoint)
            .field("world_id", &self.world_id)
            .field("character_id", &self.character_id)
            .finish()
    }
}

impl RegistrationRequest {
    /// Decode the identity prefix of the request's first record payload.
    ///
    /// # Errors
    /// Returns [`WireError`] when the payload is short, the typed marker is not
    /// where it was measured, the build tags are not exactly `{0..5}`, or a
    /// string is not UTF-8.
    pub fn decode(payload: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(payload);
        let prelude = reader.take("prelude", PRELUDE_LEN)?;
        let marker = [
            RECORD_TYPE_MARKER[0],
            RECORD_TYPE_MARKER[1],
            REGISTRATION_REQUEST_WIRE_ID,
        ];
        if prelude[MARKER_OFFSET..MARKER_OFFSET + marker.len()] != marker {
            return Err(WireError::Unexpected {
                field: "prelude.marker",
            });
        }
        let mut build_tags = Vec::with_capacity(BUILD_TAG_COUNT);
        let mut seen = 0_u8;
        for _ in 0..BUILD_TAG_COUNT {
            let tag = reader.u32be("build_tag.tag")?;
            let bit = u8::try_from(tag)
                .ok()
                .filter(|tag| usize::from(*tag) < BUILD_TAG_COUNT)
                .ok_or(WireError::OutOfRange {
                    field: "build_tag.tag",
                    max: BUILD_TAG_COUNT as u64 - 1,
                    value: u64::from(tag),
                })?;
            seen |= 1 << bit;
            let text = short_string(&mut reader, "build_tag.text")?;
            build_tags.push(BuildTag { tag, text });
        }
        if seen != (1 << BUILD_TAG_COUNT) - 1 {
            return Err(WireError::Unexpected {
                field: "build_tag.set",
            });
        }
        reader.u8("separator")?;
        Ok(Self {
            prelude: Opaque::new(
                "flow.world-entry.registration-request.prelude",
                prelude.to_vec(),
            ),
            build_tags,
            client_signature: short_string(&mut reader, "client_signature")?,
            client_endpoint: short_string(&mut reader, "client_endpoint")?,
            world_id: short_string(&mut reader, "world_id")?,
            character_id: short_string(&mut reader, "character_id")?,
        })
    }

    /// The session uuid the client signed its request with, when it has the
    /// canonical 36-character `8-4-4-4-12` lower-case hex form.
    #[must_use]
    pub fn session_uuid(&self) -> Option<&str> {
        let uuid = self.client_signature.strip_prefix(SIGNATURE_PREFIX)?;
        is_uuid(uuid).then_some(uuid)
    }

    /// The session uuid as the 32 ASCII hex characters the registration response
    /// echoes (the uuid with its dashes removed).
    #[must_use]
    pub fn session_token(&self) -> Option<[u8; 32]> {
        let mut token = [0_u8; 32];
        let hex = self.session_uuid()?.bytes().filter(|byte| *byte != b'-');
        for (slot, byte) in token.iter_mut().zip(hex) {
            *slot = byte;
        }
        Some(token)
    }

    /// The session UUID as 16 RFC/network-order bytes.
    #[must_use]
    pub fn session_uuid_bytes(&self) -> Option<[u8; 16]> {
        uuid_bytes(self.session_uuid()?)
    }

    /// The character UUID as 16 RFC/network-order bytes, when the field is a
    /// canonical dashed lower-case UUID.
    #[must_use]
    pub fn character_uuid(&self) -> Option<[u8; 16]> {
        uuid_bytes(&self.character_id)
    }

    /// The world UUID as 16 RFC/network-order bytes, when the field is a
    /// canonical dashed lower-case UUID.
    #[must_use]
    pub fn world_uuid(&self) -> Option<[u8; 16]> {
        uuid_bytes(&self.world_id)
    }
}

/// A `[len:u8][text]` string, the form every string in this request uses.
fn short_string(reader: &mut Reader<'_>, field: &'static str) -> Result<String, WireError> {
    let len = reader.u8(field)?;
    let raw = reader.take(field, usize::from(len))?;
    core::str::from_utf8(raw)
        .map(str::to_owned)
        .map_err(|_| WireError::InvalidUtf8 { field })
}

/// One lower-case hex digit.
fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

/// True for a lower-case `8-4-4-4-12` hex UUID.
fn is_uuid(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 36
        && bytes.iter().enumerate().all(|(index, byte)| match index {
            8 | 13 | 18 | 23 => *byte == b'-',
            _ => byte.is_ascii_digit() || (b'a'..=b'f').contains(byte),
        })
}

fn uuid_bytes(text: &str) -> Option<[u8; 16]> {
    if !is_uuid(text) {
        return None;
    }
    let mut bytes = [0_u8; 16];
    let mut slot = 0;
    let mut high: Option<u8> = None;
    for byte in text.bytes() {
        if byte == b'-' {
            continue;
        }
        let nibble = hex_nibble(byte)?;
        if let Some(high_nibble) = high.take() {
            bytes[slot] = (high_nibble << 4) | nibble;
            slot += 1;
        } else {
            high = Some(nibble);
        }
    }
    (slot == bytes.len()).then_some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload(signature: &str) -> Vec<u8> {
        let mut out = vec![0_u8; PRELUDE_LEN];
        out[MARKER_OFFSET..MARKER_OFFSET + 3].copy_from_slice(&[0x00, 0x01, 0x13]);
        for (tag, text) in [
            (4_u32, "6033"),
            (3, "460"),
            (2, "1"),
            (1, "Javelin"),
            (5, "6024067"),
            (0, "[RETAIL]"),
        ] {
            out.extend_from_slice(&tag.to_be_bytes());
            out.push(text.len() as u8);
            out.extend_from_slice(text.as_bytes());
        }
        out.push(0);
        for text in [
            signature,
            "127.0.0.1:9000",
            "00000000-0000-4000-8000-000000000004",
            "11111111-1111-1111-1111-111111111111",
        ] {
            out.push(text.len() as u8);
            out.extend_from_slice(text.as_bytes());
        }
        out.extend_from_slice(b"rest of the request is not read");
        out
    }

    #[test]
    fn session_character_and_world_uuids_are_kept_as_bytes() {
        let request =
            RegistrationRequest::decode(&payload("sig:14ebb013-eba6-473e-88e4-85f6d45a63d0"))
                .expect("the measured layout decodes");
        assert_eq!(
            request.session_uuid_bytes(),
            Some([
                0x14, 0xeb, 0xb0, 0x13, 0xeb, 0xa6, 0x47, 0x3e, 0x88, 0xe4, 0x85, 0xf6, 0xd4, 0x5a,
                0x63, 0xd0,
            ])
        );
        assert_eq!(
            request.character_uuid(),
            Some([
                0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x11,
                0x11, 0x11,
            ])
        );
        assert_eq!(
            request.world_uuid(),
            Some([
                0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x40, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00,
                0x00, 0x04,
            ])
        );
    }

    #[test]
    fn the_session_token_is_the_signed_uuid_without_dashes() {
        let request =
            RegistrationRequest::decode(&payload("sig:14ebb013-eba6-473e-88e4-85f6d45a63d0"))
                .expect("the measured layout decodes");
        assert_eq!(
            request.session_uuid(),
            Some("14ebb013-eba6-473e-88e4-85f6d45a63d0")
        );
        assert_eq!(
            &request.session_token().expect("token"),
            b"14ebb013eba6473e88e485f6d45a63d0"
        );
        assert_eq!(request.world_id, "00000000-0000-4000-8000-000000000004");
        assert_eq!(request.character_uuid(), Some([0x11; 16]));
    }

    #[test]
    fn a_signature_that_is_not_a_uuid_gives_no_token() {
        let request = RegistrationRequest::decode(&payload("sig:not-a-uuid")).expect("decodes");
        assert_eq!(request.session_token(), None);
    }

    #[test]
    fn debug_redacts_the_signature() {
        let request =
            RegistrationRequest::decode(&payload("sig:14ebb013-eba6-473e-88e4-85f6d45a63d0"))
                .expect("decodes");
        let shown = format!("{request:?}");
        assert!(shown.contains("<redacted>"));
        assert!(!shown.contains("14ebb013"));
        assert!(!shown.contains("sig:"));
    }

    #[test]
    fn a_missing_build_tag_is_refused() {
        let mut bytes = payload("sig:14ebb013-eba6-473e-88e4-85f6d45a63d0");
        bytes[PRELUDE_LEN + 3] = 3; // tag 4 becomes a second tag 3
        assert!(RegistrationRequest::decode(&bytes).is_err());
    }
}
