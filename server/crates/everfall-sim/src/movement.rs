//! Server authority over the player's movement: plausibility, desync, correction.
//!
//! Port of the pure policy in `services/world/src/azoth_world/movement.py`:
//! - `MovementValidator` — is the movement physically possible (anti-cheat).
//! - `MovementSimulator` — what position the server holds, and why.
//! - `LoadGate` — the player is in the world once the body carries a position.
//! - `DesyncTracker` — does the client claim agree with the server's truth.
//! - `CorrectionPolicy` — accept, hold, freeze the state stream, or disconnect.
//!
//! Not ported on purpose: `PredictiveSimulator` / `YawAwareSimulator`,
//! `ReferenceOffset` and the calibration gate, and the event-driven bundle
//! correction. Live claims and the server's own position are both in the wire
//! frame, so the reference offset is 0 by construction and the tracker is
//! calibrated with `set_offset(PlanarOffset { dx: 0.0, dy: 0.0 })`. The
//! measured accessor-to-wire offset (`alc.MOVEMENT_FRAME_OFFSET`) belongs to the
//! seed/spawn conversion in the layer that decodes the claim, not here.
//!
//! Time is `u64` milliseconds. Distances and speeds are `f64` computed from
//! `f32` wire coordinates. This module performs no I/O and opens no socket.

use std::collections::VecDeque;
use std::fmt;

/// A 2D position in the planar world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanarPoint {
    /// X coordinate, in world units.
    pub x: f32,
    /// Y coordinate, in world units.
    pub y: f32,
}

impl PlanarPoint {
    /// A point at `(x, y)`.
    #[must_use]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// A calibrated planar offset subtracted from a claim before comparison.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PlanarOffset {
    /// X offset in world units.
    pub dx: f64,
    /// Y offset in world units.
    pub dy: f64,
}

impl PlanarOffset {
    /// An offset of `(dx, dy)`.
    #[must_use]
    pub const fn new(dx: f64, dy: f64) -> Self {
        Self { dx, dy }
    }
}

/// Why a configuration value was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigError {
    /// `max_speed` must be positive and finite.
    MaxSpeedNotPositive,
    /// `teleport_distance` must be positive and finite.
    TeleportDistanceNotPositive,
    /// `window_ms` must be at least 1.
    WindowNotPositive,
    /// `floor` cannot be negative or non-finite.
    FloorNegative,
    /// `sustained_samples` must be at least 1.
    SustainedSamplesBelowOne,
    /// The desync tracker's `max_speed` cannot be negative or non-finite.
    DesyncMaxSpeedInvalid,
    /// `offset` components must be finite.
    OffsetNotFinite,
    /// `freeze_after` must be at least 1.
    FreezeAfterBelowOne,
    /// `disconnect_after` must exceed `freeze_after`.
    DisconnectAfterNotAboveFreeze,
    /// `recover_after` must be at least 1.
    RecoverAfterBelowOne,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::MaxSpeedNotPositive => "max_speed must be positive",
            Self::TeleportDistanceNotPositive => "teleport_distance must be positive",
            Self::WindowNotPositive => "window_ms must be positive",
            Self::FloorNegative => "floor cannot be negative",
            Self::SustainedSamplesBelowOne => "sustained_samples must be at least 1",
            Self::DesyncMaxSpeedInvalid => "max_speed cannot be negative",
            Self::OffsetNotFinite => "offset must be finite",
            Self::FreezeAfterBelowOne => "freeze_after must be at least 1",
            Self::DisconnectAfterNotAboveFreeze => "disconnect_after must exceed freeze_after",
            Self::RecoverAfterBelowOne => "recover_after must be at least 1",
        };
        f.write_str(message)
    }
}

impl std::error::Error for ConfigError {}

fn millis_to_seconds(ms: u64) -> f64 {
    // Split into 32-bit halves so the whole u64 range converts without a
    // u64-to-f64 precision cast lint and without saturating past 49.7 days.
    let high = f64::from((ms >> 32) as u32);
    let low = f64::from(ms as u32);
    (high * 4_294_967_296.0 + low) / 1000.0
}

pub(crate) fn planar_distance(a: PlanarPoint, b: PlanarPoint) -> f64 {
    let dx = f64::from(a.x) - f64::from(b.x);
    let dy = f64::from(a.y) - f64::from(b.y);
    dx.hypot(dy)
}

/// Spacing between adjacent f32 values at `value`'s magnitude.
fn f32_spacing(value: f32) -> f64 {
    let magnitude = value.abs();
    let bits = magnitude.to_bits();
    if bits == 0 {
        return f64::from(f32::from_bits(1));
    }
    let next = f32::from_bits(bits.saturating_add(1));
    f64::from(next) - f64::from(magnitude)
}

/// Most a distance between two f32 points can differ from the true move because
/// each coordinate was rounded to f32 (half a spacing at each endpoint per axis).
fn f32_distance_uncertainty(a: PlanarPoint, b: PlanarPoint) -> f64 {
    let ex = f64::midpoint(f32_spacing(a.x), f32_spacing(b.x));
    let ey = f64::midpoint(f32_spacing(a.y), f32_spacing(b.y));
    ex.hypot(ey)
}

/// What the server should do about one observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// No action: at or below the noise floor, or not enough evidence yet.
    Ignore,
    /// A sustained divergence the server should correct.
    Correct,
    /// Impossible movement: teleport or speed above the limit.
    Reject,
}

/// The plausibility verdict for one movement sample.
#[derive(Debug, Clone, PartialEq)]
pub struct Validation {
    /// What the validator decided.
    pub verdict: Verdict,
    /// Human-readable reason, mirroring the lab's messages.
    pub reason: String,
    /// Measured speed in u/s when computable.
    pub speed: Option<f64>,
    /// Distance from the previous sample in u, when not the first sample.
    pub distance: Option<f64>,
}

/// Limits for [`MovementValidator`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MovementLimits {
    /// Maximum plausible sustained speed in u/s.
    pub max_speed: f64,
    /// Largest single step in u before it is a teleport.
    pub teleport_distance: f64,
    /// Sliding window over which speed is measured.
    pub window_ms: u64,
}

