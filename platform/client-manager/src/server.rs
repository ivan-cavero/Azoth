//! What the world server's log tells: its lines without the packet chatter, and where each
//! connected player stands.
use crate::{
    client::{self, Result, SLOTS, Slot},
    control::tail,
    ports,
    progress::parse_time,
};
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    fs,
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
    time::{Duration, Instant},
};

const KEEP: usize = 1000;
/// Where a reader of the newest lines starts. The server writes about 50 KB per second.
const BACKLOG: u64 = 8 * 1024 * 1024;
/// Read at once: a server that runs for days leaves gigabytes.
const CHUNK: u64 = 8 * 1024 * 1024;
/// Enough of the first line to tell one run of the server from the next.
const HEAD: u64 = 64;
/// A player heard longer ago than this stands nobody knows where. The server drops it after 30 s.
const FRESH_MS: u64 = 3000;
/// How much of a player's path is kept.
const TRAIL_MS: u64 = 10 * 60 * 1000;
/// Units between two points of a path.
const TRAIL_STEP: f32 = 0.5;
/// Written many times per second, or repeated without news.
const CHATTER: [&str; 15] = [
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
    "remote-actor move",
];

/// Worth reading only when somebody asks for every line.
const DETAILS: [&str; 8] = [
    "input:",
    "journal:",
    "movement-ready",
    "movement-decision",
    "movement-live",
    "time answered",
    "time reply sent",
    "world tick summary",
];

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Line {
    pub at_ms: u64,
    pub client: Option<Slot>,
    /// The connection it is about. A client that closed is known only by this.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    pub text: String,
}

/// Whether the line is worth reading without being asked for.
pub(crate) fn is_main(line: &Line) -> bool {
    !DETAILS.iter().any(|kind| line.text.starts_with(kind))
}

/// Where a player's character stands, from the newest input its client sent.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub(crate) struct Place {
    pub at_ms: u64,
    pub position: [f32; 2],
    /// Where the camera looks, in radians: 0 is +y and it grows towards -x.
    pub yaw: f32,
    pub pitch: f32,
    pub moving: bool,
}

impl Place {
    /// Nobody knows whether the character still stands there.
    pub(crate) fn is_old(&self, now: u64) -> bool {
        now.saturating_sub(self.at_ms) > FRESH_MS
    }

    /// Reads an `input: verbose` line.
    fn read(line: &str, at_ms: u64) -> Option<Self> {
        let number = |name| field(line, name)?.parse::<f32>().ok();
        let (yaw, pitch) = (number(" yaw=")?, number(" pitch=")?);
        Some(Self {
            at_ms,
            position: feet([number(" x=")?, number(" y=")?], yaw, pitch),
            yaw,
            pitch,
            moving: field(line, " state=")? == "moving",
        })
    }
}

/// One point of a player's path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Step {
    pub at_ms: u64,
    pub position: [f32; 2],
    /// Nobody walked here from the point before: a teleport, or time without news.
    pub jump: bool,
}

/// One connection to the world server and the character behind it.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct Player {
    pub port: u16,
    pub client: Option<Slot>,
    /// Unknown when it connected before the part of the log that was read.
    pub connected_ms: Option<u64>,
    pub actor: Option<String>,
    /// The server logs a name only when another player comes near.
    pub name: Option<String>,
    /// How many other players the server shows to this one.
    pub sees: Option<u32>,
    pub place: Option<Place>,
    /// Where the server keeps the character while it rejects what the client says.
    pub held: Option<[f32; 2]>,
    /// The path of the last `TRAIL_MS`, oldest point first.
    #[serde(skip)]
    pub trail: VecDeque<Step>,
}

impl Player {
    fn stand(&mut self, place: Place) {
        let moved = |from: [f32; 2]| distance(from, place.position);
        // Faster than anything walks or rides, so the way between both points is unknown.
        let jump = self.place.is_none_or(|before| {
            let since = place.at_ms.saturating_sub(before.at_ms);
            #[expect(clippy::cast_precision_loss, reason = "a gap of hours is still a gap")]
            let seconds = since as f32 / 1000.;
            seconds > 5. || moved(before.position) > 2. + 20. * seconds
        });
        let far = |last: &Step| moved(last.position) >= TRAIL_STEP;
        if self.trail.back().is_none_or(far) {
            self.trail.push_back(Step {
                at_ms: place.at_ms,
                position: place.position,
                jump,
            });
        }
        let oldest = place.at_ms.saturating_sub(TRAIL_MS);
        while self.trail.front().is_some_and(|step| step.at_ms < oldest) {
            self.trail.pop_front();
        }
        self.place = Some(place);
    }
}

