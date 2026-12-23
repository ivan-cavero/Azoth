//! The world server's log without its packet chatter, and when each client starts and stops walking.
use crate::{
    client::{self, Result, SLOTS, Slot},
    control::tail,
    input,
    progress::parse_time,
};
use serde::Serialize;
use std::{
    collections::{HashMap, VecDeque},
    fs,
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
};

const KEEP: usize = 300;
/// How far back a new reader looks. The server writes about 50 KB per second.
const BACKLOG: u64 = 8 * 1024 * 1024;
/// Written many times per second, or repeated without news.
const CHATTER: [&str; 14] = [
    "input: payload",
    "resent:",
    "flight sent",
    "ladder sent",
    "datagram received",
    "application data",
    "inbound datagram",
    "record ",
    "rep reply sent",
    "no carrier reply",
    "input: verbose",
    "aoi:",
    "movement-simulation-summary",
    "world-state",
];

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Line {
    pub at_ms: u64,
    pub client: Option<Slot>,
    pub text: String,
}

pub(crate) fn path() -> PathBuf {
    // A server started by hand can name its log here; `ef.py dev` uses the default.
    fs::read_to_string(client::sessions().join("world-log")).map_or_else(
        |_| client::sessions().join("../logs/world.log"),
        |t| t.trim().into(),
    )
}

/// Local game ports of the running clients: how the server names them.
pub(crate) fn ports() -> HashMap<u16, Slot> {
    SLOTS
        .into_iter()
        .filter_map(|slot| Some((input::port(client::pid(slot).ok()?).ok()??, slot)))
        .collect()
}

/// Walking state and position from the server's newest line about this port.
pub(crate) fn position(port: u16, now: u64) -> Option<(bool, [f32; 2])> {
    newest(&tail(&path(), 128 * 1024).ok()?, port, now)
}

fn newest(text: &str, port: u16, now: u64) -> Option<(bool, [f32; 2])> {
    let peer = format!("(peer 127.0.0.1:{port})");
    let line = text
        .lines()
        .rev()
        .find(|l| l.ends_with(&peer) && l.contains(" yaw="))?;
    let at = parse_time(line.strip_prefix('[')?)?;
    (now.abs_diff(at) < 3000).then(|| walking(line)).flatten()
}

fn walking(line: &str) -> Option<(bool, [f32; 2])> {
    let field = |name: &str| line.split_once(name)?.1.split(' ').next();
    let position = [field(" x=")?.parse().ok()?, field(" y=")?.parse().ok()?];
    Some((field(" state=")? == "moving", position))
}

/// Follows the log, reading only what was added since the last call.
#[derive(Default)]
pub(crate) struct Follower {
    path: PathBuf,
    offset: u64,
    moving: HashMap<u16, bool>,
    pub lines: VecDeque<Line>,
}

impl Follower {
    pub(crate) fn read(&mut self) -> Result<()> {
        let path = path();
        let mut file = fs::File::open(&path)?;
        let size = file.metadata()?.len();
        if path != self.path || size < self.offset {
            *self = Self {
                offset: size.saturating_sub(BACKLOG),
                path,
                ..Self::default()
            };
        }
        file.seek(SeekFrom::Start(self.offset))?;
        let mut data = Vec::new();
        file.take(size - self.offset).read_to_end(&mut data)?;
        // A line still being written is left for the next call.
        let end = data.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
        self.offset += end as u64;
        self.accept(&String::from_utf8_lossy(&data[..end]), &ports());
        Ok(())
    }

    fn accept(&mut self, text: &str, ports: &HashMap<u16, Slot>) {
        for line in text.lines() {
            let Some((at_ms, rest)) = line
                .strip_prefix('[')
                .and_then(|l| l.split_once("] "))
                .and_then(|(time, rest)| Some((parse_time(time)?, rest)))
            else {
                continue;
            };
            let (body, port) = match rest.rsplit_once(" (peer 127.0.0.1:") {
                Some((body, port)) => (body, port.trim_end_matches(')').parse().ok()),
                None => (rest, None),
            };
            let text = if body.starts_with("input: verbose") {
                let (Some(port), Some((moving, [x, y]))) = (port, walking(body)) else {
                    continue;
                };
                let before = self.moving.insert(port, moving).unwrap_or(false);
                if before == moving {
                    continue;
                }
                let verb = if moving { "Started walking" } else { "Stopped" };
                format!("{verb} at {x:.0}, {y:.0}")
            } else if CHATTER.iter().any(|c| body.trim_start().starts_with(c)) {
                continue;
            } else {
                body.trim().to_owned()
            };
            if self.lines.len() == KEEP {
                self.lines.pop_front();
            }
            self.lines.push_back(Line {
                at_ms,
                client: port.and_then(|p| ports.get(&p).copied()),
                text,
            });
        }
    }
}

#[test]
fn position_belongs_to_the_right_client_and_expires() {
    let text = "cut line\n[2026-12-22T20:58:14.719Z] input: verbose state=moving len=1 x=1.5 y=-2.0 yaw=0 pitch=0 (peer 127.0.0.1:27000)\n[2026-12-22T20:58:14.719Z] input: verbose state=idle len=1 x=3.0 y=4.0 yaw=0 pitch=0 (peer 127.0.0.1:27001)\n";
    let now = 1_797_973_095_000;
    assert_eq!(newest(text, 27000, now), Some((true, [1.5, -2.0])));
    assert_eq!(newest(text, 27001, now), Some((false, [3.0, 4.0])));
    assert_eq!(newest(text, 27002, now), None);
    assert_eq!(newest(text, 27000, now + 60_000), None);
}

#[test]
fn chatter_is_dropped_and_walking_is_reported_once() {
    let walk = |state: &str| {
        format!(
            "[2026-12-22T20:58:14.7Z] input: verbose state={state} len=1 x=1.5 y=2.0 yaw=0 (peer 127.0.0.1:27001)\n"
        )
    };
    let text = [
        "[2026-12-22T20:58:14.7Z] ladder sent: 5 bytes (peer 127.0.0.1:27001)\n",
        "[2026-12-22T20:58:14.7Z]     record 0: channel 3 (peer 127.0.0.1:27001)\n",
        "[2026-12-22T20:58:14.7Z] Connected (peer 127.0.0.1:27001)\n",
        &walk("idle"),
        &walk("moving"),
        &walk("moving"),
        &walk("idle"),
        "[2026-12-22T20:58:14.7Z] world tick summary: ticks=1\n",
    ]
    .concat();
    let mut log = Follower::default();
    log.accept(&text, &HashMap::from([(27001, SLOTS[1])]));
    let seen: Vec<_> = log
        .lines
        .iter()
        .map(|l| (l.client, l.text.as_str()))
        .collect();
    let b = Some(SLOTS[1]);
    assert_eq!(
        seen,
        [
            (b, "Connected"),
            (b, "Started walking at 2, 2"),
            (b, "Stopped at 2, 2"),
            (None, "world tick summary: ticks=1"),
        ]
    );
}