impl Default for MovementLimits {
    fn default() -> Self {
        Self {
            max_speed: 12.0,
            teleport_distance: 50.0,
            window_ms: 500,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Sample {
    point: PlanarPoint,
    at_ms: u64,
}

/// Is this movement physically possible? Anti-cheat, not desync detection.
#[derive(Debug, Clone, PartialEq)]
pub struct MovementValidator {
    limits: MovementLimits,
    last: Option<Sample>,
    window: VecDeque<Sample>,
}

impl MovementValidator {
    /// A validator with the default limits.
    #[must_use]
    pub fn new() -> Self {
        Self::from_limits(MovementLimits::default())
    }

    /// A validator with validated limits.
    pub fn with_limits(limits: MovementLimits) -> Result<Self, ConfigError> {
        if !limits.max_speed.is_finite() || limits.max_speed <= 0.0 {
            return Err(ConfigError::MaxSpeedNotPositive);
        }
        if !limits.teleport_distance.is_finite() || limits.teleport_distance <= 0.0 {
            return Err(ConfigError::TeleportDistanceNotPositive);
        }
        if limits.window_ms == 0 {
            return Err(ConfigError::WindowNotPositive);
        }
        Ok(Self::from_limits(limits))
    }

    fn from_limits(limits: MovementLimits) -> Self {
        Self {
            limits,
            last: None,
            window: VecDeque::new(),
        }
    }

    /// The limits this validator enforces.
    #[must_use]
    pub const fn limits(&self) -> MovementLimits {
        self.limits
    }

    /// Forget all history.
    pub fn reset(&mut self) {
        self.last = None;
        self.window.clear();
    }

    /// Make `point` the reference at `at_ms` and drop older samples.
    fn anchor(&mut self, point: PlanarPoint, at_ms: u64) {
        self.last = Some(Sample { point, at_ms });
        self.window.clear();
        self.window.push_back(Sample { point, at_ms });
    }

    /// Check one sample at `at_ms` on a monotonic clock.
    pub fn observe(&mut self, point: PlanarPoint, at_ms: u64) -> Validation {
        let Some(last) = self.last else {
            self.last = Some(Sample { point, at_ms });
            self.window.push_back(Sample { point, at_ms });
            return Validation {
                verdict: Verdict::Ignore,
                reason: "first sample".to_owned(),
                speed: None,
                distance: None,
            };
        };

        if at_ms <= last.at_ms {
            return Validation {
                verdict: Verdict::Ignore,
                reason: "non-monotonic sample".to_owned(),
                speed: None,
                distance: None,
            };
        }

        let dt_ms = at_ms - last.at_ms;
        let step = planar_distance(point, last.point);
        if step > self.limits.teleport_distance {
            self.anchor(point, at_ms);
            return Validation {
                verdict: Verdict::Reject,
                reason: format!("teleport: {step:.3} u in {:.3} s", millis_to_seconds(dt_ms)),
                speed: None,
                distance: Some(step),
            };
        }

        self.window.push_back(Sample { point, at_ms });
        // The sample before this one stays, however old: who was silent is judged over the silence.
        while self.window.len() > 2
            && self
                .window
                .front()
                .is_some_and(|first| at_ms.saturating_sub(first.at_ms) > self.limits.window_ms)
        {
            self.window.pop_front();
        }
        let first = self
            .window
            .front()
            .copied()
            .unwrap_or(Sample { point, at_ms });
        let span_ms = at_ms - first.at_ms;
        self.last = Some(Sample { point, at_ms });
        if span_ms == 0 {
            return Validation {
                verdict: Verdict::Ignore,
                reason: "window not yet full".to_owned(),
                speed: None,
                distance: Some(step),
            };
        }

        let span = millis_to_seconds(span_ms);
        let distance = planar_distance(point, first.point);
        let speed = distance / span;
        // Endpoints are rounded to f32. Near (9343, 2786), x has spacing 2^-10 u
        // and y 2^-12 u, so a 0.6 u step at 20 Hz can measure up to
        // hypot(2^-10, 2^-12) = 0.001007 u long (0.02013 u/s, 0.168% of 12 u/s).
        // Allow only the rounding uncertainty of these two endpoints over the span.
        let allowed_speed =
            self.limits.max_speed + f32_distance_uncertainty(first.point, point) / span;
        if speed > allowed_speed {
            return Validation {
                verdict: Verdict::Reject,
                reason: format!(
                    "speed {speed:.3} u/s over {span:.3} s exceeds {:.3}",
                    self.limits.max_speed
                ),
                speed: Some(speed),
                distance: Some(step),
            };
        }
        Validation {
            verdict: Verdict::Ignore,
            reason: "plausible".to_owned(),
            speed: Some(speed),
            distance: Some(step),
        }
    }
}

impl Default for MovementValidator {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether the decoded body carried a position marker.
///
/// Replaces the lab's `ready: bool` parameter to keep a bool out of a public
/// signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LoadSignal {
    /// No position marker in the body (preload form).
    NotReady,
    /// The body carries a position: the player is in the world.
    Ready,
}

/// The real "the player is in the world" signal, replacing a fixed grace period.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LoadGate {
    ready_at: Option<u64>,
    ready_after_ms: Option<u64>,
    observations: u32,
    first_seen: Option<u64>,
}

impl LoadGate {
    /// A gate that has observed nothing yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Feed one sample; returns `true` only on the transition into ready.
    pub fn observe(&mut self, signal: LoadSignal, at_ms: u64) -> bool {
        self.observations = self.observations.saturating_add(1);
        if self.first_seen.is_none() {
            self.first_seen = Some(at_ms);
        }
        if self.ready_at.is_some() || signal != LoadSignal::Ready {
            return false;
        }
        self.ready_at = Some(at_ms);
        self.ready_after_ms = Some(at_ms.saturating_sub(self.first_seen.unwrap_or(at_ms)));
        true
    }

    /// Whether the load transition has happened.
    #[must_use]
    pub const fn is_ready(&self) -> bool {
        self.ready_at.is_some()
    }

    /// The time of the transition into ready, if it happened.
    #[must_use]
    pub const fn ready_at(&self) -> Option<u64> {
        self.ready_at
    }

    /// How long the load took from the first observation to ready.
    #[must_use]
    pub const fn ready_after_ms(&self) -> Option<u64> {
        self.ready_after_ms
    }

    /// Number of observations fed to the gate.
    #[must_use]
    pub const fn observations(&self) -> u32 {
        self.observations
    }
}

/// Who decided the position the server currently holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Authority {
    /// No claim seen yet.
    Unknown,
    /// The server adopted a validated client claim.
    Client,
    /// The server kept its own position and counted the violation.
    Held,
}

/// What one consumed claim did to the server's authoritative position.
#[derive(Debug, Clone, PartialEq)]
pub struct SimulationResult {
    /// Who decided the held position on this sample.
    pub authority: Authority,
    /// The server's position after this sample.
    pub position: PlanarPoint,
    /// Distance the server's own position changed on this sample.
    pub moved: f64,
    /// Whether the claim was refused.
    pub rejected: bool,
    /// Human-readable reason, mirroring the lab's messages.
    pub reason: String,
    /// Implausible claims seen this session.
    pub violations: u32,
}

/// The server's own player position, derived from client claims and validated.
///
/// The lab's optional `validator` argument is omitted from this port: the
/// simulator always validates with default `MovementLimits` (12 u/s, 50 u
/// teleport, 500 ms window). F3b uses those defaults; no injection constructor
/// is exposed until a caller needs non-default limits.
#[derive(Debug, Clone, PartialEq)]
pub struct MovementSimulator {
    position: Option<PlanarPoint>,
    validator: MovementValidator,
    authority: Authority,
    violations: u32,
    samples: u32,
    adopted: u32,
    held: u32,
}

impl MovementSimulator {
    /// A simulator with no position and no claim seen yet.
    #[must_use]
    pub fn new() -> Self {
        Self {
            position: None,
            validator: MovementValidator::new(),
            authority: Authority::Unknown,
            violations: 0,
            samples: 0,
            adopted: 0,
            held: 0,
        }
    }

    /// A simulator seeded by the server at spawn.
    #[must_use]
    pub fn with_start(start: PlanarPoint) -> Self {
        Self {
            position: Some(start),
            validator: MovementValidator::new(),
            authority: Authority::Held,
            violations: 0,
            samples: 0,
            adopted: 0,
            held: 0,
        }
    }

    /// The position the server holds, or `None` before any seed or claim.
    #[must_use]
    pub const fn position(&self) -> Option<PlanarPoint> {
        self.position
    }

    /// Whether the server holds a position.
    #[must_use]
    pub const fn ready(&self) -> bool {
        self.position.is_some()
    }

    /// Who decided the currently held position.
    #[must_use]
    pub const fn authority(&self) -> Authority {
        self.authority
    }

    /// Implausible claims seen this session.
    #[must_use]
    pub const fn violations(&self) -> u32 {
        self.violations
    }

    /// Claims folded into the simulator.
    #[must_use]
    pub const fn samples(&self) -> u32 {
        self.samples
    }

    /// Claims the simulator adopted.
    #[must_use]
    pub const fn adopted(&self) -> u32 {
        self.adopted
    }

    /// Claims the simulator refused and held its own position against.
    #[must_use]
    pub const fn held(&self) -> u32 {
        self.held
    }

    /// Adopt a starting position without counting it as a client decision.
    pub fn seed(&mut self, position: PlanarPoint) {
        self.position = Some(position);
        self.authority = Authority::Held;
        self.validator.reset();
    }

    /// Fold one client claim into the server's position.
    pub fn consume(&mut self, claim: PlanarPoint, at_ms: u64) -> SimulationResult {
        self.samples = self.samples.saturating_add(1);
        let Some(before) = self.position else {
            self.position = Some(claim);
            self.authority = Authority::Client;
            self.adopted = self.adopted.saturating_add(1);
            let _ = self.validator.observe(claim, at_ms);
            return SimulationResult {
                authority: Authority::Client,
                position: claim,
                moved: 0.0,
                rejected: false,
                reason: "first claim defines the position".to_owned(),
                violations: 0,
            };
        };

        // Measured against the server's own position, not the previous claim:
        // the validator resets on a rejected teleport, so measuring there would
        // accept an insisted teleport on the next sample.
        let step = planar_distance(claim, before);
        let validation = self.validator.observe(claim, at_ms);
        let too_far = step > self.validator.limits().teleport_distance;
        if validation.verdict == Verdict::Reject || too_far {
            self.violations = self.violations.saturating_add(1);
            self.held = self.held.saturating_add(1);
            self.authority = Authority::Held;
            let reason = if too_far {
                format!("teleport from the server's position: {step:.3} u")
            } else {
                validation.reason
            };
            // The validator measured against the refused point; the next claim is
            // judged from the position the server still holds, at this same time.
            self.validator.anchor(before, at_ms);
            return SimulationResult {
                authority: Authority::Held,
                position: before,
                moved: 0.0,
                rejected: true,
                reason,
                violations: self.violations,
            };
        }

        self.position = Some(claim);
        self.authority = Authority::Client;
        self.adopted = self.adopted.saturating_add(1);
        SimulationResult {
            authority: Authority::Client,
            position: claim,
            moved: step,
            rejected: false,
            reason: validation.reason,
            violations: self.violations,
        }
    }
}

impl Default for MovementSimulator {
    fn default() -> Self {
        Self::new()
    }
}

/// Limits for [`DesyncTracker`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DesyncLimits {
    /// Minimum error floor in u.
    pub floor: f64,
    /// Consecutive over-floor samples before reporting a desync.
    pub sustained_samples: u32,
    /// Round-trip time in milliseconds, used for the prediction-lead floor.
    pub rtt_ms: u32,
    /// Maximum plausible speed in u/s, used for the prediction-lead floor.
    pub max_speed: f64,
    /// Calibrated instrument offset, or `None` while uncalibrated.
    pub offset: Option<PlanarOffset>,
}

