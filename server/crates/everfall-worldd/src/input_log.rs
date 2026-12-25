//! The low-noise operator report of channel-1 input records.

mod motion;

use everfall_world::{ACTION_LIST_INPUT_WIRE_ID, InputError, InputObservation, ReceivedRecord};

use crate::config::InputVerbosity;

use self::motion::{InputState, MotionTracker};

/// Distance at which an idle anchor change is significant (spawn/teleport-scale).
const INPUT_LOG_IDLE_STEP: f32 = 1.0;

/// Distance at which continued movement logs another line (prevents 20 Hz flood).
const INPUT_LOG_MOVING_STEP: f32 = 25.0;

/// Log every Nth malformed input after the first, so bad input stays visible without flood.
const INPUT_LOG_MALFORMED_EVERY: u64 = 100;

/// Maximum payload bytes captured in the bounded channel-1 hex line.
const INPUT_PAYLOAD_HEX_LIMIT: usize = 1024;

/// Maximum distinct `(len, marker, samples)` shapes that may print payload hex.
const INPUT_PAYLOAD_SHAPE_LIMIT: usize = 128;

/// What changed since the last logged input observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InputChange {
    Quiet,
    State,
    Position,
}

/// State last written to the input operator line.
#[derive(Debug, Clone, Copy, PartialEq)]
struct LoggedInput {
    state: InputState,
    position: Option<(f32, f32)>,
}

/// Shape key for first-time payload hex capture: length, marker offset, sample count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct InputPayloadShape {
    len: usize,
    marker_offset: Option<usize>,
    samples: usize,
}

/// Low-noise read-only reporter for channel-1 `0x635` input records.
#[derive(Debug, Default)]
pub(crate) struct InputLog {
    verbosity: InputVerbosity,
    records: u64,
    parsed: u64,
    malformed: u64,
    last_logged: Option<LoggedInput>,
    malformed_kinds: Vec<&'static str>,
    motion: MotionTracker,
    seen_shapes: Vec<InputPayloadShape>,
    omitted_shapes: u64,
}

/// Movement fields copied out of one observation for the reporter helper.
#[derive(Debug, Clone, Copy)]
struct MovementInput {
    body_len: usize,
    marker_offset: usize,
    yaw: f32,
    pitch: f32,
    x: f32,
    y: f32,
    samples: usize,
}

impl InputLog {
    pub(crate) fn new(verbosity: InputVerbosity) -> Self {
        Self {
            verbosity,
            ..Self::default()
        }
    }

    /// Print payload hex the first time a (len, marker, samples) shape appears.
    /// Once the bounded shape table is full, new shapes are counted and skipped.
    fn payload_line_if_new(
        &mut self,
        state: &str,
        type_label: &str,
        shape: InputPayloadShape,
        payload: Option<&[u8]>,
    ) -> Option<String> {
        if self.seen_shapes.contains(&shape) {
            return None;
        }
        let payload = payload?;
        if self.seen_shapes.len() >= INPUT_PAYLOAD_SHAPE_LIMIT {
            self.omitted_shapes = self.omitted_shapes.saturating_add(1);
            return None;
        }
        let line = format_payload_line(state, type_label, Some(payload))?;
        self.seen_shapes.push(shape);
        Some(line)
    }

    /// Observe one received record and return the lines that are newsworthy.
    pub(crate) fn observe(&mut self, record: &ReceivedRecord) -> Vec<String> {
        let Some(observation) = record.input.as_ref() else {
            return Vec::new();
        };
        self.records = self.records.saturating_add(1);
        match observation {
            InputObservation::Idle { body_len, .. } => self.observe_idle(record, *body_len),
            InputObservation::Movement {
                body_len,
                marker_offset,
                yaw,
                pitch,
                x,
                y,
                samples,
                ..
            } => self.observe_movement(
                record,
                MovementInput {
                    body_len: *body_len,
                    marker_offset: *marker_offset,
                    yaw: *yaw,
                    pitch: *pitch,
                    x: *x,
                    y: *y,
                    samples: *samples,
                },
            ),
            InputObservation::Malformed { error } => self.observe_malformed(record, error),
        }
    }

