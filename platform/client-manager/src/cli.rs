//! Shared CLI helpers: reservation, argument parsing and two-client operations.
use crate::{
    client::{Result, Slot},
    control, guide,
};
use std::time::Duration;

/// Runs an agent command while holding the client, then leaves it reserved for a short while.
pub(crate) fn as_agent<T>(
    slot: Slot,
    doing: &str,
    seconds: u64,
    run: impl FnOnce() -> Result<T>,
) -> Result<T> {
    control::acquire(slot, Some(doing), seconds)?;
    let me = control::agent();
    control::log(slot, &format!("{me}: {doing}"))?;
    let result = run();
    if let Err(e) = &result {
        // The rest of the message tells the agent what to do next.
        let why = e.to_string();
        let why = why.split(". Look at").next().unwrap_or_default();
        control::log(slot, &format!("{me}: {doing} (stopped) {why}"))?;
    }
    // A person may have taken over meanwhile; then there is nothing to keep.
    let _ = control::acquire(slot, None, 0);
    result
}

/// Reserve both clients for one operation and release them afterwards.
pub(crate) fn as_agent_pair<T>(
    a: Slot,
    b: Slot,
    doing: &str,
    seconds: u64,
    run: impl FnOnce() -> Result<T>,
) -> Result<T> {
    if a == b {
        return Err("meet needs two different clients".into());
    }
    control::acquire(a, Some(doing), seconds)?;
    if let Err(error) = control::acquire(b, Some(doing), seconds) {
        let _ = control::acquire(a, None, 0);
        return Err(error);
    }
    let me = control::agent();
    let _ = control::log(a, &format!("{me}: {doing}"));
    let _ = control::log(b, &format!("{me}: {doing}"));
    let result = run();
    let _ = control::acquire(a, None, 0);
    let _ = control::acquire(b, None, 0);
    result
}

pub(crate) fn parse_f32(word: &str) -> Result<f32> {
    let value: f32 = word.parse()?;
    if !value.is_finite() {
        return Err(format!("Expected a finite number, got {word}").into());
    }
    Ok(value)
}

#[derive(Clone, Debug)]
pub(crate) struct MoveOptions {
    pub(crate) tolerance: f32,
    pub(crate) timeout: Duration,
    pub(crate) route: Option<String>,
}

pub(crate) fn parse_move_options(rest: &[&str]) -> Result<MoveOptions> {
    let mut options = MoveOptions {
        tolerance: 0.45,
        timeout: Duration::from_secs(20),
        route: None,
    };
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        match *word {
            "--route" => {
                options.route = Some((*words.next().ok_or("--route needs a name")?).to_owned());
            }
            "--tol" => {
                options.tolerance = parse_f32(words.next().ok_or("--tol needs metres")?)?;
                if options.tolerance <= 0.0 {
                    return Err("--tol must be positive".into());
                }
            }
            "--timeout" => {
                let seconds = parse_f32(words.next().ok_or("--timeout needs seconds")?)?;
                if seconds <= 0.0 || seconds > 600.0 {
                    return Err("--timeout must be between 0 and 600 seconds".into());
                }
                options.timeout = Duration::from_secs_f32(seconds);
            }
            other => return Err(format!("Unknown option {other}").into()),
        }
    }
    Ok(options)
}

#[derive(Clone, Debug)]
pub(crate) struct MeetOptions {
    pub(crate) mark: guide::PlaceMark,
    pub(crate) distance: f32,
    pub(crate) tolerance: f32,
    pub(crate) timeout: Duration,
}

pub(crate) fn parse_meet_args(rest: &[&str]) -> Result<MeetOptions> {
    let mut options = MeetOptions {
        mark: guide::PlaceMark {
            x: 0.0,
            y: 0.0,
            yaw: None,
            source: String::new(),
        },
        distance: 3.0,
        tolerance: 0.45,
        timeout: Duration::from_secs(20),
    };
    let mut at: Option<String> = None;
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        match *word {
            "--at" => {
                at = Some((*words.next().ok_or("--at needs a place name or X,Y")?).to_owned());
            }
            "--distance" => {
                options.distance = parse_f32(words.next().ok_or("--distance needs metres")?)?;
                if options.distance <= 0.0 {
                    return Err("--distance must be positive".into());
                }
            }
            "--tol" => {
                options.tolerance = parse_f32(words.next().ok_or("--tol needs metres")?)?;
                if options.tolerance <= 0.0 {
                    return Err("--tol must be positive".into());
                }
            }
            "--timeout" => {
                let seconds = parse_f32(words.next().ok_or("--timeout needs seconds")?)?;
                if seconds <= 0.0 || seconds > 600.0 {
                    return Err("--timeout must be between 0 and 600 seconds".into());
                }
                options.timeout = Duration::from_secs_f32(seconds);
            }
            other => return Err(format!("Unknown option {other}").into()),
        }
    }
    let name = at.ok_or("meet needs --at PLACE or --at X,Y")?;
    let (_, mark) = guide::resolve_place(&name)?;
    options.mark = mark;
    Ok(options)
}