/// The server as the window shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct World {
    pub lines: Vec<Line>,
    pub players: Vec<Player>,
    /// How far apart two players still see each other, as the server logs it.
    pub radius: Option<f32>,
}

pub(crate) fn distance([ax, ay]: [f32; 2], [bx, by]: [f32; 2]) -> f32 {
    (ax - bx).hypot(ay - by)
}

/// Where the character stands: the client sends its camera. Measured with a standing player and
/// the normal camera (`finding-2026-12-24-input-position-is-the-camera`). The server places
/// players for each other with the same rule.
fn feet([x, y]: [f32; 2], yaw: f32, pitch: f32) -> [f32; 2] {
    const AHEAD: f32 = 3.;
    const RIGHT: f32 = 0.5;
    let (sin, cos) = yaw.sin_cos();
    let ahead = AHEAD * pitch.cos();
    [x - ahead * sin - RIGHT * cos, y + ahead * cos - RIGHT * sin]
}

/// The word after `name` in a log line.
fn field<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    line.split_once(name)?.1.split(' ').next()
}

/// The point after `name`, written as `name(1.5, 2.0)`.
fn point(line: &str, name: &str) -> Option<[f32; 2]> {
    let (x, rest) = line
        .split_once(name)?
        .1
        .strip_prefix('(')?
        .split_once(", ")?;
    Some([x.parse().ok()?, rest.split_once(')')?.0.parse().ok()?])
}

pub(crate) fn path() -> PathBuf {
    // `efm services start` names its log here; so can a server started by hand.
    fs::read_to_string(client::sessions().join("world-log")).map_or_else(
        |_| client::sessions().join("../logs/world.log"),
        |t| t.trim().into(),
    )
}

/// Local game ports of the running clients: how the server names them.
fn client_ports() -> HashMap<u16, Slot> {
    SLOTS
        .into_iter()
        .filter_map(|slot| Some((ports::game(client::pid(slot).ok()?).ok()??, slot)))
        .collect()
}

/// Where the player on this port stands now, from the server's newest line about it.
pub(crate) fn place(port: u16, now: u64) -> Option<Place> {
    newest(&tail(&path(), 128 * 1024).ok()?, port, now)
}

fn newest(text: &str, port: u16, now: u64) -> Option<Place> {
    let peer = format!("(peer 127.0.0.1:{port})");
    let line = text
        .lines()
        .rev()
        .find(|l| l.ends_with(&peer) && l.contains(" yaw="))?;
    let at = parse_time(line.strip_prefix('[')?)?;
    (now.abs_diff(at) < FRESH_MS)
        .then(|| Place::read(line, at))
        .flatten()
}

/// Follows the log, reading only what was added since the last call.
#[derive(Default)]
pub(crate) struct Follower {
    whole: bool,
    head: Vec<u8>,
    offset: u64,
    ports: HashMap<u16, Slot>,
    asked: Option<Instant>,
    pub lines: VecDeque<Line>,
    players: BTreeMap<u16, Player>,
    radius: Option<f32>,
}

impl Follower {
    /// Reads from the start of the log: who is connected may have been said hours ago.
    pub(crate) fn whole() -> Self {
        Self {
            whole: true,
            ..Self::default()
        }
    }

    pub(crate) fn world(&self) -> World {
        World {
            lines: self.lines.iter().cloned().collect(),
            players: self.players.values().cloned().collect(),
            radius: self.radius,
        }
    }

    pub(crate) fn read(&mut self) -> Result<()> {
        let mut file = fs::File::open(path())?;
        let size = file.metadata()?.len();
        let mut head = Vec::new();
        file.by_ref().take(HEAD).read_to_end(&mut head)?;
        // The server started again and writes a new log under the same name.
        if head != self.head || size < self.offset {
            *self = Self {
                whole: self.whole,
                head,
                offset: if self.whole {
                    0
                } else {
                    size.saturating_sub(BACKLOG)
                },
                ..Self::default()
            };
        }
        if self
            .asked
            .is_none_or(|at| at.elapsed() >= Duration::from_secs(1))
        {
            (self.ports, self.asked) = (client_ports(), Some(Instant::now()));
        }
        let mut data = Vec::new();
        while self.offset < size {
            file.seek(SeekFrom::Start(self.offset))?;
            data.clear();
            file.by_ref()
                .take((size - self.offset).min(CHUNK))
                .read_to_end(&mut data)?;
            // A line still being written is left for the next call.
            let Some(end) = data.iter().rposition(|b| *b == b'\n') else {
                break;
            };
            self.offset += end as u64 + 1;
            self.accept(&String::from_utf8_lossy(&data[..=end]));
        }
        for player in self.players.values_mut() {
            // A game that just closed stays connected until the server notices.
            player.client = self.ports.get(&player.port).copied().or(player.client);
        }
        Ok(())
    }

