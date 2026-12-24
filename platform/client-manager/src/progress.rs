//! What a client is doing: launch stage, walking or standing, and its own game log.
use crate::{
    client::{self, Result, Slot},
    control::{self, tail},
    ports, server,
};
use serde::Serialize;
use std::{fs, path::PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Stage {
    Starting,
    Title,
    Menu,
    Queue,
    EnteringWorld,
    /// The character spawned, behind the loading screen.
    LoadingWorld,
    InWorld,
    /// The game gave up on the server. Playing again from here was seen to fail every time.
    Disconnected,
    Closing,
}
impl Stage {
    pub(crate) fn text(self) -> &'static str {
        match self {
            Self::Starting => "Starting",
            Self::Title => "Intro and title screen",
            Self::Menu => "At the menu",
            Self::Queue => "In the login queue",
            Self::EnteringWorld => "Entering the world",
            Self::LoadingWorld => "Loading the world",
            Self::InWorld => "In the world",
            Self::Disconnected => "Lost the server",
            Self::Closing => "Closing",
        }
    }
}

/// Every stage the game went through and when, in its own words and with its own clock.
/// Nothing here is guessed from elapsed time, so a slow or busy computer changes nothing.
fn stages(log: &str) -> Vec<(Stage, u64)> {
    let mut seen: Vec<(Stage, u64)> = Vec::new();
    let mut login_ready = false;
    for line in log.lines() {
        let last = seen.last().map_or(Stage::Starting, |s| s.0);
        let next = if let Some((_, state)) = line.split_once("] Update state ") {
            match (state.rsplit(' ').next(), last) {
                (Some("InGame"), _) => Stage::LoadingWorld,
                (_, Stage::Disconnected) => continue,
                (Some("QueryGameUpdateCheck"), _) => Stage::Queue,
                (Some("QueryForRemoteConfigClass"), Stage::Queue) => Stage::EnteringWorld,
                (Some("Disconnected"), _) => Stage::Menu,
                _ => continue,
            }
        } else if line.contains("CSystem::Quit") {
            Stage::Closing
        } else if line.contains("OnConnectionFail: Reason: ") {
            Stage::Disconnected
        } else if !matches!(last, Stage::Starting | Stage::Disconnected)
            && line.contains("Loading level NW_Frontend")
        {
            // Back from a world: it asks for a key again.
            Stage::Title
        } else if line.contains("] ConfigureLogin ") {
            login_ready = true;
            continue;
        } else if last == Stage::Starting && login_ready && line.contains("logical processors:") {
            // The last thing it writes before waiting for a key.
            Stage::Title
        } else if matches!(last, Stage::Starting | Stage::Title)
            && line.contains("worlds.override.json")
        {
            Stage::Menu
        } else if last == Stage::LoadingWorld && line.contains("worlds.override.json") {
            // Written as the loading screen goes away: 9 to 15 s after the spawn in 13 launches,
            // and the world was on screen within a second of it.
            Stage::InWorld
        } else {
            continue;
        };
        if next == last || last == Stage::Closing {
            continue;
        }
        if let Some(at) = line.strip_prefix('<').and_then(parse_time) {
            seen.push((next, at));
        }
    }
    seen
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Progress {
    pub stage: Stage,
    /// Time in the current stage.
    pub stage_seconds: u64,
    pub up_seconds: u64,
    /// From launch until the loading screen went away.
    pub seconds_to_world: Option<f64>,
    /// Known only while the world server logs input (`EVERFALL_INPUT_VERBOSE=1`).
    pub moving: Option<bool>,
    /// Why somebody has to look at it: the automatic way in stopped here.
    pub attention: Option<String>,
    /// Where the character stands, as the world server places it for other players.
    pub position: Option<[f32; 2]>,
    #[serde(skip)]
    pub launched_ms: u64,
    /// Every stage since the launch and when it began, in Unix milliseconds.
    #[serde(skip)]
    pub timeline: Vec<(Stage, u64)>,
}

#[expect(
    clippy::cast_precision_loss,
    reason = "counts and times shown to a person; far below 2^23"
)]
pub(crate) fn read(slot: Slot) -> Result<Progress> {
    let (pid, created, run) = client::running(slot)?;
    let now = control::now_ms();
    let log = game_log(slot, created).and_then(|p| fs::read(p).ok());
    let seen = stages(&String::from_utf8_lossy(&log.unwrap_or_default()));
    let mut before = created;
    for (number, (stage, at)) in seen.iter().enumerate() {
        // One marker per change and run: whoever creates it logs the change.
        if fs::File::create_new(run.join(format!("stage-{number}-{stage:?}"))).is_ok() {
            let seconds = |from: u64| at.saturating_sub(from) as f64 / 1000.;
            let text = format!(
                "{}, {:.1} s after launch (step took {:.1} s)",
                stage.text(),
                seconds(created),
                seconds(before)
            );
            control::log_at(slot, *at, &text)?;
        }
        before = *at;
    }
    let place = ports::game(pid)?.and_then(|port| server::place(port, now));
    Ok(Progress {
        stage: seen.last().map_or(Stage::Starting, |s| s.0),
        stage_seconds: now.saturating_sub(before) / 1000,
        up_seconds: now.saturating_sub(created) / 1000,
        seconds_to_world: seen
            .iter()
            .find(|s| s.0 == Stage::InWorld)
            .map(|s| s.1.saturating_sub(created) as f64 / 1000.),
        moving: place.map(|place| place.moving),
        attention: fs::read_to_string(run.join("attention"))
            .ok()
            .and_then(|text| attention(&text, seen.len())),
        position: place.map(|place| place.position),
        launched_ms: created,
        timeline: seen,
    })
}
/// Marks the client as waiting for someone to decide, until the game moves on by itself.
pub(crate) fn set_attention(slot: Slot, why: &str) -> Result<()> {
    let (_, created, run) = client::running(slot)?;
    let text = format!("{}\n{why}", stage_count(slot, created));
    Ok(fs::write(run.join("attention"), text)?)
}