    fn observe_idle(&mut self, record: &ReceivedRecord, body_len: usize) -> Vec<String> {
        self.parsed = self.parsed.saturating_add(1);
        self.motion.reset();
        let state = InputState::Idle;
        let change = self.due(state, None);
        let mut lines = Vec::new();
        if self.verbosity == InputVerbosity::Verbose {
            lines.push(format_verbose_idle(record.payload_len, body_len));
        }
        if change != InputChange::Quiet {
            lines.push(self.format_line(state.as_str(), 0, None, None, body_len));
        }
        let shape = InputPayloadShape {
            len: record.payload_len,
            marker_offset: None,
            samples: 0,
        };
        if let Some(line) = self.payload_line_if_new(
            state.as_str(),
            "0x635",
            shape,
            record.input_payload.as_deref(),
        ) {
            lines.push(line);
        }
        lines
    }

    fn observe_movement(&mut self, record: &ReceivedRecord, input: MovementInput) -> Vec<String> {
        self.parsed = self.parsed.saturating_add(1);
        let (dx, dy) = self.motion.observe(input.x, input.y);
        let state = if self.motion.is_moving() {
            InputState::Moving
        } else {
            InputState::Idle
        };
        let change = self.due(state, Some((input.x, input.y)));
        let mut lines = Vec::new();
        if self.verbosity == InputVerbosity::Verbose {
            lines.push(format_verbose_movement(
                record.payload_len,
                input.body_len,
                input.marker_offset,
                input.samples,
                input.x,
                input.y,
                input.yaw,
                input.pitch,
                dx,
                dy,
                state,
            ));
        }
        if change != InputChange::Quiet {
            lines.push(self.format_line(
                state.as_str(),
                input.samples,
                Some((input.x, input.y, input.yaw, input.pitch)),
                Some(input.marker_offset),
                input.body_len,
            ));
        }
        let shape = InputPayloadShape {
            len: record.payload_len,
            marker_offset: Some(input.marker_offset),
            samples: input.samples,
        };
        if let Some(line) = self.payload_line_if_new(
            state.as_str(),
            "0x635",
            shape,
            record.input_payload.as_deref(),
        ) {
            lines.push(line);
        }
        lines
    }

    fn observe_malformed(&mut self, record: &ReceivedRecord, error: &InputError) -> Vec<String> {
        self.malformed = self.malformed.saturating_add(1);
        let kind = malformed_kind(error);
        let first_of_kind = !self.malformed_kinds.contains(&kind);
        if first_of_kind {
            self.malformed_kinds.push(kind);
        }
        let periodic =
            self.malformed != 1 && self.malformed.is_multiple_of(INPUT_LOG_MALFORMED_EVERY);
        if !first_of_kind && !periodic {
            return Vec::new();
        }
        let wire_id = ACTION_LIST_INPUT_WIRE_ID;
        let malformed = self.malformed;
        let records = self.records;
        let parsed = self.parsed;
        let mut lines = vec![format!(
            "input: channel=1 type={wire_id:#x} malformed count={malformed} records={records} parsed={parsed} last={error}"
        )];
        if first_of_kind
            && let Some(line) =
                format_payload_line("malformed", "unknown", record.input_payload.as_deref())
        {
            lines.push(line);
        }
        lines
    }

    /// Classify a valid observation as a transition, a significant move, or quiet.
    fn due(&mut self, state: InputState, position: Option<(f32, f32)>) -> InputChange {
        let change = if let Some(last) = self.last_logged {
            if last.state == state {
                match (last.position, position) {
                    (None, None) => InputChange::Quiet,
                    (Some((lx, ly)), Some((x, y))) => {
                        let step = match state {
                            InputState::Moving => INPUT_LOG_MOVING_STEP,
                            InputState::Idle => INPUT_LOG_IDLE_STEP,
                        };
                        let dx = x - lx;
                        let dy = y - ly;
                        if dx * dx + dy * dy < step * step {
                            InputChange::Quiet
                        } else {
                            InputChange::Position
                        }
                    }
                    _ => InputChange::State,
                }
            } else {
                InputChange::State
            }
        } else {
            InputChange::State
        };
        if change != InputChange::Quiet {
            self.last_logged = Some(LoggedInput { state, position });
        }
        change
    }

    fn format_line(
        &self,
        state: &str,
        samples: usize,
        values: Option<(f32, f32, f32, f32)>,
        marker: Option<usize>,
        body_len: usize,
    ) -> String {
        use std::fmt::Write as _;
        let wire_id = ACTION_LIST_INPUT_WIRE_ID;
        let mut out = format!("input: channel=1 type={wire_id:#x} {state} samples={samples}");
        match (values, marker) {
            (Some((x, y, yaw, pitch)), Some(marker)) => {
                write!(
                    out,
                    " x={x:.4} y={y:.4} yaw={yaw:.4} pitch={pitch:.4} marker={marker} body={body_len}"
                )
                .expect("writing into a String cannot fail");
            }
            _ => {
                write!(out, " marker=none body={body_len}")
                    .expect("writing into a String cannot fail");
            }
        }
        write!(
            out,
            " records={} parsed={} malformed={}",
            self.records, self.parsed, self.malformed
        )
        .expect("writing into a String cannot fail");
        out
    }
}