    fn accept(&mut self, text: &str) {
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
            let news = port.and_then(|port| self.hear(port, at_ms, body));
            let text = match news {
                Some(news) => news,
                None if CHATTER.iter().any(|c| body.trim_start().starts_with(c)) => continue,
                None => body.trim().to_owned(),
            };
            if self.lines.len() == KEEP {
                self.lines.pop_front();
            }
            self.lines.push_back(Line {
                at_ms,
                client: port.and_then(|p| self.ports.get(&p).copied()),
                port,
                text,
            });
        }
    }

    /// Takes what a line says about a player. The answer is news worth its own line: it started
    /// or stopped walking.
    fn hear(&mut self, port: u16, at_ms: u64, body: &str) -> Option<String> {
        if body.starts_with("input: verbose") {
            let place = Place::read(body, at_ms)?;
            let player = self.players.entry(port).or_insert_with(|| Player {
                port,
                ..Player::default()
            });
            let was_moving = player.place.is_some_and(|before| before.moving);
            player.stand(place);
            let verb = if place.moving {
                "Started walking"
            } else {
                "Stopped"
            };
            let [x, y] = place.position;
            return (was_moving != place.moving).then(|| format!("{verb} at {x:.0}, {y:.0}"));
        }
        if body == "Connected" {
            let player = Player {
                port,
                connected_ms: Some(at_ms),
                ..Player::default()
            };
            self.players.insert(port, player);
        } else if body == "close_notify"
            || body.starts_with("Closed: ")
            || body.starts_with("movement-disconnect: ")
        {
            self.players.remove(&port);
        } else if let Some(rest) = body.strip_prefix("remote-actor enter actor=") {
            let (actor, name) = (rest.split(' ').next()?, rest.split_once(" name=")?.1);
            for player in self.players.values_mut() {
                if player.actor.as_deref() == Some(actor) {
                    player.name = Some(name.to_owned());
                }
            }
        } else if let Some(player) = self.players.get_mut(&port) {
            if let Some(actor) = body.strip_prefix("session actor=") {
                player.actor = (actor != "(none)").then(|| actor.to_owned());
            } else if body.starts_with("aoi: ") {
                player.sees = field(body, " ready_actors=").and_then(|n| n.parse().ok());
                self.radius = field(body, " radius=").and_then(|n| n.parse().ok());
            } else if body.starts_with("movement-held: ") || body.starts_with("movement-desync: ") {
                // Both name a camera, as the client's input does.
                let camera = point(body, " position=").or_else(|| point(body, " truth="));
                let looking = player.place.map_or((0., 0.), |p| (p.yaw, p.pitch));
                player.held = camera.map(|camera| feet(camera, looking.0, looking.1));
            } else if body.starts_with("movement-decision: action=accept") {
                player.held = None;
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(port: u16, second: u32, body: &str) -> String {
        format!("[2026-12-22T20:58:{second:02}.719Z] {body} (peer 127.0.0.1:{port})\n")
    }

    /// The client looks along +y, so its camera is 3 units behind and half a unit to the right.
    fn input(port: u16, second: u32, state: &str, [x, y]: [f32; 2]) -> String {
        let (x, y) = (x + 0.5, y - 3.);
        said(
            port,
            second,
            &format!("input: verbose state={state} len=1 x={x} y={y} yaw=0 pitch=0 dx=0"),
        )
    }

    fn close([ax, ay]: [f32; 2], [bx, by]: [f32; 2]) -> bool {
        (ax - bx).abs() < 0.01 && (ay - by).abs() < 0.01
    }

    #[test]
    fn a_character_stands_where_the_server_puts_it() {
        // Client B on 2026-12-24: the camera it sent, and where the server showed it to client A.
        let camera = [9341.871, 2789.203];
        assert!(close(feet(camera, -2.6885, 0.), [9343.634, 2786.725]));
        assert!(close(feet([0.5, -3.], 0., 0.), [0., 0.]));
    }

    #[test]
    fn a_place_belongs_to_the_right_client_and_expires() {
        let text = [
            "cut line\n",
            &input(27000, 14, "moving", [1.5, -2.]),
            &input(27001, 14, "idle", [3., 4.]),
        ]
        .concat();
        let now = 1_797_973_095_000;
        let at = |port, now| newest(&text, port, now).map(|p| (p.moving, p.position));
        assert_eq!(at(27000, now), Some((true, [1.5, -2.])));
        assert_eq!(at(27001, now), Some((false, [3., 4.])));
        assert_eq!(at(27002, now), None);
        assert_eq!(at(27000, now + 60_000), None);
    }

    #[test]
    fn chatter_is_dropped_and_walking_is_reported_once() {
        let text = [
            said(27001, 14, "ladder sent: 5 bytes"),
            said(27001, 14, "    record 0: channel 3"),
            said(27001, 14, "Connected"),
            input(27001, 14, "idle", [2., 2.]),
            input(27001, 14, "moving", [2., 2.]),
            input(27001, 14, "moving", [2., 2.]),
            input(27001, 14, "idle", [2., 2.]),
            said(27001, 14, "remote-actor move actor=aa x=1.0 y=2.0 z=3.0"),
            "[2026-12-22T20:58:14.7Z] world tick summary: ticks=1\n".into(),
        ]
        .concat();
        let mut log = Follower {
            ports: HashMap::from([(27001, SLOTS[1])]),
            ..Follower::default()
        };
        log.accept(&text);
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

    #[test]
    fn players_come_with_their_actor_and_name_and_leave() {
        let mut log = Follower::default();
        log.accept(
            &[
                said(27000, 1, "Connected"),
                said(27000, 1, "session actor=aa"),
                said(27001, 2, "Connected"),
                said(27001, 2, "session actor=bb"),
                input(27000, 3, "idle", [10., 20.]),
                said(
                    27001,
                    4,
                    "remote-actor enter actor=aa x=1.0 y=2.0 z=3.0 name=Azoth Dev",
                ),
                said(27001, 5, "aoi: radius=50 nearby_actors=1 ready_actors=1"),
            ]
            .concat(),
        );
        let world = log.world();
        assert_eq!(world.radius, Some(50.));
        assert_eq!(world.players.len(), 2);
        let (a, b) = (&world.players[0], &world.players[1]);
        assert_eq!(
            (a.actor.as_deref(), a.name.as_deref()),
            (Some("aa"), Some("Azoth Dev"))
        );
        assert_eq!(a.place.map(|p| p.position), Some([10., 20.]));
        assert_eq!((b.actor.as_deref(), b.name.as_deref()), (Some("bb"), None));
        assert_eq!((b.sees, b.place), (Some(1), None));

        // Another character may come back on the same port and actor: nothing is remembered.
        log.accept(
            &[
                said(27000, 8, "Connected"),
                said(27000, 8, "session actor=aa"),
                said(27001, 9, "Closed: silent for 30 s"),
            ]
            .concat(),
        );
        let world = log.world();
        assert_eq!(world.players.len(), 1);
        assert_eq!(
            (&world.players[0].name, world.players[0].place),
            (&None, None)
        );
    }

    #[test]
    fn a_path_has_no_line_where_nobody_walked() {
        let mut log = Follower::default();
        let walk = [
            input(27000, 1, "moving", [0., 0.]),
            input(27000, 1, "moving", [0.1, 0.]),
            input(27000, 2, "moving", [5., 0.]),
            input(27000, 3, "idle", [900., 0.]),
            input(27000, 4, "moving", [905., 0.]),
        ];
        log.accept(&walk.concat());
        let trail = &log.world().players[0].trail;
        let steps: Vec<_> = trail.iter().map(|s| (s.position[0], s.jump)).collect();
        assert_eq!(
            steps,
            [(0., true), (5., false), (900., true), (905., false)]
        );
    }

    #[test]
    fn a_rejected_move_shows_where_the_server_keeps_the_player() {
        let mut log = Follower::default();
        let held = "movement-held: reason=speed 40.761 u/s claim=(9.5, -3.0) position=(0.5, -3.0) violations=1";
        let desync = "movement-desync: error_u=20.0 claim=(9.5, -3.0) truth=(1.5, -3.0)";
        let accept = "movement-decision: action=accept reason=plausible";
        log.accept(
            &[
                said(27000, 1, "Connected"),
                input(27000, 1, "idle", [9., 0.]),
            ]
            .concat(),
        );
        log.accept(&said(27000, 2, held));
        assert_eq!(log.world().players[0].held, Some([0., 0.]));
        log.accept(&said(27000, 2, desync));
        assert_eq!(log.world().players[0].held, Some([1., 0.]));
        log.accept(&said(27000, 3, accept));
        assert_eq!(log.world().players[0].held, None);
    }
}