pub(crate) fn clear_attention(slot: Slot) -> Result<()> {
    let (_, _, run) = client::running(slot)?;
    match fs::remove_file(run.join("attention")) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

fn stage_count(slot: Slot, created: u64) -> usize {
    let log = game_log(slot, created).and_then(|p| fs::read(p).ok());
    stages(&String::from_utf8_lossy(&log.unwrap_or_default())).len()
}

/// The reason, unless the game went through another stage after it was written.
fn attention(text: &str, stages: usize) -> Option<String> {
    let (count, why) = text.split_once('\n')?;
    (count.parse() == Ok(stages)).then(|| why.into())
}

#[test]
fn attention_ends_when_the_game_moves_on() {
    assert_eq!(
        attention("2\nAt the menu", 2).as_deref(),
        Some("At the menu")
    );
    assert_eq!(attention("2\nAt the menu", 3), None);
}
/// Unix milliseconds as UTC with seconds precision: `2026-12-22T20:45:07Z`.
pub(crate) fn format_utc(ms: u64) -> String {
    let seconds = ms / 1000;
    let (days, time) = (seconds / 86_400, seconds % 86_400);
    let z = days.cast_signed() + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1;
    }
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        time / 3_600,
        time % 3_600 / 60,
        time % 60
    )
}

/// Log times are UTC: `2026-12-22 20:45:07.848` or `2026-12-22T20:45:07.84Z`.
pub(crate) fn parse_time(text: &str) -> Option<u64> {
    let number = |range: std::ops::Range<usize>| text.get(range)?.parse::<i64>().ok();
    let (y, m, d) = (number(0..4)?, number(5..7)?, number(8..10)?);
    let seconds = number(11..13)? * 3600 + number(14..16)? * 60 + number(17..19)?;
    let millis = text.get(20..23).and_then(|t| t.parse().ok()).unwrap_or(0);
    // Days since 1970 from the civil date.
    let (y, m) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + d - 1 - 719_468;
    u64::try_from((days * 86_400 + seconds) * 1000 + millis).ok()
}

/// Every client is launched with its own log file, archived into its run folder on the next launch.
fn game_log(slot: Slot, created: u64) -> Option<PathBuf> {
    let path = client::game_log(slot);
    let written = fs::metadata(&path).ok()?.modified().ok()?;
    let written = written.duration_since(std::time::UNIX_EPOCH).ok()?;
    (written.as_millis() as u64 >= created).then_some(path)
}

/// A line of the game's log, or of a service's.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Line {
    /// Unknown when the program does not write the time.
    pub at_ms: Option<u64>,
    pub level: String,
    pub text: String,
}

fn parse_line(line: &str) -> Option<Line> {
    let (time, rest) = line.strip_prefix('<')?.split_once(">: [")?;
    let (level, text) = rest.split_once(']')?;
    let text = text.trim_start_matches(':').trim();
    let text = text.strip_prefix("(AZCore): ").unwrap_or(text);
    Some(Line {
        at_ms: Some(parse_time(time)?),
        level: level.into(),
        text: text.into(),
    })
}

/// The newest lines of the client's own game log.
pub(crate) fn game_lines(slot: Slot, count: usize) -> Result<Vec<Line>> {
    let (_, created, _) = client::running(slot)?;
    let path = game_log(slot, created).ok_or("This client has no game log yet")?;
    let mut lines: Vec<_> = tail(&path, 48 * 1024)?
        .lines()
        .filter_map(parse_line)
        .collect();
    lines.drain(..lines.len().saturating_sub(count));
    Ok(lines)
}