/// Format the bounded full-payload hex line for one channel-1 observation.
fn format_payload_line(state: &str, type_label: &str, payload: Option<&[u8]>) -> Option<String> {
    use std::fmt::Write as _;
    let payload = payload?;
    let len = payload.len();
    let shown_len = len.min(INPUT_PAYLOAD_HEX_LIMIT);
    let mut out = format!("input: payload channel=1 type={type_label} state={state} len={len}");
    if len > INPUT_PAYLOAD_HEX_LIMIT {
        write!(out, " shown={shown_len} truncated=true")
            .expect("writing into a String cannot fail");
    }
    out.push_str(" hex=");
    for byte in &payload[..shown_len] {
        write!(out, "{byte:02x}").expect("writing into a String cannot fail");
    }
    Some(out)
}

/// Short per-record verbose line for a markerless channel-1 input record.
///
/// Carries only lengths, state and numeric fields - never the actor target or payload bytes.
fn format_verbose_idle(len: usize, body_len: usize) -> String {
    let wire_id = ACTION_LIST_INPUT_WIRE_ID;
    format!(
        "input: verbose channel=1 type={wire_id:#x} state=idle len={len} body={body_len} marker=none samples=0 x=none y=none yaw=none pitch=none dx=none dy=none"
    )
}

/// Short per-record verbose line for a channel-1 movement record, without payload hex.
#[expect(
    clippy::too_many_arguments,
    reason = "the verbose operator line exposes each measured movement field"
)]
fn format_verbose_movement(
    len: usize,
    body_len: usize,
    marker_offset: usize,
    samples: usize,
    x: f32,
    y: f32,
    yaw: f32,
    pitch: f32,
    dx: Option<f32>,
    dy: Option<f32>,
    state: InputState,
) -> String {
    use std::fmt::Write as _;
    let wire_id = ACTION_LIST_INPUT_WIRE_ID;
    let mut out = format!(
        "input: verbose channel=1 type={wire_id:#x} state={} len={len} body={body_len} marker={marker_offset} samples={samples} x={x:.4} y={y:.4} yaw={yaw:.4} pitch={pitch:.4}",
        state.as_str()
    );
    match (dx, dy) {
        (Some(dx), Some(dy)) => {
            write!(out, " dx={dx:.4} dy={dy:.4}").expect("writing into a String cannot fail");
        }
        _ => out.push_str(" dx=none dy=none"),
    }
    out
}