impl Default for DesyncLimits {
    fn default() -> Self {
        Self {
            floor: 2.0,
            sustained_samples: 5,
            rtt_ms: 50,
            max_speed: 12.0,
            offset: None,
        }
    }
}

/// One claim-versus-truth comparison.
#[derive(Debug, Clone, PartialEq)]
pub struct DesyncReport {
    /// What the tracker decided.
    pub verdict: Verdict,
    /// Error after subtracting the calibrated offset, in u.
    pub error: f64,
    /// The threshold the error was compared against, in u.
    pub threshold: f64,
    /// Consecutive samples over the threshold.
    pub streak: u32,
    /// Human-readable reason, mirroring the lab's messages.
    pub reason: String,
}

/// Does the server agree with where the client thinks it is?
///
/// The offset is per tracker/session. While uncalibrated it never reports a
/// desync: a raw difference cannot be told from an offset.
#[derive(Debug, Clone, PartialEq)]
pub struct DesyncTracker {
    floor: f64,
    sustained_samples: u32,
    rtt_ms: u32,
    max_speed: f64,
    offset: Option<PlanarOffset>,
    streak: u32,
}

impl DesyncTracker {
    /// A tracker with validated limits.
    pub fn new(limits: DesyncLimits) -> Result<Self, ConfigError> {
        if !limits.floor.is_finite() || limits.floor < 0.0 {
            return Err(ConfigError::FloorNegative);
        }
        if limits.sustained_samples < 1 {
            return Err(ConfigError::SustainedSamplesBelowOne);
        }
        if !limits.max_speed.is_finite() || limits.max_speed < 0.0 {
            return Err(ConfigError::DesyncMaxSpeedInvalid);
        }
        if let Some(offset) = limits.offset
            && (!offset.dx.is_finite() || !offset.dy.is_finite())
        {
            return Err(ConfigError::OffsetNotFinite);
        }
        Ok(Self::from_limits(limits))
    }

    fn from_limits(limits: DesyncLimits) -> Self {
        Self {
            floor: limits.floor,
            sustained_samples: limits.sustained_samples,
            rtt_ms: limits.rtt_ms,
            max_speed: limits.max_speed,
            offset: limits.offset,
            streak: 0,
        }
    }

    /// The calibrated offset, if any.
    #[must_use]
    pub const fn offset(&self) -> Option<PlanarOffset> {
        self.offset
    }

    /// Whether an offset has been installed.
    #[must_use]
    pub const fn is_calibrated(&self) -> bool {
        self.offset.is_some()
    }

    /// Install a calibrated offset and clear any streak built on the old frame.
    ///
    /// A non-finite offset is refused; the previous offset and streak stay.
    pub fn set_offset(&mut self, offset: PlanarOffset) -> Result<(), ConfigError> {
        if !offset.dx.is_finite() || !offset.dy.is_finite() {
            return Err(ConfigError::OffsetNotFinite);
        }
        self.offset = Some(offset);
        self.streak = 0;
        Ok(())
    }

    /// The floor a corrected claim must exceed, including the prediction lead.
    #[must_use]
    pub fn threshold(&self) -> f64 {
        let lead = self.max_speed * (f64::from(self.rtt_ms) / 1000.0);
        self.floor.max(lead)
    }

    /// Forget the streak after the server corrects the client.
    pub fn rebaseline(&mut self) {
        self.streak = 0;
    }

    /// Compare one client claim against the server's truth.
    pub fn observe(&mut self, claim: PlanarPoint, truth: PlanarPoint) -> DesyncReport {
        let limit = self.threshold();
        let Some(offset) = self.offset else {
            return DesyncReport {
                verdict: Verdict::Ignore,
                error: 0.0,
                threshold: limit,
                streak: 0,
                reason: "instrument uncalibrated: a difference cannot be told from the offset"
                    .to_owned(),
            };
        };
        let dx = f64::from(claim.x) - offset.dx - f64::from(truth.x);
        let dy = f64::from(claim.y) - offset.dy - f64::from(truth.y);
        let error = dx.hypot(dy);
        if error <= limit {
            self.streak = 0;
            return DesyncReport {
                verdict: Verdict::Ignore,
                error,
                threshold: limit,
                streak: 0,
                reason: format!("{error:.3} u is within the {limit:.3} u floor"),
            };
        }
        self.streak = self.streak.saturating_add(1);
        if self.streak < self.sustained_samples {
            return DesyncReport {
                verdict: Verdict::Ignore,
                error,
                threshold: limit,
                streak: self.streak,
                reason: format!(
                    "{error:.3} u over the floor for {} of {} samples",
                    self.streak, self.sustained_samples
                ),
            };
        }
        DesyncReport {
            verdict: Verdict::Correct,
            error,
            threshold: limit,
            streak: self.streak,
            reason: format!("{error:.3} u over the floor for {} samples", self.streak),
        }
    }
}

impl Default for DesyncTracker {
    fn default() -> Self {
        Self::from_limits(DesyncLimits::default())
    }
}

/// What the server does about one divergence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CorrectionAction {
    /// Nothing to do; the claim was plausible and was adopted.
    Accept,
    /// Keep the server's own position and do not adopt the claim.
    Hold,
    /// Stop refreshing the client's local-player state stream.
    Freeze,
    /// Last resort for a client that keeps claiming impossible movement.
    Disconnect,
}

/// The server's response to one movement sample.
#[derive(Debug, Clone, PartialEq)]
pub struct CorrectionDecision {
    /// What to do about this sample.
    pub action: CorrectionAction,
    /// Human-readable reason, mirroring the lab's messages.
    pub reason: String,
    /// Violations recorded on the simulator so far.
    pub violations: u32,
    /// Distance between the claim and the server's position, in u.
    pub error: f64,
}

/// Limits for [`CorrectionPolicy`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CorrectionLimits {
    /// Violations at which the policy freezes the state stream.
    pub freeze_after: u32,
    /// Violations at which the policy disconnects.
    pub disconnect_after: u32,
    /// Consecutive plausible claims before a frozen stream resumes.
    pub recover_after: u32,
}

impl Default for CorrectionLimits {
    fn default() -> Self {
        Self {
            freeze_after: 5,
            disconnect_after: 20,
            recover_after: 3,
        }
    }
}

/// Turns a stream of validated claims into server decisions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorrectionPolicy {
    limits: CorrectionLimits,
    clean_streak: u32,
    frozen: bool,
}

impl CorrectionPolicy {
    /// A policy with validated limits.
    pub fn new(limits: CorrectionLimits) -> Result<Self, ConfigError> {
        if limits.freeze_after < 1 {
            return Err(ConfigError::FreezeAfterBelowOne);
        }
        if limits.disconnect_after <= limits.freeze_after {
            return Err(ConfigError::DisconnectAfterNotAboveFreeze);
        }
        if limits.recover_after < 1 {
            return Err(ConfigError::RecoverAfterBelowOne);
        }
        Ok(Self::from_limits(limits))
    }

    fn from_limits(limits: CorrectionLimits) -> Self {
        Self {
            limits,
            clean_streak: 0,
            frozen: false,
        }
    }

    /// Whether the policy has frozen the player state stream.
    #[must_use]
    pub const fn is_frozen(&self) -> bool {
        self.frozen
    }

    /// Whether the player state stream may be sent right now.
    #[must_use]
    pub const fn stream_should_flow(&self) -> bool {
        !self.frozen
    }

    /// Consecutive plausible claims since the last rejection.
    #[must_use]
    pub const fn clean_streak(&self) -> u32 {
        self.clean_streak
    }

    /// Decide what to do about one sample.
    pub fn observe(
        &mut self,
        result: &SimulationResult,
        claim: Option<PlanarPoint>,
    ) -> CorrectionDecision {
        let error = claim.map_or(0.0, |claim| planar_distance(claim, result.position));
        if result.rejected {
            self.clean_streak = 0;
            let violations = result.violations;
            if violations >= self.limits.disconnect_after {
                CorrectionDecision {
                    action: CorrectionAction::Disconnect,
                    reason: format!(
                        "{violations} implausible claims; the client is not converging"
                    ),
                    violations,
                    error,
                }
            } else if violations >= self.limits.freeze_after {
                self.frozen = true;
                CorrectionDecision {
                    action: CorrectionAction::Freeze,
                    reason: format!(
                        "{violations} implausible claims; freezing the player state stream"
                    ),
                    violations,
                    error,
                }
            } else {
                CorrectionDecision {
                    action: CorrectionAction::Hold,
                    reason: result.reason.clone(),
                    violations,
                    error,
                }
            }
        } else {
            self.clean_streak = self.clean_streak.saturating_add(1);
            if self.frozen && self.clean_streak >= self.limits.recover_after {
                self.frozen = false;
                CorrectionDecision {
                    action: CorrectionAction::Accept,
                    reason: format!(
                        "recovered after {} plausible claims; stream resumed",
                        self.clean_streak
                    ),
                    violations: result.violations,
                    error,
                }
            } else {
                CorrectionDecision {
                    action: CorrectionAction::Accept,
                    reason: result.reason.clone(),
                    violations: result.violations,
                    error,
                }
            }
        }
    }
}

