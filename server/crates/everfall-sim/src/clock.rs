//! The world's own clock: the server decides what time it is, not the capture.
//!
//! The client asks for world time once (`0x1098 TimeComponentServerFacet_SyncToClient`)
//! and the server answers with `0x1096 SyncTimeChange` and `0x1097 SyncDayPhase`. Both
//! replies carry a `local_facet_id` the client handed us and, in `0x1096`, a
//! `time_of_day` `u64`. What that counter's unit and epoch are is NOT measured:
//! `research/findings/2026-12-03-time-messages-shared-host.md` records the arithmetic that narrows it to a
//! nanosecond-like counter near a multi-year origin and explicitly refuses to name it.
//!
//! So this module does NOT pretend to know the client's epoch. It owns an elapsed
//! count since the world started, in nanoseconds, and reports it as
//! `elapsed_ns + origin_ns`, where `origin_ns` is one configuration value with a
//! written-down provenance. Sending the origin the capture used is a measured,
//! working choice (the Python replay does exactly that); sending a different origin
//! is a HYPOTHESIS the client has not confirmed.

use core::time::Duration;

/// The `time_of_day` origin the measured capture used.
///
/// `0x1096`'s `time_of_day` was `0b 87 9f b3 34 82 a0 b7` = 830 808 248 302 084 279
/// in a session whose own wall clock was `2026-09-30T13:01:27Z`, so the implied
/// origin is about `2000-06-02T16:57:18Z`. The atlas carries that arithmetic and
/// calls the unit UNMEASURED; the number here is therefore a chosen origin, not a
/// decoded epoch, and it is the one the reference's bytes imply.
pub const CAPTURED_ORIGIN_NS: u64 = 830_808_248_302_084_279;

/// The world's clock: a start instant and an origin count on the client's axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorldClock {
    /// `time_of_day` at the moment the world started.
    origin_ns: u64,
}

impl WorldClock {
    /// A clock whose `time_of_day` starts at the captured origin.
    #[must_use]
    pub const fn with_captured_origin() -> Self {
        Self {
            origin_ns: CAPTURED_ORIGIN_NS,
        }
    }

    /// A clock that starts at `origin_ns`, for a caller that knows its axis.
    #[must_use]
    pub const fn with_origin(origin_ns: u64) -> Self {
        Self { origin_ns }
    }

    /// The `time_of_day` value `elapsed` into a world.
    ///
    /// Saturates rather than wrapping: a clock that wraps is a bug the client
    /// cannot report, and a saturating one is visibly stuck.
    #[must_use]
    pub fn time_of_day(self, elapsed: Duration) -> u64 {
        self.origin_ns
            .saturating_add(u64::try_from(elapsed.as_nanos()).unwrap_or(u64::MAX))
    }
}