/// Stable short name for a malformed-input error variant.
fn malformed_kind(error: &InputError) -> &'static str {
    match error {
        InputError::TruncatedContainer { .. } => "truncated-container",
        InputError::LengthMismatch { .. } => "length-mismatch",
        InputError::CrcMismatch { .. } => "crc-mismatch",
        InputError::Frame(_) => "frame",
        InputError::MarkerMismatch => "marker-mismatch",
        InputError::WrongWireId { .. } => "wrong-wire-id",
        InputError::BodyTooShort { .. } => "body-too-short",
        InputError::AmbiguousMovementMarker => "ambiguous-marker",
        InputError::TruncatedMovementBlock { .. } => "truncated-movement-block",
        InputError::InvalidCoordinate { .. } => "invalid-coordinate",
        _ => "other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use everfall_world::ReceivedVerdict;

    fn input_record(input: InputObservation, payload: Option<Vec<u8>>) -> ReceivedRecord {
        ReceivedRecord {
            index: 0,
            channel: 1,
            flags: 0x20,
            system_message_id: None,
            payload_len: payload.as_ref().map_or(0, Vec::len),
            head: Vec::new(),
            verdict: ReceivedVerdict::NoAnswerNeeded,
            input: Some(input),
            input_payload: payload,
        }
    }

    fn movement_record(
        x: f32,
        y: f32,
        marker_offset: usize,
        samples: usize,
        payload: Option<Vec<u8>>,
    ) -> ReceivedRecord {
        input_record(
            InputObservation::Movement {
                target: [0xab; 16],
                body_len: 283,
                marker_offset,
                yaw: -2.6885,
                pitch: -0.0,
                x,
                y,
                height: 87.5,
                samples,
                frames: Ok(Vec::new()),
            },
            payload,
        )
    }

    #[test]
    fn input_log_reports_state_transitions_without_flooding_at_sample_rate() {
        let mut log = InputLog::default();
        let idle = input_record(
            InputObservation::Idle {
                target: [0; 16],
                body_len: 93,
            },
            None,
        );
        let first = log.observe(&idle);
        assert_eq!(first.len(), 1, "first idle line");
        assert!(first[0].contains("channel=1 type=0x635 idle samples=0"));
        assert!(first[0].contains("marker=none"));
        assert!(log.observe(&idle).is_empty(), "repeat idle is silent");

        let anchor = movement_record(9_341.0, 2_790.0, 101, 5, None);
        let entered = log.observe(&anchor);
        assert_eq!(entered.len(), 1, "first position logged as idle");
        assert!(entered[0].contains("idle samples=5 x=9341.0000 y=2790.0000"));
        assert!(entered[0].contains("marker=101"));
        assert!(log.observe(&anchor).is_empty(), "repeat sample is silent");

        let mut x = 9_341.0_f32;
        let mut moving_at = None;
        for index in 1..=50u8 {
            x += 0.23;
            let moved = movement_record(x, 2_790.0, 101, 5, None);
            let lines = log.observe(&moved);
            if lines.iter().any(|line| line.contains("moving")) {
                assert_eq!(lines.len(), 1, "moving transition is one summary line");
                assert!(lines[0].contains("moving samples=5"));
                assert!(lines[0].contains("marker=101"));
                moving_at = Some(index);
            } else if moving_at.is_some() {
                assert!(lines.is_empty(), "quiet walking after transition");
            }
        }
        assert_eq!(
            moving_at,
            Some(21),
            "repeat anchor plus 20-record net window and 3 high windows enters moving"
        );

        let mut stopped_idle = false;
        for _ in 0..50 {
            let stopped = movement_record(x, 2_790.0, 101, 1, None);
            let lines = log.observe(&stopped);
            if !lines.is_empty() {
                assert_eq!(lines.len(), 1, "idle transition is one summary line");
                assert!(lines[0].contains("idle samples=1"));
                stopped_idle = true;
                break;
            }
        }
        assert!(
            stopped_idle,
            "stopping the walk must return the state to idle"
        );
    }

    #[test]
    fn a_stationary_five_sample_buffer_stays_idle() {
        let mut log = InputLog::default();
        let fixed = movement_record(9_342.627, 2_784.514, 100, 5, None);
        let first = log.observe(&fixed);
        assert_eq!(first.len(), 1);
        assert!(first[0].contains("idle samples=5"));
        for _ in 0..5 {
            assert!(
                log.observe(&fixed).is_empty(),
                "identical five-sample buffers never flip to moving"
            );
        }
    }

    #[test]
    fn an_isolated_anchor_is_idle() {
        let mut log = InputLog::default();
        let anchor = movement_record(9_341.441, 2_790.110_4, 63, 1, None);
        let lines = log.observe(&anchor);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("idle samples=1"));
        assert!(log.observe(&anchor).is_empty());
    }

    #[test]
    fn sustained_single_sample_walk_becomes_moving_and_stop_returns_idle() {
        let mut log = InputLog::default();
        let mut x = 9_341.441;
        let first = log.observe(&movement_record(x, 2_790.110_4, 63, 1, None));
        assert_eq!(first.len(), 1);
        assert!(first[0].contains("idle samples=1"));

        let mut moving_at = None;
        for index in 1..=50u8 {
            x += 0.23;
            let lines = log.observe(&movement_record(x, 2_790.110_4, 63, 1, None));
            if lines.iter().any(|line| line.contains("moving")) {
                assert!(lines[0].contains("moving samples=1"));
                moving_at = Some(index);
            }
        }
        assert_eq!(moving_at, Some(22), "single-sample walk enters moving");

        let mut stopped_idle = false;
        for _ in 0..50 {
            let lines = log.observe(&movement_record(x, 2_790.110_4, 63, 1, None));
            if lines.iter().any(|line| line.contains("idle")) {
                assert!(lines[0].contains("idle samples=1"));
                stopped_idle = true;
                break;
            }
        }
        assert!(stopped_idle, "stopped single-sample walk returns idle");
    }

    #[test]
    fn f1b_idle_oscillation_stays_idle() {
        let mut log = InputLog::default();
        let idle_sequence = [
            (9_341.434, 2_790.102_5),
            (9_342.609, 2_790.616_7),
            (9_343.903, 2_790.744_1),
            (9_341.104, 2_789.857),
            (9_340.318, 2_789.016_6),
            (9_339.757, 2_787.817_9),
            (9_340.179, 2_788.787_4),
            (9_341.086, 2_789.846),
            (9_340.33, 2_789.033),
            (9_341.104, 2_789.857),
            (9_341.562_5, 2_790.177_2),
            (9_341.0, 2_790.0),
        ];
        let mut saw_idle = false;
        for index in 0..120usize {
            let (x, y) = idle_sequence[index % idle_sequence.len()];
            let lines = log.observe(&movement_record(x, y, 65, 1, None));
            assert!(
                lines.iter().all(|line| !line.contains("moving")),
                "F1b record {index} at ({x}, {y}) must not log moving"
            );
            if lines.iter().any(|line| line.contains("idle")) {
                saw_idle = true;
            }
        }
        assert!(saw_idle);
        assert!(!log.motion.is_moving(), "F1b idle wobble stays idle");
    }

    #[test]
    fn payload_hex_line_is_exact_and_truncates_at_1024_bytes() {
        let short = format_payload_line("idle", "0x635", Some(&[0xde, 0xad, 0xbe, 0xef]))
            .expect("short payload line");
        assert_eq!(
            short,
            "input: payload channel=1 type=0x635 state=idle len=4 hex=deadbeef"
        );

        let big = vec![0xab; 1025];
        let truncated =
            format_payload_line("moving", "0x635", Some(&big)).expect("truncated payload line");
        let expected = format!(
            "input: payload channel=1 type=0x635 state=moving len=1025 shown=1024 truncated=true hex={}",
            "ab".repeat(1024)
        );
        assert_eq!(truncated, expected);
        assert!(format_payload_line("idle", "0x635", None).is_none());
    }

    #[test]
    fn payload_hex_dedupes_by_payload_length_marker_and_samples() {
        let mut log = InputLog::default();
        let idle = input_record(
            InputObservation::Idle {
                target: [0; 16],
                body_len: 93,
            },
            Some(vec![0x11; 121]),
        );
        let first = log.observe(&idle);
        assert_eq!(first.len(), 2, "state line plus payload hex");
        assert!(first[0].contains("idle samples=0"));
        assert!(first[1].contains("type=0x635 state=idle len=121 hex="));
        assert!(!first[1].contains("truncated"));
        assert!(
            log.observe(&idle).is_empty(),
            "same shape does not repeat payload hex"
        );

        let moving = movement_record(9_344.765, 2_783.276_4, 101, 5, Some(vec![0xab; 410]));
        let entered = log.observe(&moving);
        assert_eq!(
            entered.len(),
            2,
            "new shape logs state line plus payload hex"
        );
        assert!(entered[0].contains("idle samples=5"));
        assert!(entered[1].contains("type=0x635 state=idle len=410 hex="));
        assert!(!entered[1].contains("truncated"));
        assert!(
            log.observe(&moving).is_empty(),
            "repeated moving shape is silent"
        );

        let new_marker = movement_record(9_344.765, 2_783.276_4, 102, 5, Some(vec![0xcd; 410]));
        let marker_lines = log.observe(&new_marker);
        assert_eq!(
            marker_lines.len(),
            1,
            "new marker offset logs payload hex even with quiet state"
        );
        assert!(marker_lines[0].contains("len=410 hex=cdcd"));

        let new_samples = movement_record(9_344.765, 2_783.276_4, 101, 4, Some(vec![0xef; 410]));
        let sample_lines = log.observe(&new_samples);
        assert_eq!(sample_lines.len(), 1, "new sample count logs payload hex");
        assert!(sample_lines[0].contains("len=410 hex=efef"));
    }

    #[test]
    fn seen_shapes_are_bounded_and_verbose_survives_the_cap() {
        let mut log = InputLog::new(InputVerbosity::Verbose);
        for index in 0..INPUT_PAYLOAD_SHAPE_LIMIT {
            let record = movement_record(9_000.0, 2_000.0, 63, 1, Some(vec![0x11; 10 + index]));
            let lines = log.observe(&record);
            assert_eq!(
                lines
                    .iter()
                    .filter(|line| line.starts_with("input: payload"))
                    .count(),
                1,
                "shape {index} logs payload hex below the cap"
            );
        }
        assert_eq!(log.seen_shapes.len(), INPUT_PAYLOAD_SHAPE_LIMIT);
        assert_eq!(log.omitted_shapes, 0);

        let over = movement_record(
            9_000.0,
            2_000.0,
            63,
            1,
            Some(vec![0xaa; 10 + INPUT_PAYLOAD_SHAPE_LIMIT]),
        );
        let over_lines = log.observe(&over);
        assert_eq!(over_lines.len(), 1, "over-cap shape keeps verbose only");
        assert!(over_lines[0].starts_with("input: verbose"));
        assert!(!over_lines[0].contains("hex="));
        assert_eq!(log.seen_shapes.len(), INPUT_PAYLOAD_SHAPE_LIMIT);
        assert_eq!(log.omitted_shapes, 1);

        let known = movement_record(9_000.0, 2_000.0, 63, 1, Some(vec![0x11; 10]));
        let known_lines = log.observe(&known);
        assert_eq!(known_lines.len(), 1);
        assert!(known_lines[0].starts_with("input: verbose"));
        assert!(!known_lines[0].contains("hex="));
        assert_eq!(log.omitted_shapes, 1, "known shapes do not count omitted");
    }

    #[test]
    fn verbose_logs_one_short_line_per_record_without_hex_or_target() {
        let mut log = InputLog::new(InputVerbosity::Verbose);
        let idle = input_record(
            InputObservation::Idle {
                target: [0xab; 16],
                body_len: 91,
            },
            Some(vec![0x11; 119]),
        );
        let first = log.observe(&idle);
        assert_eq!(first.len(), 3, "verbose line, state line, payload hex");
        assert_eq!(
            first[0],
            "input: verbose channel=1 type=0x635 state=idle len=119 body=91 marker=none samples=0 x=none y=none yaw=none pitch=none dx=none dy=none"
        );
        assert!(!first[0].contains("hex="));
        assert!(!first[0].contains("abab"));
        let second = log.observe(&idle);
        assert_eq!(second.len(), 1, "verbose keeps one line per record");
        assert!(second[0].starts_with("input: verbose"));
        assert!(!second[0].contains("hex="));

        let anchor = movement_record(9_341.441, 2_790.110_4, 63, 1, None);
        let lines = log.observe(&anchor);
        assert_eq!(lines.len(), 2, "verbose line plus state transition line");
        assert!(lines[0].starts_with("input: verbose channel=1 type=0x635 state=idle"));
        assert!(lines[0].contains("len=0 body=283 marker=63 samples=1"));
        assert!(lines[0].contains("x=9341.4414 y=2790.1104"));
        assert!(lines[0].contains("yaw=-2.6885 pitch=-0.0000"));
        assert!(lines[0].contains("dx=none dy=none"));
        assert!(!lines[0].contains("hex="));

        let next = movement_record(9_341.741, 2_790.110_4, 63, 1, None);
        let next_lines = log.observe(&next);
        assert_eq!(next_lines.len(), 1, "quiet step only verbose");
        assert!(next_lines[0].contains("dx=0.2998 dy=0.0000"));
        assert!(!next_lines[0].contains("hex="));
    }

    #[test]
    fn malformed_channel_one_records_are_counted_without_flooding() {
        let mut log = InputLog::default();
        let bad = input_record(
            InputObservation::Malformed {
                error: InputError::CrcMismatch {
                    declared: 1,
                    computed: 2,
                },
            },
            Some(vec![0xaa; 64]),
        );
        let first = log.observe(&bad);
        assert_eq!(first.len(), 2, "first malformed kind logs payload hex once");
        assert!(first[0].contains("malformed count=1"));
        assert!(first[1].contains("state=malformed len=64 hex="));
        for _ in 2..INPUT_LOG_MALFORMED_EVERY {
            assert!(log.observe(&bad).is_empty(), "malformed repeats are silent");
        }
        let hundredth = log.observe(&bad);
        assert_eq!(hundredth.len(), 1, "periodic summary has no payload hex");
        assert!(hundredth[0].contains("malformed count=100"));
        assert!(hundredth[0].contains("records=100"));

        let other_kind = input_record(
            InputObservation::Malformed {
                error: InputError::LengthMismatch {
                    declared: 5,
                    actual: 4,
                },
            },
            Some(vec![0xbb; 10]),
        );
        let new_kind = log.observe(&other_kind);
        assert_eq!(new_kind.len(), 2, "first malformed of a new kind logs hex");
        assert!(new_kind[0].contains("malformed count=101"));
        assert!(new_kind[1].contains("state=malformed len=10 hex=bbbbbbbbbbbbbbbbbbbb"));
    }
}