#[test]
fn log_lines_and_times_are_understood() {
    assert_eq!(format_utc(0), "1970-01-01T00:00:00Z");
    assert_eq!(format_utc(1_797_973_094_719), "2026-12-22T20:58:14Z");
    assert_eq!(parse_time("1970-01-02 00:00:01.500"), Some(86_401_500));
    assert_eq!(
        parse_time("2026-12-22T20:58:14.7197112Z"),
        Some(1_797_973_094_719)
    );
    let line =
        parse_line("<2026-12-22 20:57:49.131>: [Info] (AZCore): [GameConnection] Update").unwrap();
    assert_eq!(
        (line.level.as_str(), line.text.as_str()),
        ("Info", "[GameConnection] Update")
    );
    assert!(parse_line("continued text").is_none());
}

#[test]
fn stages_follow_the_game_log_and_quitting_is_not_a_menu() {
    let log = "\
<2026-12-22 21:17:20.000>: [Info]: Total number of logical processors: 16
<2026-12-22 21:17:29.674>: [Info] (AZCore): [GameConnection] ConfigureLogin MODE_GATEWAY: x
<2026-12-22 21:17:32.467>: [Info]: Total number of logical processors: 16
<2026-12-22 21:24:21.783>: [Info] (AZCore): [CMS] Loading CMS File: a/worlds.override.json
<2026-12-22 21:24:39.221>: [Info] (AZCore): [GameConnection] Update state Disconnected to new state QueryGameUpdateCheck
<2026-12-22 21:24:39.281>: [Info] (AZCore): [GameConnection] Update state QueueGameLogin to new state WaitingForQueuedLogin
<2026-12-22 21:24:57.128>: [Info] (AZCore): [CMS] Loading CMS File: a/worlds.override.json
<2026-12-22 21:24:57.437>: [Info] (AZCore): [GameConnection] Update state WaitingForQueuedLogin to new state QueryForRemoteConfigClass
<2026-12-22 21:24:58.800>: [Info] (AZCore): [GameConnection] Update state WaitingForRemoteConfigClass to new state QueryForRemoteConfigClass
<2026-12-22 21:25:03.876>: [Info] (AZCore): [GameConnection] Update state WaitingForPlayerSpawn to new state InGame
<2026-12-22 21:25:15.700>: [Info] (AZCore): [CMS] Loading CMS File: a/worlds.override.json
<2026-12-22 21:30:00.000>: [Info]: CSystem::Quit invoked from thread 1 (main is 1)
<2026-12-22 21:30:01.000>: [Info] (AZCore): [GameConnection] Update state InGame to new state Disconnected
";
    let seen = stages(log);
    let names: Vec<_> = seen.iter().map(|s| s.0).collect();
    use Stage::*;
    assert_eq!(
        names,
        [
            Title,
            Menu,
            Queue,
            EnteringWorld,
            LoadingWorld,
            InWorld,
            Closing
        ]
    );
    assert_eq!(seen[4].1 - seen[3].1, 6439);
}

#[test]
fn leaving_the_world_leads_back_to_the_title() {
    let log = "\
<2026-12-22 21:00:00.000>: [Info]: ==== Loading level NW_Frontend_NightHaven ====
<2026-12-22 21:00:01.000>: [Info] (AZCore): [GameConnection] Update state WaitingForPlayerSpawn to new state InGame
<2026-12-22 21:00:02.000>: [Info] (AZCore): [GameConnection] Update state WaitingForREPConnection to new state Disconnected
<2026-12-22 21:00:03.000>: [Info]: ==== Loading level NW_Frontend_NightHaven ====
<2026-12-22 21:00:04.000>: [Info] (AZCore): [CMS] Loading CMS File: a/worlds.override.json
";
    let names: Vec<_> = stages(log).iter().map(|s| s.0).collect();
    use Stage::*;
    assert_eq!(names, [LoadingWorld, Menu, Title, Menu]);
}

#[test]
fn a_lost_connection_stays_lost_until_the_game_is_in_a_world() {
    let mut log = "\
<2026-12-22 21:00:01.000>: [Info] (AZCore): [GameConnection] Update state WaitingForPlayerSpawn to new state InGame
<2026-12-22 21:57:39.492>: [Info]: [ERROR] Game: JavelinGame::OnConnectionFail: Reason: Errors::connection_rep_registration_timeout {}
<2026-12-22 21:57:39.506>: [Info] (AZCore): [GameConnection] Update state WaitingForREPConnection to new state Disconnected
<2026-12-22 22:20:21.976>: [Info]: ==== Loading level NW_Frontend_NightHaven ====
<2026-12-22 22:25:04.202>: [Info] (AZCore): [GameConnection] Update state Disconnected to new state QueryGameUpdateCheck
"
    .to_owned();
    let names = |log: &str| stages(log).iter().map(|s| s.0).collect::<Vec<_>>();
    use Stage::*;
    assert_eq!(names(&log), [LoadingWorld, Disconnected]);
    log += "<2026-12-22 22:26:00.000>: [Info] (AZCore): [GameConnection] Update state WaitingForPlayerSpawn to new state InGame\n";
    assert_eq!(names(&log), [LoadingWorld, Disconnected, LoadingWorld]);
}
