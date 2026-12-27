//! Recognising the V3 registration request and building its `0x3` answer.

use everfall_wire::generated::FlowWorldEntryRungRegistration;
use everfall_wire::{
    MessageRecord, Opaque, RECORD_TYPE_MARKER, REGISTRATION_REQUEST_WIRE_ID, RegistrationRequest,
    WireError, typed_record,
};

use crate::ladder::build_datagram;

use super::exchange::{Outcome, RepError, RepRequest};
use super::report::RepParseError;

/// The smallest record payload a registration request can be.
///
/// The reference's own coarse filter was `size > 64`, which alone was too broad;
/// this is only half of the rule, and it is paired with the type marker below.
const REGISTRATION_MIN_PAYLOAD: usize = 64;

/// How far into a record payload the type marker is looked for.
const REGISTRATION_MARKER_WINDOW: usize = 64;

/// The server version the registration response carries.
///
/// The card records that the client does NOT require an exact version match: the
/// captured client reported `1.400.6031.6004151` while the captured server
/// answered `1.365.6031.6006993`, and the client still advanced. This is the
/// reference's own default, kept so a private server identifies itself in the
/// client's own format.
pub const SERVER_VERSION: &str = "[RETAIL].Javelin.1.400.6031.6004151";

/// The card's measured `unresolved_u64` field (f2): `0x0b888d68706c415b`.
const REGISTRATION_UNRESOLVED_U64: u64 = 0x0B88_8D68_706C_415B;

/// Answer the registration request in `record` with the `0x3`, or report why not.
pub(super) fn answer_registration(
    request: &RepRequest<'_>,
    record: &MessageRecord,
    outcome: &mut Outcome,
) -> Result<(), RepError> {
    match registration_identity(record) {
        Ok(identity) => {
            let payload = registration_payload(identity.session_token)?;
            outcome.replies.push(build_datagram(
                &payload,
                None,
                request.client_env_seq.wrapping_add(1),
                0,
                0,
            )?);
            outcome.registration_record = Some(payload);
            outcome.character_id = Some(identity.character_id);
            outcome.session_uuid = Some(identity.session_uuid);
            outcome.world_id = identity.world_id;
            outcome.answered_v3 = true;
        }
        Err(error) => outcome.parse_error = Some(RepParseError::Registration(error)),
    }
    Ok(())
}

/// True when a record carries the V3 registration request.
///
/// Recognised by the typed-envelope marker for wire `0x13` in the head of the
/// record payload, together with the coarse size floor. Both captured request
/// forms carry it: the official 1.365 corpus record at payload offset 20 and the
/// live retry body at offset 24. Only the retry form, the one 1.400 and 1.460
/// clients send, is decoded ([`RegistrationRequest`]).
pub(super) fn is_registration_request(record: &MessageRecord) -> bool {
    if record.channel() != 0 {
        return false;
    }
    let payload = record.payload();
    if payload.len() <= REGISTRATION_MIN_PAYLOAD {
        return false;
    }
    let marker = [
        RECORD_TYPE_MARKER[0],
        RECORD_TYPE_MARKER[1],
        REGISTRATION_REQUEST_WIRE_ID,
    ];
    let window = &payload[..payload.len().min(REGISTRATION_MARKER_WINDOW)];
    window.windows(marker.len()).any(|window| window == marker)
}

/// The token the registration response echoes: the session uuid the client signed
/// its request with, as 32 ASCII hex characters.
///
/// The reference does the same (`rep.py`, V3 branch of `handle_app_data`), and
/// against the Python world the client then ingests the ladder; with a fixed stub
/// in this slot it ingests the `0x3` and nothing after it
/// (`docs/archive/logs/carrier-inbound.md` L11). There is no fallback: a request without a
/// session uuid is reported, not answered with an invented token.
struct RegistrationIdentity {
    session_token: [u8; 32],
    session_uuid: [u8; 16],
    character_id: [u8; 16],
    world_id: Option<[u8; 16]>,
}

/// Decode the registration request once for both identities it carries: the
/// session uuid echoed in the `0x3` and the character UUID the spawn seals.
fn registration_identity(record: &MessageRecord) -> Result<RegistrationIdentity, WireError> {
    let request = RegistrationRequest::decode(record.payload())?;
    let session_token = request.session_token().ok_or(WireError::Unexpected {
        field: "client_signature",
    })?;
    let session_uuid = request.session_uuid_bytes().ok_or(WireError::Unexpected {
        field: "client_signature",
    })?;
    let character_id = request.character_uuid().ok_or(WireError::Unexpected {
        field: "character_id",
    })?;
    Ok(RegistrationIdentity {
        session_token,
        session_uuid,
        character_id,
        world_id: request.world_uuid(),
    })
}

/// The `wire 0x3` registration response as a record payload.
///
/// The body comes from the Atlas card's generated codec; the payload is the typed
/// envelope (`VLQ32 length`, the type marker, the type, the body). It rides a
/// reliable channel-0 record with sequence 0 and reliable sequence 0, the same
/// framing [`build_datagram`] gives every rung.
fn registration_payload(session_token: [u8; 32]) -> Result<Vec<u8>, RepError> {
    let card = FlowWorldEntryRungRegistration {
        unresolved_u32: 0,
        unresolved_u64: REGISTRATION_UNRESOLVED_U64,
        unresolved_block: Opaque::new(
            "flow.world-entry.rung.registration.unresolved_block",
            session_token.to_vec(),
        ),
        server_version: SERVER_VERSION.to_owned(),
        trailing_bool_0: false,
        trailing_bool_1: false,
        trailing_bool_2: false,
        trailing_bool_3: false,
    };
    let mut body = Vec::new();
    card.encode(&mut body)?;
    Ok(typed_record(
        FlowWorldEntryRungRegistration::WIRE_ID,
        &body,
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_registration_request_is_recognised_by_its_marker() {
        let mut payload = vec![0u8; 68];
        payload[20] = RECORD_TYPE_MARKER[0];
        payload[21] = RECORD_TYPE_MARKER[1];
        payload[22] = REGISTRATION_REQUEST_WIRE_ID;
        assert!(is_registration_request(&MessageRecord::new(0, payload)));

        // Same bytes on a different channel, or below the size floor, are not it.
        assert!(!is_registration_request(&MessageRecord::new(
            1,
            vec![0u8; 68]
        )));
        assert!(!is_registration_request(&MessageRecord::new(
            0,
            vec![0u8; 8]
        )));
    }
}
