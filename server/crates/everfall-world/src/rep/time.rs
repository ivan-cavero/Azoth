//! The two time messages that answer the client's `0x1098`.

use everfall_wire::generated::{MsgTimeSyncDayPhase, MsgTimeSyncTimeChange};
use everfall_wire::{MessageRecord, decode_typed_request, typed_record};

use super::exchange::RepError;

/// The time facet id a `1098` record names, when it is one.
///
/// `TimeComponentServerFacet_SyncToClient` is the shared two-u64 head and nothing
/// after it, so the id is the head's first `u64 BE`. Any other message is `None`.
pub(super) fn time_sync_facet(record: &MessageRecord) -> Option<u64> {
    let request = decode_typed_request(record.payload()).ok()?;
    (request.wire_id == TIME_SYNC_WIRE_ID).then_some(request.local_facet_id)
}

/// `TimeComponentServerFacet_SyncToClient`, the client's request for world time.
const TIME_SYNC_WIRE_ID: u32 = 0x1098;

/// `TimeComponentClientFacet_SyncTimeChange`, the calendar plus the clock.
const TIME_CHANGE_WIRE_ID: u32 = 0x1096;

/// `TimeComponentClientFacet_SyncDayPhase`, the day phase on its own.
const DAY_PHASE_WIRE_ID: u32 = 0x1097;

/// The calendar half of `0x1096`, from the one captured record.
///
/// Every value here is read from the committed 80-byte body and is self-describing:
/// two second counts that sum to exactly 86400, an hour and half of it, and two
/// doubled phase fractions. They are world CONSTANTS, not per-session state, so a
/// server authors them once and keeps them.
struct Calendar {
    horizon_angle: f32,
    scale_a: f32,
    scale_b: f32,
    day_length_seconds: u32,
    day_phase_index: u32,
    day_switch_seconds: u32,
    hour_seconds: u32,
    seconds_per_hour: u32,
    half_hour_seconds: u32,
    phase_rise_start: f32,
    phase_rise_end: f32,
    phase_set_pos: f32,
    phase_set_end: f32,
}

impl Calendar {
    /// The captured calendar: a day split 21300 + 65100, 3600 and 1800 seconds, and
    /// the 1/6 and 5/6 phase bounds.
    const fn captured() -> Self {
        Self {
            horizon_angle: 6.0,
            scale_a: -1.0,
            scale_b: 0.000_469_131_16,
            day_length_seconds: 21_300,
            day_phase_index: 0,
            day_switch_seconds: 65_100,
            hour_seconds: 0,
            seconds_per_hour: 3_600,
            half_hour_seconds: 1_800,
            phase_rise_start: 1.0 / 6.0,
            phase_rise_end: 1.0 / 6.0,
            phase_set_pos: 5.0 / 6.0,
            phase_set_end: 5.0 / 6.0,
        }
    }
}

/// The night/day split the client is in: the value `0x1097` has ever been seen to
/// carry, and the only one this server can honestly send.
const CAPTURED_DAY_PHASE: u32 = 2;

/// The two time messages the client's `0x1098` is answered with, as record payloads.
///
/// Both are addressed to `facet_id` -- the client's OWN `TimeComponentClientFacet`
/// local id, learned from its request, never the capture's -- and both carry the
/// actor's head word. `time_of_day` comes from the world's clock, so the value is
/// authored rather than replayed even though its axis is still the captured one.
///
/// # Errors
/// Returns a [`RepError`] when a card refuses a value or the record cannot be framed.
pub(super) fn time_replies(
    facet_id: u64,
    actor_word0: u64,
    time_of_day: u64,
) -> Result<Vec<(u32, Vec<u8>)>, RepError> {
    let calendar = Calendar::captured();
    let change = MsgTimeSyncTimeChange {
        local_facet_id: facet_id,
        local_actor_id_word0: actor_word0,
        horizon_angle: calendar.horizon_angle,
        scale_a: calendar.scale_a,
        scale_b: calendar.scale_b,
        day_length_seconds: calendar.day_length_seconds,
        day_phase_index: calendar.day_phase_index,
        day_switch_seconds: calendar.day_switch_seconds,
        hour_seconds: calendar.hour_seconds,
        seconds_per_hour: calendar.seconds_per_hour,
        half_hour_seconds: calendar.half_hour_seconds,
        time_of_day,
        phase_rise_start: calendar.phase_rise_start,
        phase_rise_end: calendar.phase_rise_end,
        phase_set_pos: calendar.phase_set_pos,
        phase_set_end: calendar.phase_set_end,
    };
    let mut change_body = Vec::new();
    change.encode(&mut change_body)?;
    let phase = MsgTimeSyncDayPhase {
        local_facet_id: facet_id,
        local_actor_id_word0: actor_word0,
        day_phase: CAPTURED_DAY_PHASE,
    };
    let mut phase_body = Vec::new();
    phase.encode(&mut phase_body)?;
    Ok(vec![
        (
            TIME_CHANGE_WIRE_ID,
            typed_record(TIME_CHANGE_WIRE_ID, &change_body)?,
        ),
        (
            DAY_PHASE_WIRE_ID,
            typed_record(DAY_PHASE_WIRE_ID, &phase_body)?,
        ),
    ])
}
