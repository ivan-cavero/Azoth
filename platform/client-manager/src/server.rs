//! What the world server's log tells: its lines without the packet chatter, and where each
//! connected player stands.
use crate::{
    character::{self, Character},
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
    /// True when the line is the server body's feet, not the input camera approximation.
    #[serde(skip)]
    pub from_body: bool,
}

impl Place {
    /// Nobody knows whether the character still stands there.
    pub(crate) fn is_old(&self, now: u64) -> bool {
        now.saturating_sub(self.at_ms) > FRESH_MS
    }

    /// Reads an `input: verbose` camera or a `movement-place` body line.
    fn read(line: &str, at_ms: u64) -> Option<Self> {
        let number = |name| field(line, name)?.parse::<f32>().ok();
        let (yaw, pitch) = (number(" yaw=")?, number(" pitch=")?);
        let position = if line.contains("movement-place: ") {
            [number(" x=")?, number(" y=")?]
        } else {
            feet([number(" x=")?, number(" y=")?], yaw, pitch)
        };
        Some(Self {
            at_ms,
            position,
            yaw,
            pitch,
            moving: field(line, " state=")? == "moving",
            from_body: line.contains("movement-place: "),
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

/// What the server's movement policy says about one connection.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct Movement {
    /// Who owns the position: `client` or `server`, as the log names it.
    pub authority: Option<String>,
    pub samples: Option<u32>,
    pub adopted: Option<u32>,
    pub held_claims: Option<u32>,
    pub violations: Option<u32>,
    pub stream_flowing: Option<bool>,
    pub pending: Option<u32>,
    pub dropped: Option<u32>,
    pub dropped_nonmonotonic: Option<u32>,
    /// The newest `movement-decision` action.
    pub action: Option<String>,
    /// The reason that decision gave, with its spaces.
    pub reason: Option<String>,
    /// How long the load gate took to become ready.
    pub ready_after_ms: Option<u32>,
    pub ready_observations: Option<u32>,
    /// Newest movement line read for this player.
    pub at_ms: Option<u64>,
}

/// One connection to the world server and the character behind it.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct Player {
    pub port: u16,
    pub client: Option<Slot>,
    /// Unknown when it connected before the part of the log that was read.
    pub connected_ms: Option<u64>,
    /// Newest line read for this peer, in Unix milliseconds.
    pub last_ms: Option<u64>,
    pub actor: Option<String>,
    /// The UUID the client registered as; the server logs it once per session.
    pub character_id: Option<String>,
    /// The server logs a name only when another player comes near.
    pub name: Option<String>,
    /// How many other players the server shows to this one.
    pub sees: Option<u32>,
    pub place: Option<Place>,
    /// Height of the feet, as another client was shown it.
    pub height: Option<f32>,
    /// The motion another client was last shown.
    pub motion: Option<String>,
    /// When a remote-actor line last named this player's actor.
    pub remote_at_ms: Option<u64>,
    /// Where the server keeps the character while it rejects what the client says.
    pub held: Option<[f32; 2]>,
    /// The movement policy's last summary and decision.
    pub movement: Movement,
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

/// The text after `name` up to `end`, for reasons that contain spaces.
fn until<'a>(line: &'a str, name: &str, end: &str) -> Option<&'a str> {
    let rest = line.split_once(name)?.1;
    Some(rest.split_once(end).map_or(rest, |(value, _)| value))
}

fn number<T: std::str::FromStr>(line: &str, name: &str) -> Option<T> {
    field(line, name)?.parse().ok()
}

fn boolean(line: &str, name: &str) -> Option<bool> {
    match field(line, name)? {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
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

/// Local game ports owned exclusively by each running client: where the world log names it.
fn exclusive_ports() -> HashMap<u16, Slot> {
    SLOTS
        .into_iter()
        .filter_map(|slot| {
            let pid = client::pid(slot).ok()?;
            let port = ports::game_exclusive(pid).ok().flatten()?;
            Some((port, slot))
        })
        .collect()
}

/// The characters in a world log, tied to clients by the port each client owns.
///
/// Every server run starts with its own listening line; players from an older run
/// left in the same text are forgotten there. The newest registration for a port
/// after its last Connected is the one the server answered.
fn characters(text: &str, ports: &HashMap<u16, Slot>) -> Vec<(Slot, Character)> {
    let mut log = Follower {
        ports: ports.clone(),
        ..Follower::default()
    };
    log.accept(text);
    log.players
        .values()
        .filter_map(|player| {
            let slot = *ports.get(&player.port)?;
            let id = player.character_id.as_deref()?;
            Some((slot, Character::from_registered(id, player.name.as_deref())))
        })
        .collect()
}

/// Check `slot` against the world log and the other live clients.
fn resolve_entered(
    slot: Slot,
    ports: &HashMap<u16, Slot>,
    text: &str,
) -> std::result::Result<character::Verified, String> {
    let Some(port) = ports
        .iter()
        .find_map(|(port, owner)| (*owner == slot).then_some(*port))
    else {
        return Err(format!(
            "character: cannot tell which game port client {slot} uses (missing, multiple, or shared)"
        ));
    };
    let live = characters(text, ports);
    let Some(actual) = live
        .iter()
        .find_map(|(owner, character)| (*owner == slot).then(|| character.clone()))
    else {
        return Err(format!(
            "character: cannot tell what character client {slot} entered as: no registration answered line for peer port {port}"
        ));
    };
    character::verify(slot, actual, &live)
}

/// What the server registered for `slot`; a duplicate is an error, a different
/// character is a warning.
pub(crate) fn entered_character(slot: Slot) -> Result<character::Verified> {
    let ports = exclusive_ports();
    let log_path = path();
    let text = fs::read_to_string(&log_path).map_err(|error| {
        format!(
            "character: cannot read world log {}: {error}",
            log_path.display()
        )
    })?;
    resolve_entered(slot, &ports, &text).map_err(Into::into)
}

/// The character of `slot` in the world now, for `efm status`; unknown is None.
pub(crate) fn character_of(slot: Slot) -> Option<Character> {
    let ports = exclusive_ports();
    let text = fs::read_to_string(path()).ok()?;
    characters(&text, &ports)
        .into_iter()
        .find_map(|(owner, character)| (owner == slot).then_some(character))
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
    let read = |line: &str| -> Option<(u64, Place)> {
        let at = parse_time(line.strip_prefix('[')?)?;
        (now.abs_diff(at) < FRESH_MS)
            .then(|| Place::read(line, at))
            .flatten()
            .map(|place| (at, place))
    };
    // The body's own place wins over the camera approximation while it is fresh.
    let body = text
        .lines()
        .rev()
        .filter(|l| l.ends_with(&peer) && l.contains("movement-place: "))
        .find_map(read);
    body.map(|(_, place)| place).or_else(|| {
        text.lines()
            .rev()
            .filter(|l| l.ends_with(&peer) && l.contains(" yaw="))
            .find_map(|line| read(line).map(|(_, place)| place))
    })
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
            if port.is_none() && body.starts_with("everfall-worldd listening on ") {
                // A new server run in the same log: nobody from the old run is connected.
                self.players.clear();
                self.radius = None;
            }
            let news = port.and_then(|port| self.hear(port, at_ms, body));
            if let Some(port) = port
                && let Some(player) = self.players.get_mut(&port)
            {
                player.last_ms = Some(at_ms);
            }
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
    #[expect(
        clippy::too_many_lines,
        reason = "one branch per family of world log lines"
    )]
    fn hear(&mut self, port: u16, at_ms: u64, body: &str) -> Option<String> {
        if body.starts_with("input: verbose") || body.starts_with("movement-place: ") {
            let place = Place::read(body, at_ms)?;
            let player = self.players.entry(port).or_insert_with(|| Player {
                port,
                ..Player::default()
            });
            // Once the body line is fresh, the camera approximation must not overwrite it.
            if !place.from_body
                && player.place.is_some_and(|before| {
                    before.from_body && at_ms.saturating_sub(before.at_ms) < 2_500
                })
            {
                return None;
            }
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
        } else if let Some(rest) = body.strip_prefix("remote-actor ") {
            self.hear_remote(rest, at_ms);
        } else if let Some(player) = self.players.get_mut(&port) {
            if let Some(actor) = body.strip_prefix("session actor=") {
                player.actor = (actor != "(none)").then(|| actor.to_owned());
            } else if let Some(rest) = body.strip_prefix("registration answered: character_id=") {
                let id = rest.split(' ').next().filter(|id| *id != "(none)");
                player.character_id = id.map(str::to_owned);
            } else if body.starts_with("aoi: ") {
                player.sees = field(body, " ready_actors=").and_then(|n| n.parse().ok());
                self.radius = field(body, " radius=").and_then(|n| n.parse().ok());
            } else if body.starts_with("movement-ready: ") {
                let movement = &mut player.movement;
                movement.ready_after_ms = number(body, " after_ms=");
                movement.ready_observations = number(body, " observations=");
                movement.at_ms = Some(at_ms);
            } else if body.starts_with("movement-simulation-summary: ") {
                let movement = &mut player.movement;
                if let Some(value) = field(body, " authority=") {
                    movement.authority = Some(value.to_owned());
                }
                if let Some(value) = number(body, " samples=") {
                    movement.samples = Some(value);
                }
                if let Some(value) = number(body, " adopted=") {
                    movement.adopted = Some(value);
                }
                if let Some(value) = number(body, " held=") {
                    movement.held_claims = Some(value);
                }
                if let Some(value) = number(body, " violations=") {
                    movement.violations = Some(value);
                }
                if let Some(value) = boolean(body, " stream_flowing=") {
                    movement.stream_flowing = Some(value);
                }
                if let Some(value) = number(body, " pending=") {
                    movement.pending = Some(value);
                }
                if let Some(value) = number(body, " dropped=") {
                    movement.dropped = Some(value);
                }
                if let Some(value) = number(body, " dropped_nonmonotonic=") {
                    movement.dropped_nonmonotonic = Some(value);
                }
                movement.at_ms = Some(at_ms);
            } else if body.starts_with("movement-decision: ") {
                let movement = &mut player.movement;
                movement.action = field(body, " action=").map(str::to_owned);
                movement.reason = until(body, " reason=", " violations=").map(str::to_owned);
                if let Some(value) = number(body, " violations=") {
                    movement.violations = Some(value);
                }
                if let Some(value) = boolean(body, " stream_flowing=") {
                    movement.stream_flowing = Some(value);
                }
                movement.at_ms = Some(at_ms);
                if movement.action.as_deref() == Some("accept") {
                    player.held = None;
                }
            } else if body.starts_with("movement-live: ") {
                let movement = &mut player.movement;
                if let Some(value) = field(body, " authority=") {
                    movement.authority = Some(value.to_owned());
                }
                movement.at_ms = Some(at_ms);
            } else if body.starts_with("movement-held: ") || body.starts_with("movement-desync: ") {
                // Both name a camera, as the client's input does.
                let camera = point(body, " position=").or_else(|| point(body, " truth="));
                let looking = player.place.map_or((0., 0.), |p| (p.yaw, p.pitch));
                player.held = camera.map(|camera| feet(camera, looking.0, looking.1));
                if let Some(value) = number(body, " violations=") {
                    player.movement.violations = Some(value);
                }
                player.movement.at_ms = Some(at_ms);
            }
        }
        None
    }

    /// Takes what a line on one observer says about another player's actor.
    fn hear_remote(&mut self, rest: &str, at_ms: u64) {
        let Some((kind, rest)) = rest.split_once(' ') else {
            return;
        };
        let Some(rest) = rest.strip_prefix("actor=") else {
            return;
        };
        let (actor, fields) = rest.split_once(' ').unwrap_or((rest, ""));
        match kind {
            "enter" => {
                let name = fields
                    .split_once(" name=")
                    .map(|(_, name)| name.trim())
                    .filter(|name| !name.is_empty());
                let height = number(fields, " z=");
                if name.is_none() && height.is_none() {
                    return;
                }
                for player in self.players.values_mut() {
                    if player.actor.as_deref() == Some(actor) {
                        if let Some(name) = name {
                            player.name = Some(name.to_owned());
                        }
                        if let Some(height) = height {
                            player.height = Some(height);
                        }
                        player.remote_at_ms = Some(at_ms);
                    }
                }
            }
            "move" => {
                let Some(height) = number(fields, " z=") else {
                    return;
                };
                for player in self.players.values_mut() {
                    if player.actor.as_deref() == Some(actor) {
                        player.height = Some(height);
                        player.remote_at_ms = Some(at_ms);
                    }
                }
            }
            "motion" => {
                let Some(motion) = fields
                    .strip_prefix("motion=")
                    .map(str::trim)
                    .filter(|motion| !motion.is_empty())
                else {
                    return;
                };
                for player in self.players.values_mut() {
                    if player.actor.as_deref() == Some(actor) {
                        player.motion = Some(motion.to_owned());
                        player.remote_at_ms = Some(at_ms);
                    }
                }
            }
            _ => {}
        }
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
    fn a_movement_place_line_is_already_the_body_not_the_camera() {
        let text = said(
            27000,
            15,
            "movement-place: x=10.2500 y=20.5000 z=87.500 yaw=0.5000 pitch=0.0000 state=idle",
        );
        let now = 1_797_973_095_000;
        let place = newest(&text, 27000, now).expect("a fresh place");
        assert!(close(place.position, [10.25, 20.5]));
        assert!(!place.moving);
        assert!((place.yaw - 0.5).abs() < 1e-5);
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
        assert_eq!(a.height, Some(3.0));
        assert!(b.remote_at_ms.is_none());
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

    #[test]
    fn a_remote_view_fills_height_motion_and_the_character_id() {
        let mut log = Follower::default();
        log.accept(
            &[
                said(27000, 1, "Connected"),
                said(27000, 1, "session actor=aa"),
                said(
                    27000,
                    1,
                    "registration answered: character_id=11111111-1111-1111-1111-111111111111 - the client should now pass WaitingForREPConnection",
                ),
                said(27001, 2, "Connected"),
                said(27001, 2, "session actor=bb"),
                said(
                    27001,
                    3,
                    "remote-actor enter actor=aa x=1.0 y=2.0 z=87.489 name=Azoth_Dev",
                ),
                said(27001, 4, "remote-actor move actor=aa x=1.0 y=2.0 z=87.600"),
                said(27001, 5, "remote-actor motion actor=aa motion=Run"),
            ]
            .concat(),
        );
        let world = log.world();
        let a = world
            .players
            .iter()
            .find(|player| player.port == 27000)
            .expect("player A");
        assert_eq!(
            a.character_id.as_deref(),
            Some("11111111-1111-1111-1111-111111111111")
        );
        assert_eq!(a.name.as_deref(), Some("Azoth_Dev"));
        assert_eq!(a.height, Some(87.6));
        assert_eq!(a.motion.as_deref(), Some("Run"));
        assert_eq!(a.remote_at_ms, parse_time("2026-12-22T20:58:05.719Z"));
        assert_eq!(a.last_ms, parse_time("2026-12-22T20:58:01.719Z"));
        let b = world
            .players
            .iter()
            .find(|player| player.port == 27001)
            .expect("player B");
        assert_eq!(b.character_id, None);
        assert_eq!(b.height, None);
        assert_eq!(b.motion, None);
        assert_eq!(b.remote_at_ms, None);
    }

    #[test]
    fn movement_lines_fill_authority_counters_and_decisions() {
        let mut log = Follower::default();
        log.accept(
            &[
                said(27000, 1, "Connected"),
                said(
                    27000,
                    2,
                    "movement-ready: after_ms=9720 observations=148 position=(9341.434, 2790.103) source=channel-1 position marker",
                ),
                said(
                    27000,
                    3,
                    "movement-simulation-summary: position=(9341.441, 2790.110) authority=client samples=201 adopted=201 held=0 violations=2 stream_flowing=true pending=1 dropped=3 dropped_nonmonotonic=4",
                ),
                said(
                    27000,
                    4,
                    "movement-decision: action=hold reason=teleport from the server's position: 84.775 u violations=2 divergence_u=84.775 stream_flowing=false",
                ),
                said(
                    27000,
                    5,
                    "movement-decision: action=accept reason=recovered after 3 plausible claims; stream resumed violations=2 divergence_u=0.000 stream_flowing=true",
                ),
            ]
            .concat(),
        );
        let movement = &log.world().players[0].movement;
        assert_eq!(movement.ready_after_ms, Some(9_720));
        assert_eq!(movement.ready_observations, Some(148));
        assert_eq!(movement.authority.as_deref(), Some("client"));
        assert_eq!(movement.samples, Some(201));
        assert_eq!(movement.adopted, Some(201));
        assert_eq!(movement.held_claims, Some(0));
        assert_eq!(movement.violations, Some(2));
        assert_eq!(movement.stream_flowing, Some(true));
        assert_eq!(movement.pending, Some(1));
        assert_eq!(movement.dropped, Some(3));
        assert_eq!(movement.dropped_nonmonotonic, Some(4));
        assert_eq!(movement.action.as_deref(), Some("accept"));
        assert_eq!(
            movement.reason.as_deref(),
            Some("recovered after 3 plausible claims; stream resumed")
        );
        assert_eq!(movement.at_ms, parse_time("2026-12-22T20:58:05.719Z"));
    }
    fn listening() -> String {
        "[2026-12-22T20:57:00.000Z] everfall-worldd listening on 127.0.0.1:9000 (DTLS 1.2)\n".into()
    }

    fn registration(port: u16, second: u32, id: &str) -> String {
        said(
            port,
            second,
            &format!(
                "registration answered: character_id={id} - the client should now pass WaitingForREPConnection"
            ),
        )
    }

    fn character(id: &str) -> Character {
        Character::from_registered(id, None)
    }

    #[test]
    fn two_entries_close_together_are_tied_by_each_clients_port() {
        let char1 = "11111111-1111-1111-1111-111111111111";
        let char2 = "0a3b7422-70d3-439f-838b-90f1e1971e2a";
        let ports = HashMap::from([(27000, SLOTS[0]), (27001, SLOTS[1])]);
        // B and A connect and register in the same second, B's lines first.
        let text = [
            listening(),
            said(27001, 1, "Connected"),
            said(27001, 1, "session actor=bb"),
            said(27000, 1, "Connected"),
            said(27000, 1, "session actor=aa"),
            registration(27001, 2, char2),
            registration(27000, 2, char1),
            said(
                27000,
                2,
                "remote-actor enter actor=bb x=1.0 y=2.0 z=87.5 name=Azoth_Dev_2",
            ),
        ]
        .concat();
        assert_eq!(
            resolve_entered(SLOTS[0], &ports, &text).map(|verified| verified.character),
            Ok(character(char1))
        );
        assert_eq!(
            resolve_entered(SLOTS[1], &ports, &text).map(|verified| verified.character),
            Ok(character(char2))
        );
    }

    #[test]
    fn an_old_log_from_a_previous_run_does_not_hold_the_character() {
        let char1 = "11111111-1111-1111-1111-111111111111";
        let char2 = "0a3b7422-70d3-439f-838b-90f1e1971e2a";
        let ports = HashMap::from([(27000, SLOTS[0]), (27001, SLOTS[1])]);
        // Old run had both clients; new run so far has only A registered.
        let text = [
            listening(),
            said(27000, 1, "Connected"),
            said(27000, 1, "session actor=aa"),
            registration(27000, 2, char2),
            said(27001, 1, "Connected"),
            said(27001, 1, "session actor=bb"),
            registration(27001, 2, char1),
            "[2026-12-22T20:58:00.000Z] everfall-worldd listening on 127.0.0.1:9000\n".into(),
            said(27000, 1, "Connected"),
            said(27000, 1, "session actor=aa"),
            registration(27000, 2, char1),
        ]
        .concat();
        assert_eq!(
            resolve_entered(SLOTS[0], &ports, &text).map(|verified| verified.character),
            Ok(character(char1))
        );
        let error = resolve_entered(SLOTS[1], &ports, &text).expect_err("B has not registered");
        assert!(error.contains("client B"), "{error}");
        assert!(
            error.contains("no registration answered line for peer port 27001"),
            "{error}"
        );
    }

    #[test]
    fn both_clients_on_the_same_character_is_reported_with_both_names() {
        let char1 = "11111111-1111-1111-1111-111111111111";
        let ports = HashMap::from([(27000, SLOTS[0]), (27001, SLOTS[1])]);
        let text = [
            listening(),
            said(27000, 1, "Connected"),
            said(27001, 1, "Connected"),
            registration(27000, 2, char1),
            registration(27001, 2, char1),
        ]
        .concat();
        let error_a = resolve_entered(SLOTS[0], &ports, &text).expect_err("A also sees B");
        assert!(
            error_a.contains("duplicate character: client A entered as Azoth_Dev"),
            "{error_a}"
        );
        assert!(
            error_a.contains("client B is already in the world"),
            "{error_a}"
        );
        let error = resolve_entered(SLOTS[1], &ports, &text).expect_err("B got A's character");
        assert!(error.contains("client B entered as Azoth_Dev"), "{error}");
        assert!(error.contains("expected to be Azoth_Dev_2"), "{error}");
        assert!(
            error.contains("client A is already in the world"),
            "{error}"
        );
    }

    #[test]
    fn an_untied_port_or_missing_registration_says_so() {
        let char1 = "11111111-1111-1111-1111-111111111111";
        let ports = HashMap::from([(27000, SLOTS[0])]);
        let error = resolve_entered(SLOTS[1], &ports, &listening()).expect_err("no port");
        assert!(
            error.contains("cannot tell which game port client B uses"),
            "{error}"
        );
        let ports = HashMap::from([(27000, SLOTS[0]), (27001, SLOTS[1])]);
        let text = [
            listening(),
            said(27000, 1, "Connected"),
            registration(27000, 2, char1),
        ]
        .concat();
        let error = resolve_entered(SLOTS[1], &ports, &text).expect_err("no line");
        assert!(
            error.contains("cannot tell what character client B entered as"),
            "{error}"
        );
    }
    #[test]
    fn duplicate_rule_closing_old_client_still_reports_new_clients_mismatch() {
        let char1 = "11111111-1111-1111-1111-111111111111";
        let ports = HashMap::from([(27000, SLOTS[0]), (27001, SLOTS[1])]);
        // New server rule: B takes A's character and A is closed before B's registration line.
        let text = [
            listening(),
            said(27000, 1, "Connected"),
            said(27000, 1, "session actor=aa"),
            registration(27000, 2, char1),
            said(27001, 1, "Connected"),
            said(27001, 1, "session actor=bb"),
            said(
                27000,
                3,
                "Closed: duplicate-character new_peer=127.0.0.1:27001 transport_closed=true",
            ),
            registration(27001, 3, char1),
        ]
        .concat();
        let verified = resolve_entered(SLOTS[1], &ports, &text).expect("mismatch warns");
        assert_eq!(verified.character.id, char1);
        let warning = verified.warning.expect("mismatch warning");
        assert!(
            warning.contains("client B entered as Azoth_Dev"),
            "{warning}"
        );
        assert!(warning.contains("expected to be Azoth_Dev_2"), "{warning}");
        assert!(
            warning.contains("that is client A's character"),
            "{warning}"
        );
    }

    #[test]
    fn reconnect_same_or_new_port_and_menu_reentry_use_only_current_registration() {
        let char1 = "11111111-1111-1111-1111-111111111111";
        let char2 = "0a3b7422-70d3-439f-838b-90f1e1971e2a";

        // Same port reconnect and menu return: Closed/close_notify then Connected resets B.
        for close in [
            "Closed: control close generation=1 transport_removed=true",
            "close_notify",
        ] {
            let ports = HashMap::from([(27001, SLOTS[1])]);
            let text = [
                listening(),
                said(27001, 1, "Connected"),
                said(27001, 1, "session actor=bb"),
                registration(27001, 2, char1),
                said(27001, 3, close),
                said(27001, 4, "Connected"),
                said(27001, 4, "session actor=bb"),
                registration(27001, 5, char2),
            ]
            .concat();
            let verified = resolve_entered(SLOTS[1], &ports, &text).expect("current character");
            assert_eq!(verified.character.id, char2, "{close}");
            assert_eq!(verified.warning, None, "{close}");
        }

        // Another port: old port lines are ignored because only the current port maps to B.
        let ports = HashMap::from([(27001, SLOTS[1])]);
        let text = [
            listening(),
            said(27000, 1, "Connected"),
            said(27000, 1, "session actor=bb"),
            registration(27000, 2, char1),
            said(27001, 3, "Connected"),
            said(27001, 3, "session actor=bb"),
            registration(27001, 4, char2),
        ]
        .concat();
        let verified = resolve_entered(SLOTS[1], &ports, &text).expect("new port character");
        assert_eq!(verified.character.id, char2);
        assert_eq!(verified.warning, None);
    }

    #[test]
    fn a_created_or_chosen_character_warns_but_does_not_fail() {
        let char1 = "11111111-1111-1111-1111-111111111111";
        let created = "44444444-4444-4444-8444-444444444444";
        let ports = HashMap::from([(27000, SLOTS[0]), (27001, SLOTS[1])]);
        let text = [
            listening(),
            said(27000, 1, "Connected"),
            said(27000, 1, "session actor=aa"),
            registration(27000, 2, char1),
            said(27001, 1, "Connected"),
            said(27001, 1, "session actor=bb"),
            registration(27001, 2, created),
        ]
        .concat();
        let verified = resolve_entered(SLOTS[1], &ports, &text).expect("chosen character warns");
        assert_eq!(verified.character.id, created);
        assert_eq!(verified.character.name, "Unknown");
        let warning = verified.warning.expect("warning text");
        assert!(warning.contains("client B entered as Unknown"), "{warning}");
        assert!(warning.contains("expected to be Azoth_Dev_2"), "{warning}");
    }
}