impl Default for CorrectionPolicy {
    fn default() -> Self {
        Self::from_limits(CorrectionLimits::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: f64, expected: f64, tolerance: f64) {
        assert!(
            (actual - expected).abs() <= tolerance,
            "expected {expected}, got {actual}"
        );
    }

    fn walk_claim(index: u32, step: f64) -> PlanarPoint {
        PlanarPoint::new((100.0 + f64::from(index) * step) as f32, 100.0)
    }

    // --- MovementValidator ---

    #[test]
    fn first_sample_is_ignored() {
        let mut validator = MovementValidator::new();
        let validation = validator.observe(PlanarPoint::new(100.0, 100.0), 0);
        assert_eq!(validation.verdict, Verdict::Ignore);
    }

    #[test]
    fn a_walk_is_plausible() {
        let mut validator = MovementValidator::with_limits(MovementLimits {
            max_speed: 12.0,
            teleport_distance: 50.0,
            window_ms: 500,
        })
        .expect("valid limits");
        let mut validation = None;
        for i in 0..12_u32 {
            validation = Some(validator.observe(walk_claim(i, 0.1), u64::from(i) * 50));
        }
        let validation = validation.expect("at least one sample");
        assert_eq!(validation.verdict, Verdict::Ignore);
        assert!(validation.speed.unwrap_or(0.0) < 12.0);
        assert_close(validation.speed.unwrap_or(0.0), 2.0, 0.01);
    }

    #[test]
    fn a_sprint_beyond_the_limit_is_rejected() {
        let mut validator = MovementValidator::with_limits(MovementLimits {
            max_speed: 12.0,
            teleport_distance: 50.0,
            window_ms: 500,
        })
        .expect("valid limits");
        let mut validation = None;
        for i in 0..12_u32 {
            validation = Some(validator.observe(walk_claim(i, 1.0), u64::from(i) * 50));
        }
        let validation = validation.expect("at least one sample");
        assert_eq!(validation.verdict, Verdict::Reject);
        assert!(validation.reason.contains("speed"));
    }

    #[test]
    fn a_teleport_is_rejected_on_the_single_step() {
        let mut validator = MovementValidator::with_limits(MovementLimits {
            teleport_distance: 50.0,
            ..MovementLimits::default()
        })
        .expect("valid limits");
        validator.observe(PlanarPoint::new(100.0, 100.0), 0);
        let validation = validator.observe(PlanarPoint::new(100.0, 300.0), 50);
        assert_eq!(validation.verdict, Verdict::Reject);
        assert!(validation.reason.contains("teleport"));
        assert_close(validation.distance.unwrap_or(0.0), 200.0, 1e-3);
    }

    #[test]
    fn reset_forgets_history() {
        let mut validator = MovementValidator::new();
        validator.observe(PlanarPoint::new(100.0, 100.0), 0);
        validator.observe(PlanarPoint::new(100.0, 300.0), 50);
        validator.reset();
        assert_eq!(
            validator
                .observe(PlanarPoint::new(500.0, 500.0), 1000)
                .verdict,
            Verdict::Ignore
        );
    }

    #[test]
    fn non_monotonic_samples_are_ignored_without_updating_history() {
        let mut validator = MovementValidator::new();
        validator.observe(PlanarPoint::new(100.0, 100.0), 100);
        for at_ms in [100, 50] {
            let validation = validator.observe(PlanarPoint::new(1000.0, 1000.0), at_ms);
            assert_eq!(validation.verdict, Verdict::Ignore);
            assert_eq!(validation.reason, "non-monotonic sample");
        }
        // The ignored samples did not move the reference: this 0.1 u step is
        // measured from (100, 100), not a teleport from the rejected point.
        let validation = validator.observe(PlanarPoint::new(100.0, 100.1), 150);
        assert_eq!(validation.verdict, Verdict::Ignore);
        assert_eq!(validation.reason, "plausible");
        assert_close(validation.distance.unwrap_or(0.0), 0.1, 1e-3);
        assert_close(validation.speed.unwrap_or(0.0), 2.0, 1e-2);
    }

    #[test]
    fn a_timestamp_beyond_u32_max_ms_is_not_saturated() {
        // 5_294_967_295 ms is above u32::MAX (4_294_967_295 ms): 5_294_967.295 s.
        let at_ms = u64::from(u32::MAX) + 1_000_000_000;
        let mut validator = MovementValidator::with_limits(MovementLimits {
            window_ms: u64::from(u32::MAX) + 2_000_000_000,
            ..MovementLimits::default()
        })
        .expect("valid limits");
        validator.observe(PlanarPoint::new(0.0, 0.0), 0);
        let validation = validator.observe(PlanarPoint::new(0.0, 1.0), at_ms);
        assert_eq!(validation.verdict, Verdict::Ignore);
        assert_eq!(validation.reason, "plausible");
        assert_close(validation.speed.unwrap_or(0.0), 1.0 / 5_294_967.295, 1e-12);

        // The teleport reason carries dt in seconds through the same conversion.
        validator.reset();
        validator.observe(PlanarPoint::new(0.0, 0.0), 0);
        let teleport = validator.observe(PlanarPoint::new(0.0, 100.0), at_ms);
        assert_eq!(teleport.verdict, Verdict::Reject);
        assert!(
            teleport.reason.contains("5294967.295"),
            "{}",
            teleport.reason
        );
    }

    #[test]
    fn a_teleport_resets_the_speed_window() {
        let mut validator = MovementValidator::new();
        validator.observe(PlanarPoint::new(0.0, 0.0), 0);
        let teleport = validator.observe(PlanarPoint::new(60.0, 0.0), 100);
        assert_eq!(teleport.verdict, Verdict::Reject);
        assert!(teleport.reason.contains("teleport"));
        // 0.1 u in 50 ms is 2 u/s from the new anchor. If the old (0, 0) sample
        // stayed in the window the speed would be ~400 u/s and rejected.
        let walk = validator.observe(PlanarPoint::new(60.1, 0.0), 150);
        assert_eq!(walk.verdict, Verdict::Ignore);
        assert_eq!(walk.reason, "plausible");
        assert_close(walk.speed.unwrap_or(0.0), 2.0, 1e-2);
    }

    /// A client that says nothing for longer than the window leaves it without a sample.
    #[test]
    fn a_leap_after_a_silence_is_judged_over_the_silence() {
        for silence_ms in [550, 1_000, 3_000] {
            let mut sim = MovementSimulator::with_start(PlanarPoint::new(0.0, 0.0));
            sim.consume(PlanarPoint::new(0.0, 0.0), 0);
            for leap in 1..=5_u8 {
                let claim = PlanarPoint::new(45.0 * f32::from(leap), 0.0);
                let result = sim.consume(claim, u64::from(leap) * silence_ms);
                assert!(result.rejected, "{silence_ms} ms, leap {leap}");
                assert_eq!(result.position, PlanarPoint::new(0.0, 0.0));
            }
            assert_eq!(sim.violations(), 5);
        }
    }

    /// After a cut the player is where a run can have taken them, and a slow client tells its
    /// steps far apart. A respawn is the server's own word.
    #[test]
    fn a_cut_a_slow_client_and_a_respawn_are_no_leap() {
        const RUN: f32 = 5.11;
        for (silence_ms, times) in [(600_u16, 40_u16), (1_000, 20), (5_000, 3), (9_500, 2)] {
            let mut sim = MovementSimulator::with_start(PlanarPoint::new(0.0, 0.0));
            let mut at_ms = 0;
            let mut gone = 0.0;
            for _ in 0..times {
                // A second of steps, then nothing.
                for _ in 0..20 {
                    at_ms += 50;
                    gone += RUN * 0.05;
                    assert!(!sim.consume(PlanarPoint::new(gone, 0.0), at_ms).rejected);
                }
                at_ms += u64::from(silence_ms);
                // More than fifty metres are a teleport after any silence, as they were.
                gone += (RUN * f32::from(silence_ms) / 1000.0).min(49.0);
                let after = sim.consume(PlanarPoint::new(gone, 0.0), at_ms);
                assert!(!after.rejected, "{silence_ms} ms: {}", after.reason);
            }
            let home = PlanarPoint::new(9_000.0, 3_000.0);
            sim.seed(home);
            assert!(!sim.consume(home, at_ms + 50).rejected);
            assert_eq!(sim.violations(), 0);
        }
    }

    #[test]
    fn a_step_equal_to_the_teleport_distance_is_not_a_teleport() {
        let mut validator = MovementValidator::with_limits(MovementLimits {
            teleport_distance: 2.0,
            ..MovementLimits::default()
        })
        .expect("valid limits");
        validator.observe(PlanarPoint::new(0.0, 0.0), 0);
        // 2 u over 0.2 s is 10 u/s: within speed and equal to the distance.
        let validation = validator.observe(PlanarPoint::new(2.0, 0.0), 200);
        assert_eq!(validation.verdict, Verdict::Ignore);
        assert_eq!(validation.reason, "plausible");
        assert_close(validation.distance.unwrap_or(0.0), 2.0, 1e-4);
        assert_close(validation.speed.unwrap_or(0.0), 10.0, 1e-4);
    }

    #[test]
    fn a_speed_equal_to_the_limit_is_plausible() {
        let mut validator = MovementValidator::with_limits(MovementLimits {
            max_speed: 12.0,
            ..MovementLimits::default()
        })
        .expect("valid limits");
        validator.observe(PlanarPoint::new(0.0, 0.0), 0);
        // 6 u over 0.5 s is exactly 12 u/s; only strictly above is rejected.
        let validation = validator.observe(PlanarPoint::new(6.0, 0.0), 500);
        assert_eq!(validation.verdict, Verdict::Ignore);
        assert_eq!(validation.reason, "plausible");
        assert_close(validation.speed.unwrap_or(0.0), 12.0, 1e-9);
    }

    #[test]
    fn rejects_nonsense_validator_limits() {
        for max_speed in [0.0, -1.0, f64::NAN] {
            assert_eq!(
                MovementValidator::with_limits(MovementLimits {
                    max_speed,
                    ..MovementLimits::default()
                }),
                Err(ConfigError::MaxSpeedNotPositive)
            );
        }
        for teleport_distance in [0.0, -1.0, f64::NAN] {
            assert_eq!(
                MovementValidator::with_limits(MovementLimits {
                    teleport_distance,
                    ..MovementLimits::default()
                }),
                Err(ConfigError::TeleportDistanceNotPositive)
            );
        }
        assert_eq!(
            MovementValidator::with_limits(MovementLimits {
                window_ms: 0,
                ..MovementLimits::default()
            }),
            Err(ConfigError::WindowNotPositive)
        );
    }

    // --- MovementSimulator ---

    #[test]
    fn the_first_claim_defines_the_position() {
        let mut sim = MovementSimulator::new();
        assert!(!sim.ready());
        let result = sim.consume(PlanarPoint::new(100.0, 200.0), 0);
        assert!(sim.ready());
        assert_eq!(result.authority, Authority::Client);
        assert_eq!(sim.position(), Some(PlanarPoint::new(100.0, 200.0)));
        assert!(!result.rejected);
    }

    #[test]
    fn a_seeded_start_is_not_a_client_decision() {
        let sim = MovementSimulator::with_start(PlanarPoint::new(9343.64, 2786.73));
        assert!(sim.ready());
        assert_eq!(sim.authority(), Authority::Held);
        assert_eq!(sim.adopted(), 0);
    }

    #[test]
    fn a_plausible_walk_is_adopted() {
        let mut sim = MovementSimulator::with_start(PlanarPoint::new(100.0, 100.0));
        let mut moved = 0.0;
        let mut result = None;
        for i in 1..20_u32 {
            let sample = sim.consume(walk_claim(i, 0.1), u64::from(i) * 50);
            moved += sample.moved;
            result = Some(sample);
        }
        let result = result.expect("at least one sample");
        assert_eq!(result.authority, Authority::Client);
        assert_eq!(sim.violations(), 0);
        assert_close(moved, 1.9, 1e-4);
    }

    #[test]
    fn a_teleport_is_refused_and_the_position_held() {
        let mut sim = MovementSimulator::with_start(PlanarPoint::new(100.0, 100.0));
        sim.consume(PlanarPoint::new(100.0, 100.0), 0);
        let result = sim.consume(PlanarPoint::new(100.0, 400.0), 50);
        assert!(result.rejected);
        assert_eq!(result.authority, Authority::Held);
        assert_eq!(result.position, PlanarPoint::new(100.0, 100.0));
        assert_eq!(sim.position(), Some(PlanarPoint::new(100.0, 100.0)));
        assert_eq!(sim.violations(), 1);
        assert_eq!(sim.held(), 1);
    }

    #[test]
    fn violations_accumulate_for_escalation() {
        let mut sim = MovementSimulator::with_start(PlanarPoint::new(0.0, 0.0));
        sim.consume(PlanarPoint::new(0.0, 0.0), 0);
        for i in 0..3_u64 {
            let result = sim.consume(PlanarPoint::new(0.0, 900.0), 50 + i * 50);
            assert!(result.rejected, "sample {i} must stay refused");
        }
        assert_eq!(sim.violations(), 3);
        assert_eq!(sim.position(), Some(PlanarPoint::new(0.0, 0.0)));
    }

    #[test]
    fn the_server_position_is_its_own_not_the_claim_after_a_refusal() {
        let mut sim = MovementSimulator::with_start(PlanarPoint::new(10.0, 10.0));
        sim.consume(PlanarPoint::new(10.0, 10.0), 0);
        let claim = PlanarPoint::new(500.0, 500.0);
        sim.consume(claim, 50);
        assert_ne!(sim.position(), Some(claim));
        assert_eq!(sim.position(), Some(PlanarPoint::new(10.0, 10.0)));
    }

    #[test]
    fn seed_adopts_a_server_position_and_resets_the_validator() {
        let mut sim = MovementSimulator::new();
        sim.consume(PlanarPoint::new(100.0, 100.0), 0);
        sim.consume(PlanarPoint::new(100.0, 300.0), 50);
        assert_eq!(sim.authority(), Authority::Held);
        assert_eq!(sim.violations(), 1);

        sim.seed(PlanarPoint::new(500.0, 500.0));
        assert_eq!(sim.position(), Some(PlanarPoint::new(500.0, 500.0)));
        assert_eq!(sim.authority(), Authority::Held);
        // A seed is a fresh reference: the next claim at the seed is accepted.
        let result = sim.consume(PlanarPoint::new(500.0, 500.0), 100);
        assert!(!result.rejected);
        assert_eq!(result.authority, Authority::Client);
    }

    #[test]
    fn the_real_a1_walk_of_22_9939_units_is_adopted_without_violations() {
        // Run A1: clean 4.5 s W hold, 20 Hz, from (9341.4336, 2790.1025) to
        // (9351.5010, 2769.4297), net 22.9939 u (research/docs/state-application.md).
        // f32 literals carry fewer digits than the 4-decimal measurement.
        let start = PlanarPoint::new(9341.434, 2790.1025);
        let end = PlanarPoint::new(9351.501, 2769.4297);
        let mut sim = MovementSimulator::with_start(start);
        let mut moved = 0.0;
        let mut result = None;
        for i in 0..=90_u32 {
            let fraction = f64::from(i) / 90.0;
            let x =
                (f64::from(start.x) + (f64::from(end.x) - f64::from(start.x)) * fraction) as f32;
            let y =
                (f64::from(start.y) + (f64::from(end.y) - f64::from(start.y)) * fraction) as f32;
            let sample = sim.consume(PlanarPoint::new(x, y), u64::from(i) * 50);
            moved += sample.moved;
            result = Some(sample);
        }
        let result = result.expect("at least one sample");
        assert_eq!(sim.violations(), 0);
        assert_eq!(sim.held(), 0);
        assert_eq!(result.authority, Authority::Client);
        assert_close(moved, 22.9939, 0.01);
        let final_position = sim.position().expect("position is set");
        assert_close(f64::from(final_position.x), f64::from(end.x), 1e-4);
        assert_close(f64::from(final_position.y), f64::from(end.y), 1e-4);
    }

    #[test]
    fn a_walk_at_two_units_per_second_is_plausible_during_a_walk() {
        // 0.1 u every 0.05 s is 2 u/s, far below the 12 u/s limit.
        let mut sim = MovementSimulator::with_start(PlanarPoint::new(100.0, 100.0));
        let result = sim.consume(walk_claim(1, 0.1), 50);
        assert!(!result.rejected);
        assert_eq!(result.authority, Authority::Client);
        assert_close(result.moved, 0.1, 1e-4);
    }

    fn runner_point(start: (f64, f64), dir: (f64, f64), speed: f64, step: u32) -> PlanarPoint {
        let distance = speed * 0.05 * f64::from(step);
        PlanarPoint::new(
            (start.0 + dir.0 * distance) as f32,
            (start.1 + dir.1 * distance) as f32,
        )
    }

    #[test]
    fn a_runner_at_twelve_units_per_second_is_accepted_for_ten_seconds() {
        let starts = [(0.0, 0.0), (9343.0, 2786.0)];
        let angles = [
            0.0_f64,
            0.1,
            std::f64::consts::FRAC_PI_4,
            std::f64::consts::FRAC_PI_2,
            2.0,
            std::f64::consts::PI,
            4.0,
            5.5,
        ];
        for start in starts {
            for angle in angles {
                let dir = (angle.cos(), angle.sin());
                for with_refusal in [false, true] {
                    let first = runner_point(start, dir, 12.0, 0);
                    let mut sim = MovementSimulator::with_start(first);
                    assert!(!sim.consume(first, 0).rejected);
                    for step in 1..=200_u32 {
                        if with_refusal && step == 100 {
                            let held = sim.position().expect("held position");
                            let far = PlanarPoint::new(
                                (f64::from(held.x) + dir.0 * 60.0) as f32,
                                (f64::from(held.y) + dir.1 * 60.0) as f32,
                            );
                            assert!(sim.consume(far, 5000).rejected);
                        }
                        let at_ms = if with_refusal && step >= 100 {
                            u64::from(step) * 50 + 50
                        } else {
                            u64::from(step) * 50
                        };
                        let point = runner_point(start, dir, 12.0, step);
                        let result = sim.consume(point, at_ms);
                        assert!(
                            !result.rejected,
                            "start={start:?} angle={angle} step={step} refusal={with_refusal} point={point:?} speed={:?}",
                            result.moved
                        );
                        assert_eq!(sim.position(), Some(point));
                    }
                    assert_eq!(sim.violations(), u32::from(with_refusal));
                }
            }
        }
    }

    #[test]
    fn a_runner_at_twelve_and_a_half_is_refused() {
        let starts = [(0.0, 0.0), (9343.0, 2786.0)];
        let angles = [0.0_f64, 0.1, 1.0, 2.4, 4.5];
        for start in starts {
            for angle in angles {
                let dir = (angle.cos(), angle.sin());
                for with_refusal in [false, true] {
                    let first = runner_point(start, dir, 12.5, 0);
                    let mut sim = MovementSimulator::with_start(first);
                    assert!(!sim.consume(first, 0).rejected);
                    let at_ms = if with_refusal {
                        let far = PlanarPoint::new(
                            (f64::from(first.x) + dir.0 * 60.0) as f32,
                            (f64::from(first.y) + dir.1 * 60.0) as f32,
                        );
                        assert!(sim.consume(far, 50).rejected);
                        100
                    } else {
                        50
                    };
                    let next = runner_point(start, dir, 12.5, 1);
                    assert!(
                        sim.consume(next, at_ms).rejected,
                        "start={start:?} angle={angle} refusal={with_refusal}"
                    );
                }
            }
        }
    }

    #[test]
    fn alternating_refusals_and_steps_cannot_beat_the_speed_limit() {
        let origin = PlanarPoint::new(0.0, 0.0);
        let mut sim = MovementSimulator::with_start(origin);
        sim.consume(origin, 0);
        let mut at_ms = 0_u64;
        for cycle in 1..=10_u32 {
            let held = sim.position().expect("held position");
            at_ms += 50;
            let far = PlanarPoint::new(held.x + 60.0, held.y);
            assert!(sim.consume(far, at_ms).rejected, "cycle {cycle} refusal");
            at_ms += 50;
            let next = PlanarPoint::new((f64::from(held.x) + 0.6) as f32, held.y);
            let result = sim.consume(next, at_ms);
            assert!(!result.rejected, "cycle {cycle} step");
            assert!(
                result.moved <= 0.6 + 0.0011,
                "cycle {cycle} moved={}",
                result.moved
            );
        }
        let final_position = sim.position().expect("final position");
        let speed = planar_distance(origin, final_position) / (millis_to_seconds(at_ms));
        assert!(
            speed < 12.0,
            "alternating speed {speed} must stay below the limit"
        );
        assert_eq!(sim.violations(), 10, "only the ten refusals are violations");
    }

    #[test]
    fn honest_claim_at_held_position_accepts_immediately_after_a_refused_teleport() {
        let held = PlanarPoint::new(100.0, 100.0);
        let refused = PlanarPoint::new(100.0, 160.0);
        let mut sim = MovementSimulator::with_start(held);
        sim.consume(held, 0);
        let far = sim.consume(refused, 100);
        assert!(far.rejected);
        assert_eq!(sim.position(), Some(held));

        let back = sim.consume(held, 150);
        assert!(
            !back.rejected,
            "an honest claim at the held position must not be refused by the refused point"
        );
        assert_eq!(sim.violations(), 1, "only the bad claim is a violation");
        assert_eq!(sim.position(), Some(held));
        assert_close(planar_distance(held, refused), 60.0, 1e-4);
    }

    #[test]
    fn honest_walk_from_held_position_accepts_immediately_after_a_refused_teleport() {
        let held = PlanarPoint::new(100.0, 100.0);
        let refused = PlanarPoint::new(100.0, 160.0);
        let next = PlanarPoint::new(100.1, 100.0);
        let mut sim = MovementSimulator::with_start(held);
        sim.consume(held, 0);
        assert!(sim.consume(refused, 100).rejected);

        let step = sim.consume(next, 150);
        assert!(
            !step.rejected,
            "walking on from the held position must recover on the next claim"
        );
        assert_eq!(sim.violations(), 1);
        assert_eq!(sim.position(), Some(next));
        assert_close(step.moved, 0.1, 1e-4);
    }

    #[test]
    fn refused_claim_does_not_skip_small_steps_towards_the_refused_point() {
        let held = PlanarPoint::new(100.0, 100.0);
        let refused = PlanarPoint::new(100.0, 160.0);
        let mut sim = MovementSimulator::with_start(held);
        sim.consume(held, 0);
        assert!(sim.consume(refused, 100).rejected);
        for step in 1..=5_u32 {
            let next = PlanarPoint::new(held.x, held.y + f64::from(step) as f32 * 0.1);
            let result = sim.consume(next, 100 + u64::from(step) * 50);
            assert!(
                !result.rejected,
                "small honest step {step} must be accepted"
            );
            assert_close(result.moved, 0.1, 1e-3);
            assert_eq!(sim.position(), Some(next));
        }
        assert_eq!(sim.violations(), 1, "only the refused claim is a violation");
    }

    #[test]
    fn a_client_walking_at_the_refused_point_is_refused_until_disconnect() {
        let held = PlanarPoint::new(100.0, 100.0);
        let refused = PlanarPoint::new(100.0, 160.0);
        let mut sim = MovementSimulator::with_start(held);
        let mut policy = CorrectionPolicy::default();
        sim.consume(held, 0);
        let first = sim.consume(refused, 100);
        let first_decision = policy.observe(&first, Some(refused));
        assert_eq!(first_decision.action, CorrectionAction::Hold);
        assert_eq!(first_decision.violations, 1);

        let mut further_refused = 0_u32;
        let mut frozen_at = None;
        let mut disconnect_at = None;
        for step in 1..=25_u32 {
            let at_ms = 100 + u64::from(step) * 50;
            let claim = PlanarPoint::new(
                (f64::from(refused.x) + f64::from(step) * 0.1) as f32,
                refused.y,
            );
            let result = sim.consume(claim, at_ms);
            let decision = policy.observe(&result, Some(claim));
            if result.rejected {
                further_refused = further_refused.saturating_add(1);
            }
            if decision.action == CorrectionAction::Freeze && frozen_at.is_none() {
                frozen_at = Some((decision.violations, at_ms, further_refused));
            }
            if decision.action == CorrectionAction::Disconnect {
                disconnect_at = Some((decision.violations, at_ms, further_refused));
                break;
            }
        }
        assert_eq!(frozen_at, Some((5, 300, 4)));
        assert_eq!(disconnect_at, Some((20, 1050, 19)));
        assert_eq!(sim.position(), Some(held));
    }

    #[test]
    fn refused_claim_does_not_let_the_next_claim_beat_the_speed_limit() {
        let held = PlanarPoint::new(0.0, 0.0);
        let refused = PlanarPoint::new(20.0, 0.0);
        let mut sim = MovementSimulator::with_start(held);
        sim.consume(held, 0);
        let bad = sim.consume(refused, 400);
        assert!(bad.rejected, "20 u in 0.4 s is 50 u/s");
        let next = PlanarPoint::new(1.0, 0.0);
        let result = sim.consume(next, 450);
        assert!(
            result.rejected || result.moved <= 12.0 * 0.05 + 1e-4,
            "1 u in 50 ms from the held position is 20 u/s: rejected={} moved={}",
            result.rejected,
            result.moved
        );
        assert_eq!(
            sim.position(),
            if result.rejected {
                Some(held)
            } else {
                Some(next)
            }
        );
    }

    #[test]
    fn speed_clock_after_refusal_starts_at_the_refusal_not_earlier() {
        let held = PlanarPoint::new(0.0, 0.0);
        let refused = PlanarPoint::new(20.0, 0.0);
        let mut sim = MovementSimulator::with_start(held);
        sim.consume(held, 0);
        assert!(sim.consume(refused, 400).rejected);
        let next = PlanarPoint::new(0.7, 0.0);
        let result = sim.consume(next, 450);
        assert!(
            result.rejected,
            "0.7 u in 50 ms from held is 14 u/s, over 12; got rejected={} moved={}",
            result.rejected, result.moved
        );
    }

    // --- DesyncTracker ---

    #[test]
    fn an_uncalibrated_instrument_never_reports_desync() {
        let mut tracker = DesyncTracker::new(DesyncLimits {
            sustained_samples: 1,
            ..DesyncLimits::default()
        })
        .expect("valid limits");
        assert!(!tracker.is_calibrated());
        for _ in 0..50 {
            let report = tracker.observe(
                PlanarPoint::new(100.0, 104.0),
                PlanarPoint::new(100.0, 100.0),
            );
            assert_eq!(report.verdict, Verdict::Ignore);
            assert!(report.reason.contains("uncalibrated"));
            assert_eq!(report.streak, 0);
        }
    }

    #[test]
    fn the_offset_is_subtracted_before_comparing() {
        let mut tracker = DesyncTracker::new(DesyncLimits {
            sustained_samples: 3,
            offset: Some(PlanarOffset::new(-2.201, 3.377)),
            ..DesyncLimits::default()
        })
        .expect("valid limits");
        let truth = PlanarPoint::new(9343.642, 2786.733);
        let claim = PlanarPoint::new(
            (f64::from(truth.x) - 2.201) as f32,
            (f64::from(truth.y) + 3.377) as f32,
        );
        let report = tracker.observe(claim, truth);
        assert_eq!(report.verdict, Verdict::Ignore);
        // f32 wire coordinates at ~9340 u round to ~0.0005 u; the offset cancels.
        assert_close(report.error, 0.0, 1e-3);
    }

    #[test]
    fn error_below_the_floor_is_ignored() {
        let mut tracker = DesyncTracker::new(DesyncLimits {
            floor: 2.0,
            sustained_samples: 3,
            offset: Some(PlanarOffset::default()),
            ..DesyncLimits::default()
        })
        .expect("valid limits");
        let report = tracker.observe(
            PlanarPoint::new(100.0, 100.0),
            PlanarPoint::new(100.0, 100.5),
        );
        assert_eq!(report.verdict, Verdict::Ignore);
        assert_close(report.error, 0.5, 1e-6);
    }

    #[test]
    fn one_sample_over_the_floor_is_not_a_desync() {
        let mut tracker = DesyncTracker::new(DesyncLimits {
            floor: 2.0,
            sustained_samples: 3,
            offset: Some(PlanarOffset::default()),
            ..DesyncLimits::default()
        })
        .expect("valid limits");
        for _ in 0..2 {
            let report = tracker.observe(
                PlanarPoint::new(100.0, 105.0),
                PlanarPoint::new(100.0, 100.0),
            );
            assert_eq!(report.verdict, Verdict::Ignore);
        }
        // The third sustained sample is CORRECT.
        let report = tracker.observe(
            PlanarPoint::new(100.0, 105.0),
            PlanarPoint::new(100.0, 100.0),
        );
        assert_eq!(report.streak, 3);
        assert_eq!(report.verdict, Verdict::Correct);
    }

    #[test]
    fn sustained_over_floor_error_is_a_desync_at_the_fifth_sample_by_default() {
        let mut tracker = DesyncTracker::new(DesyncLimits {
            offset: Some(PlanarOffset::default()),
            ..DesyncLimits::default()
        })
        .expect("valid limits");
        for sample in 1..=4_u32 {
            let report = tracker.observe(
                PlanarPoint::new(100.0, 105.0),
                PlanarPoint::new(100.0, 100.0),
            );
            assert_eq!(report.verdict, Verdict::Ignore);
            assert_eq!(report.streak, sample);
        }
        let report = tracker.observe(
            PlanarPoint::new(100.0, 105.0),
            PlanarPoint::new(100.0, 100.0),
        );
        assert_eq!(report.verdict, Verdict::Correct);
        assert_eq!(report.streak, 5);
    }

    #[test]
    fn recovering_resets_the_streak() {
        let mut tracker = DesyncTracker::new(DesyncLimits {
            floor: 2.0,
            sustained_samples: 3,
            offset: Some(PlanarOffset::default()),
            ..DesyncLimits::default()
        })
        .expect("valid limits");
        tracker.observe(
            PlanarPoint::new(100.0, 105.0),
            PlanarPoint::new(100.0, 100.0),
        );
        tracker.observe(
            PlanarPoint::new(100.0, 105.0),
            PlanarPoint::new(100.0, 100.0),
        );
        tracker.observe(
            PlanarPoint::new(100.0, 100.0),
            PlanarPoint::new(100.0, 100.0),
        );
        let report = tracker.observe(
            PlanarPoint::new(100.0, 105.0),
            PlanarPoint::new(100.0, 100.0),
        );
        assert_eq!(report.verdict, Verdict::Ignore);
        assert_eq!(report.streak, 1);
    }

    #[test]
    fn rebaseline_forgets_a_pre_correction_streak() {
        let mut tracker = DesyncTracker::new(DesyncLimits {
            floor: 2.0,
            sustained_samples: 3,
            offset: Some(PlanarOffset::default()),
            ..DesyncLimits::default()
        })
        .expect("valid limits");
        tracker.observe(
            PlanarPoint::new(100.0, 105.0),
            PlanarPoint::new(100.0, 100.0),
        );
        tracker.observe(
            PlanarPoint::new(100.0, 105.0),
            PlanarPoint::new(100.0, 100.0),
        );
        tracker.rebaseline();
        let report = tracker.observe(
            PlanarPoint::new(100.0, 105.0),
            PlanarPoint::new(100.0, 100.0),
        );
        assert_eq!(report.verdict, Verdict::Ignore);
        assert_eq!(report.streak, 1);
    }

    #[test]
    fn set_offset_calibrates_and_clears_the_streak() {
        let mut tracker = DesyncTracker::new(DesyncLimits {
            floor: 2.0,
            sustained_samples: 3,
            offset: Some(PlanarOffset::default()),
            ..DesyncLimits::default()
        })
        .expect("valid limits");
        for _ in 0..2 {
            tracker.observe(
                PlanarPoint::new(100.0, 105.0),
                PlanarPoint::new(100.0, 100.0),
            );
        }
        assert_eq!(tracker.set_offset(PlanarOffset::new(1.0, 2.0)), Ok(()));
        assert_eq!(tracker.offset(), Some(PlanarOffset::new(1.0, 2.0)));
        assert!(tracker.is_calibrated());
        let report = tracker.observe(
            PlanarPoint::new(100.0, 105.0),
            PlanarPoint::new(100.0, 100.0),
        );
        assert_eq!(report.streak, 1);
    }

    #[test]
    fn the_floor_includes_the_prediction_lead() {
        let still = DesyncTracker::new(DesyncLimits {
            floor: 1.0,
            rtt_ms: 0,
            max_speed: 12.0,
            offset: Some(PlanarOffset::default()),
            ..DesyncLimits::default()
        })
        .expect("valid limits");
        assert_close(still.threshold(), 1.0, 1e-9);

        let default_rtt = DesyncTracker::default();
        assert_close(default_rtt.threshold(), 2.0, 1e-9);

        let mut laggy = DesyncTracker::new(DesyncLimits {
            floor: 1.0,
            rtt_ms: 200,
            max_speed: 12.0,
            offset: Some(PlanarOffset::default()),
            ..DesyncLimits::default()
        })
        .expect("valid limits");
        assert_close(laggy.threshold(), 2.4, 1e-9);
        // 2.0 u is within the 2.4 u derived floor, so an honest moving client
        // is not reported.
        let report = laggy.observe(
            PlanarPoint::new(102.0, 100.0),
            PlanarPoint::new(100.0, 100.0),
        );
        assert_eq!(report.verdict, Verdict::Ignore);
    }

    #[test]
    fn offsets_are_per_session() {
        let truth = PlanarPoint::new(9343.642, 2786.733);
        let mut a = DesyncTracker::new(DesyncLimits {
            sustained_samples: 1,
            offset: Some(PlanarOffset::new(2.0, 0.0)),
            ..DesyncLimits::default()
        })
        .expect("valid limits");
        let mut b = DesyncTracker::new(DesyncLimits {
            sustained_samples: 1,
            offset: Some(PlanarOffset::new(-2.0, 0.0)),
            ..DesyncLimits::default()
        })
        .expect("valid limits");
        let claim_a = PlanarPoint::new((f64::from(truth.x) + 2.0) as f32, truth.y);
        let claim_b = PlanarPoint::new((f64::from(truth.x) - 2.0) as f32, truth.y);
        assert_eq!(a.observe(claim_a, truth).verdict, Verdict::Ignore);
        assert_eq!(b.observe(claim_b, truth).verdict, Verdict::Ignore);
    }

    #[test]
    fn set_offset_rejects_a_non_finite_offset_and_keeps_the_old_one() {
        let mut tracker = DesyncTracker::new(DesyncLimits {
            floor: 2.0,
            sustained_samples: 3,
            offset: Some(PlanarOffset::new(1.0, 2.0)),
            ..DesyncLimits::default()
        })
        .expect("valid limits");
        for _ in 0..2 {
            tracker.observe(
                PlanarPoint::new(100.0, 105.0),
                PlanarPoint::new(100.0, 100.0),
            );
        }
        for bad in [
            PlanarOffset::new(f64::NAN, 0.0),
            PlanarOffset::new(0.0, f64::INFINITY),
            PlanarOffset::new(f64::NEG_INFINITY, 1.0),
        ] {
            assert_eq!(tracker.set_offset(bad), Err(ConfigError::OffsetNotFinite));
        }
        assert_eq!(tracker.offset(), Some(PlanarOffset::new(1.0, 2.0)));
        // The refused calls did not clear the streak either: the next over-floor
        // observation is the third one.
        let report = tracker.observe(
            PlanarPoint::new(100.0, 105.0),
            PlanarPoint::new(100.0, 100.0),
        );
        assert_eq!(report.streak, 3);
        assert_eq!(report.verdict, Verdict::Correct);
    }

    #[test]
    fn an_error_equal_to_the_threshold_is_ignored() {
        let mut tracker = DesyncTracker::new(DesyncLimits {
            floor: 2.0,
            sustained_samples: 1,
            offset: Some(PlanarOffset::default()),
            ..DesyncLimits::default()
        })
        .expect("valid limits");
        let report = tracker.observe(PlanarPoint::new(2.0, 0.0), PlanarPoint::new(0.0, 0.0));
        assert_close(report.error, 2.0, 1e-9);
        assert_close(report.threshold, 2.0, 1e-9);
        assert_eq!(report.verdict, Verdict::Ignore);
        assert_eq!(report.streak, 0);
    }

    #[test]
    fn rejects_nonsense_desync_limits() {
        assert_eq!(
            DesyncTracker::new(DesyncLimits {
                floor: -1.0,
                ..DesyncLimits::default()
            }),
            Err(ConfigError::FloorNegative)
        );
        assert_eq!(
            DesyncTracker::new(DesyncLimits {
                floor: f64::NAN,
                ..DesyncLimits::default()
            }),
            Err(ConfigError::FloorNegative)
        );
        assert_eq!(
            DesyncTracker::new(DesyncLimits {
                sustained_samples: 0,
                ..DesyncLimits::default()
            }),
            Err(ConfigError::SustainedSamplesBelowOne)
        );
        assert_eq!(
            DesyncTracker::new(DesyncLimits {
                max_speed: -1.0,
                ..DesyncLimits::default()
            }),
            Err(ConfigError::DesyncMaxSpeedInvalid)
        );
        assert_eq!(
            DesyncTracker::new(DesyncLimits {
                offset: Some(PlanarOffset::new(f64::NAN, 0.0)),
                ..DesyncLimits::default()
            }),
            Err(ConfigError::OffsetNotFinite)
        );
    }

    // --- LoadGate ---

    #[test]
    fn load_gate_fires_once_on_the_transition() {
        let mut gate = LoadGate::new();
        assert!(!gate.observe(LoadSignal::NotReady, 0));
        assert!(!gate.observe(LoadSignal::NotReady, 5000));
        assert!(gate.observe(LoadSignal::Ready, 11000));
        assert!(!gate.observe(LoadSignal::Ready, 12000));
        assert!(gate.is_ready());
        assert_eq!(gate.ready_at(), Some(11000));
        assert_eq!(gate.ready_after_ms(), Some(11000));
        assert_eq!(gate.observations(), 4);
    }

    #[test]
    fn load_gate_records_how_long_the_load_took() {
        let mut gate = LoadGate::new();
        gate.observe(LoadSignal::NotReady, 100_000);
        gate.observe(LoadSignal::Ready, 111_000);
        assert_eq!(gate.ready_after_ms(), Some(11_000));
    }

    #[test]
    fn a_failed_load_never_becomes_ready() {
        let mut gate = LoadGate::new();
        for i in 0..200_u64 {
            assert!(!gate.observe(LoadSignal::NotReady, i));
        }
        assert!(!gate.is_ready());
        assert_eq!(gate.ready_at(), None);
        assert_eq!(gate.observations(), 200);
    }

    // --- CorrectionPolicy ---

    fn rejected_result(violations: u32) -> SimulationResult {
        SimulationResult {
            authority: Authority::Held,
            position: PlanarPoint::new(0.0, 0.0),
            moved: 0.0,
            rejected: true,
            reason: "teleport".to_owned(),
            violations,
        }
    }

    fn accepted_result(violations: u32) -> SimulationResult {
        SimulationResult {
            authority: Authority::Client,
            position: PlanarPoint::new(0.0, 0.0),
            moved: 0.0,
            rejected: false,
            reason: "plausible".to_owned(),
            violations,
        }
    }

    #[test]
    fn a_plausible_sample_is_accepted() {
        let mut policy = CorrectionPolicy::default();
        let decision = policy.observe(&accepted_result(0), Some(PlanarPoint::new(0.0, 0.0)));
        assert_eq!(decision.action, CorrectionAction::Accept);
        assert!(policy.stream_should_flow());
    }

    #[test]
    fn a_single_rejection_is_only_held() {
        let mut policy = CorrectionPolicy::default();
        let decision = policy.observe(&rejected_result(1), Some(PlanarPoint::new(500.0, 0.0)));
        assert_eq!(decision.action, CorrectionAction::Hold);
        assert_close(decision.error, 500.0, 1e-3);
        assert!(policy.stream_should_flow());
    }

    #[test]
    fn the_fifth_violation_freezes_the_stream() {
        let mut policy = CorrectionPolicy::default();
        for violations in 1..=5_u32 {
            let decision = policy.observe(
                &rejected_result(violations),
                Some(PlanarPoint::new(500.0, 0.0)),
            );
            if violations < 5 {
                assert_eq!(decision.action, CorrectionAction::Hold);
                assert!(policy.stream_should_flow());
            } else {
                assert_eq!(decision.action, CorrectionAction::Freeze);
                assert!(!policy.stream_should_flow());
            }
        }
    }

    #[test]
    fn the_twentieth_violation_disconnects() {
        let mut policy = CorrectionPolicy::default();
        let mut actions = Vec::new();
        for violations in 1..=20_u32 {
            let decision = policy.observe(
                &rejected_result(violations),
                Some(PlanarPoint::new(500.0, 0.0)),
            );
            actions.push(decision.action);
        }
        assert_eq!(actions[3], CorrectionAction::Hold);
        assert_eq!(actions[4], CorrectionAction::Freeze);
        assert_eq!(actions[18], CorrectionAction::Freeze);
        assert_eq!(actions[19], CorrectionAction::Disconnect);
    }

    #[test]
    fn recovery_resumes_the_stream_after_three_clean_samples() {
        let mut policy = CorrectionPolicy::default();
        for violations in 1..=5_u32 {
            policy.observe(
                &rejected_result(violations),
                Some(PlanarPoint::new(500.0, 0.0)),
            );
        }
        assert!(!policy.stream_should_flow());
        let claim = Some(PlanarPoint::new(0.0, 0.0));
        policy.observe(&accepted_result(5), claim);
        policy.observe(&accepted_result(5), claim);
        assert!(!policy.stream_should_flow(), "not yet");
        let decision = policy.observe(&accepted_result(5), claim);
        assert_eq!(decision.action, CorrectionAction::Accept);
        assert!(decision.reason.contains("recovered"));
        assert!(policy.stream_should_flow());
    }

    #[test]
    fn the_divergence_is_the_claim_versus_the_server() {
        let mut policy = CorrectionPolicy::default();
        let decision = policy.observe(&rejected_result(1), Some(PlanarPoint::new(3.0, 4.0)));
        assert_close(decision.error, 5.0, 1e-3);
    }

    #[test]
    fn custom_correction_limits_escalate_on_the_configured_violation() {
        let mut policy = CorrectionPolicy::new(CorrectionLimits {
            freeze_after: 3,
            disconnect_after: 10,
            recover_after: 3,
        })
        .expect("valid limits");
        let mut actions = Vec::new();
        for violations in 1..=3_u32 {
            actions.push(
                policy
                    .observe(
                        &rejected_result(violations),
                        Some(PlanarPoint::new(500.0, 0.0)),
                    )
                    .action,
            );
        }
        assert_eq!(
            actions,
            vec![
                CorrectionAction::Hold,
                CorrectionAction::Hold,
                CorrectionAction::Freeze,
            ]
        );
        assert!(!policy.stream_should_flow());
    }

    #[test]
    fn custom_correction_limits_disconnect_on_the_configured_violation() {
        let mut policy = CorrectionPolicy::new(CorrectionLimits {
            freeze_after: 2,
            disconnect_after: 5,
            recover_after: 3,
        })
        .expect("valid limits");
        let mut last = None;
        for violations in 1..=5_u32 {
            last = Some(
                policy
                    .observe(
                        &rejected_result(violations),
                        Some(PlanarPoint::new(500.0, 0.0)),
                    )
                    .action,
            );
        }
        assert_eq!(last, Some(CorrectionAction::Disconnect));
    }

    #[test]
    fn rejects_nonsense_correction_limits() {
        assert_eq!(
            CorrectionPolicy::new(CorrectionLimits {
                freeze_after: 0,
                ..CorrectionLimits::default()
            }),
            Err(ConfigError::FreezeAfterBelowOne)
        );
        assert_eq!(
            CorrectionPolicy::new(CorrectionLimits {
                freeze_after: 10,
                disconnect_after: 5,
                ..CorrectionLimits::default()
            }),
            Err(ConfigError::DisconnectAfterNotAboveFreeze)
        );
        assert_eq!(
            CorrectionPolicy::new(CorrectionLimits {
                recover_after: 0,
                ..CorrectionLimits::default()
            }),
            Err(ConfigError::RecoverAfterBelowOne)
        );
    }
}
