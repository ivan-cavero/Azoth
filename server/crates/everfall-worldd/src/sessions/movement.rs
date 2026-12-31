//! Movement claims into each peer's policy, and the deliberate force lever.

use std::net::SocketAddr;

use everfall_world::{
    Body, InputObservation, Look, PlanarPoint, ReceivedRecord, SequenceTable, WeaponKind,
    WorldState,
};

use crate::config::MovementForce;
use crate::terrain::Terrain;

use super::{PeerState, Sessions, feet_from_wire, wire_from_feet};

/// What one movement drain produced across all peers.
#[derive(Debug, Default)]
pub(crate) struct DrainOutcome {
    /// Low-noise event lines tagged with the peer they belong to.
    pub(crate) lines: Vec<(SocketAddr, String)>,
    /// Peers whose correction policy computed `Disconnect` this drain.
    pub(crate) disconnect: Vec<SocketAddr>,
}

impl PeerState {
    /// Move the peer's body with the frames of one input and return its feet, or
    /// `None` for an input without frames. An input that cannot be read gives a line
    /// for the log the first time.
    fn follow(
        &mut self,
        observation: &InputObservation,
        ground: &mut Terrain,
        sequences: &SequenceTable,
        clock_ms: u32,
    ) -> Result<Option<PlanarPoint>, Option<String>> {
        let InputObservation::Movement {
            yaw,
            pitch,
            x,
            y,
            frames,
            ..
        } = observation
        else {
            return Ok(None);
        };
        let frames = match frames {
            Ok(frames) if frames.is_empty() => return Ok(None),
            Ok(frames) => frames,
            Err(error) => {
                let first = !std::mem::replace(&mut self.unread_logged, true);
                return Err(first.then(|| format!("input-frames unread: {error}")));
            }
        };
        let look = Look {
            yaw: *yaw,
            pitch: *pitch,
        };
        let spawn = self
            .spawn
            .unwrap_or_else(|| feet_from_wire(PlanarPoint::new(*x, *y)));
        let (kinds, shields, load) = self
            .player
            .as_ref()
            .and_then(|player| player.outfit.as_ref())
            .map_or(
                (
                    [WeaponKind::Unarmed; 2],
                    [false; 2],
                    everfall_world::EquipLoad::Fast,
                ),
                |outfit| (outfit.weapon_kinds, outfit.takes_shield, outfit.equip_load),
            );
        let body = self
            .body
            .get_or_insert_with(|| Body::new(spawn, look, clock_ms, kinds, shields, load));
        body.observe(frames, clock_ms, sequences, |place| ground.height(place));
        Ok(Some(body.feet()))
    }
}

impl Sessions {
    /// The per-peer movement views recorded for the last drained tick.
    #[must_use]
    pub(crate) fn world_state(&self) -> &WorldState {
        &self.world
    }

    /// Feed the channel-1 observations carried by one datagram to the peer's
    /// movement state, stamped with the driver's monotonic milliseconds.
    ///
    /// Like Python's `_observe_movement_claim` (`rep.py:3410-3422`), at most one
    /// `Movement` claim per datagram becomes a queued claim; later movement
    /// records in the same datagram only feed the load gate. Idle and malformed
    /// records feed the gate and never queue.
    ///
    /// The claim is where the player stands, not the camera the client sent: turning
    /// the camera is not a movement. `clock_ms` is the sessions' own clock.
    pub(crate) fn observe_inputs(
        &mut self,
        peer: SocketAddr,
        records: &[ReceivedRecord],
        at_ms: u64,
        clock_ms: u32,
    ) -> Vec<String> {
        let Some(state) = self.by_peer.get_mut(&peer) else {
            return Vec::new();
        };
        let mut events = Vec::new();
        let mut claimed_movement = false;
        for record in records {
            let Some(observation) = record.input.as_ref() else {
                continue;
            };
            let mut claim = observation.clone();
            if let InputObservation::Movement { x, y, .. } = &mut claim {
                match state.follow(observation, &mut self.ground, &self.sequences, clock_ms) {
                    Ok(Some(feet)) => {
                        let claimed = wire_from_feet(feet);
                        (*x, *y) = (claimed.x, claimed.y);
                    }
                    Ok(None) => {}
                    // The camera is no claim of where the player stands, so the body waits
                    // where it was until an input can be read again.
                    Err(line) => {
                        events.extend(line);
                        events.extend(state.movement.observe_gate(&claim, at_ms));
                        continue;
                    }
                }
                if claimed_movement {
                    events.extend(state.movement.observe_gate(&claim, at_ms));
                    continue;
                }
                claimed_movement = true;
            }
            events.extend(state.movement.observe_input(&claim, at_ms));
        }
        events
    }

    /// Apply the deliberate-provocation lever, globally or to one selected peer.
    ///
    /// A force with `peer: None` targets every connected peer; a force with
    /// `peer: Some(address)` targets only that address. Peers that were forced
    /// by an earlier selector but are excluded now are released; healthy peers
    /// that were never forced are skipped. Removing the force (empty/missing/
    /// invalid file) releases only `forced_peers`. Low-noise activation/change/
    /// release lines are returned per affected peer.
    pub(crate) fn apply_movement_force(
        &mut self,
        forced: Option<MovementForce>,
    ) -> Vec<(SocketAddr, String)> {
        if forced.is_none() && self.forced_peers.is_empty() {
            self.force_engaged = false;
            return Vec::new();
        }
        let mut addresses: Vec<SocketAddr> = self.by_peer.keys().copied().collect();
        addresses.sort_unstable();
        let mut events = Vec::new();
        for peer in addresses {
            let wanted = forced.and_then(|force| force.point_for(peer));
            let active = {
                let Some(state) = self.by_peer.get_mut(&peer) else {
                    continue;
                };
                if wanted.is_none() && !state.movement.is_force_active() {
                    false
                } else {
                    for line in state.movement.apply_movement_force(wanted) {
                        events.push((peer, line));
                    }
                    state.movement.is_force_active()
                }
            };
            if active {
                self.forced_peers.insert(peer);
            } else {
                self.forced_peers.remove(&peer);
            }
        }
        self.force_engaged = !self.forced_peers.is_empty();
        events
    }

    /// Drain every peer's pending movement claims in deterministic peer order.
    ///
    /// Applies the policy's stream-flow state to each peer's `RepSession` when
    /// it changes (`set_player_state_flowing`) and reports peers whose policy
    /// computed `Disconnect`. Removal from `Sessions`, `InputLog` and the DTLS
    /// `Server` is done by the tick driver so a disconnect retires only that
    /// peer.
    pub(crate) fn drain_movement(&mut self, now_ms: u64, clock_ms: u32) -> DrainOutcome {
        let mut addresses: Vec<SocketAddr> = self.by_peer.keys().copied().collect();
        addresses.sort_unstable();
        let mut outcome = DrainOutcome::default();
        for peer in addresses {
            let lines = self.drain_peer(peer, now_ms, clock_ms);
            outcome
                .lines
                .extend(lines.into_iter().map(|line| (peer, line)));
            let Some(state) = self.by_peer.get_mut(&peer) else {
                continue;
            };
            if state.movement.take_disconnect() {
                outcome.disconnect.push(peer);
            }
        }
        outcome
    }

    /// Drain one peer's pending movement claims into the world. Whether the peer has to
    /// go is left for [`Self::drain_movement`].
    pub(super) fn drain_peer(
        &mut self,
        peer: SocketAddr,
        now_ms: u64,
        clock_ms: u32,
    ) -> Vec<String> {
        let Some(state) = self.by_peer.get_mut(&peer) else {
            return Vec::new();
        };
        let mut lines = state.movement.drain(now_ms);
        let flowing = state.movement.stream_should_flow();
        if state.stream_flowing != flowing {
            state.session.set_player_state_flowing(flowing, clock_ms);
            state.stream_flowing = flowing;
        }
        self.world.record(state.id, state.movement.view());
        if let Some(body) = &state.body {
            let feet = body.feet();
            let pose = body.pose();
            let moving = body.is_moving();
            let key = (
                [
                    feet.x.to_bits(),
                    feet.y.to_bits(),
                    body.height().to_bits(),
                    pose.look.yaw.to_bits(),
                    pose.look.pitch.to_bits(),
                ],
                moving,
            );
            if state.reported_place != Some(key)
                || now_ms.saturating_sub(state.reported_at_ms) >= 1_500
            {
                state.reported_place = Some(key);
                state.reported_at_ms = now_ms;
                lines.push(format!(
                    "movement-place: x={:.4} y={:.4} z={:.3} yaw={:.4} pitch={:.4} state={}",
                    feet.x,
                    feet.y,
                    body.height(),
                    pose.look.yaw,
                    pose.look.pitch,
                    if moving { "moving" } else { "idle" }
                ));
            }
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{
        CLOCK_MS, CONNECT_REQUEST, V3_REGISTRATION, a1_claim, answered_replies, hex_bytes,
        movement_record, peer, sessions_with_single_ladder, v3_registration, walking_record,
    };
    use super::*;
    use crate::corpus::post_v3_ladder;
    use crate::sessions::{Outgoing, Pumped, TrialConfig, collect_objectives};
    use everfall_world::{InputAction, InputActions, InputFrame, Motion};

    fn assert_close(actual: f32, expected: f32, tolerance: f32) {
        assert!(
            (actual - expected).abs() <= tolerance,
            "expected {expected}, got {actual}"
        );
    }

    /// A shot fills lists the reader does not know. Its input used to count the camera as a
    /// claim, and twenty of them disconnected the player (measured 2026-12-25).
    #[test]
    fn an_input_that_cannot_be_read_is_no_claim() {
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), None);
        let shooter = peer(27_010);
        sessions.connect(shooter).expect("connect");
        let (x, y) = a1_claim(0);
        sessions.observe_inputs(shooter, &[walking_record(x, y)], 0, CLOCK_MS);
        sessions.drain_movement(0, CLOCK_MS);
        for step in 1..=30_u32 {
            let mut unread = walking_record(x + 40.0, y);
            if let Some(InputObservation::Movement { frames, .. }) = &mut unread.input {
                *frames = Err(everfall_world::WireError::Unexpected {
                    field: "input_frame.hits",
                });
            }
            let at_ms = u64::from(step) * 50;
            let clock_ms = CLOCK_MS + step * 50;
            sessions.observe_inputs(shooter, &[unread], at_ms, clock_ms);
            let outcome = sessions.drain_movement(at_ms, clock_ms);
            assert!(outcome.disconnect.is_empty());
        }
        assert_eq!(sessions.by_peer[&shooter].movement.violations(), 0);
    }

    /// A client that runs ahead, along y, and says nothing for a while.
    struct Runner {
        sessions: Sessions,
        peer: SocketAddr,
        id: u16,
        at_ms: u32,
        /// Where its camera is, which follows it.
        place: (f32, f32),
    }

    impl Runner {
        const STEP: f32 = 0.2555;

        fn new() -> Self {
            let mut runner = Self {
                sessions: sessions_with_single_ladder(TrialConfig::default(), None),
                peer: peer(27_010),
                id: 0,
                at_ms: 0,
                place: a1_claim(0),
            };
            runner.sessions.connect(runner.peer).expect("connect");
            runner.steps(5, 1, 0.0);
            runner
        }

        /// `messages` of them, one each `every` steps of the client.
        fn steps(&mut self, messages: u16, every: u16, speed: f32) {
            for _ in 0..messages {
                self.id = self.id.wrapping_add(every);
                self.at_ms += u32::from(every) * 50;
                self.place.1 += f32::from(every) * speed;
                let mut record = walking_record(self.place.0, self.place.1);
                if let Some(InputObservation::Movement {
                    yaw,
                    frames: Ok(frames),
                    ..
                }) = &mut record.input
                {
                    (*yaw, frames[0].yaw, frames[0].id) = (0.0, 0.0, self.id);
                    if speed <= 0.0 {
                        frames[0].actions = InputActions::NONE;
                    }
                }
                let (at_ms, clock_ms) = (u64::from(self.at_ms), CLOCK_MS + self.at_ms);
                self.sessions
                    .observe_inputs(self.peer, &[record], at_ms, clock_ms);
                self.sessions.drain_movement(at_ms, clock_ms);
            }
        }

        fn y(&self) -> f32 {
            let movement = &self.sessions.by_peer[&self.peer].movement;
            movement.position().expect("a place").y
        }

        fn violations(&self) -> u32 {
            self.sessions.by_peer[&self.peer].movement.violations()
        }
    }

    #[test]
    fn a_leap_after_each_silence_is_refused() {
        let mut runner = Runner::new();
        let start = runner.y();
        for _ in 0..5 {
            runner.steps(1, 11, 45.0 / 11.0);
        }
        let gone = runner.y() - start;
        // Five silences of 550 ms, at the 12 m/s that is the most anyone may go.
        assert!(gone <= 33.0, "{gone}");
        assert!(runner.violations() > 0);
    }

    #[test]
    fn a_cut_a_return_and_a_slow_client_are_no_violation() {
        // It goes on running for the 5 s in which the network is gone.
        let mut runner = Runner::new();
        let behind = runner.y() - runner.place.1;
        for _ in 0..3 {
            runner.steps(40, 1, Runner::STEP);
            runner.steps(1, 100, Runner::STEP);
            runner.steps(40, 1, Runner::STEP);
            runner.steps(60, 1, 0.0);
            let off = runner.y() - runner.place.1 - behind;
            // Only the camera tells where they went, so its distance is the error there can be.
            assert!(off.abs() < 4.0, "{off} m off after the cut");
        }
        assert_eq!(runner.violations(), 0, "a cut of 5 s");

        // After 15 s the session is gone: the player comes back in a new one, at the spawn.
        assert!(runner.sessions.remove(runner.peer));
        (runner.at_ms, runner.place) = (runner.at_ms + 15_000, a1_claim(0));
        runner.sessions.connect(runner.peer).expect("connect again");
        runner.steps(5, 1, 0.0);
        runner.steps(40, 1, Runner::STEP);
        assert_eq!(runner.violations(), 0, "a return after 15 s");

        // Five and one and a half messages a second.
        for every in [4, 13] {
            let mut slow = Runner::new();
            slow.steps(30, every, Runner::STEP);
            slow.steps(30, every, 0.0);
            assert_eq!(slow.violations(), 0, "one message in {every} steps");
        }
    }

    /// One datagram of a client that sends these steps, newest first.
    fn input_datagram(sequence: u16, frames: &[InputFrame]) -> Vec<u8> {
        use everfall_wire::{Compression, Datagram, Envelope, MessageRecord};
        let payload = everfall_sim_client::encode_action_list_input([0xab; 16], frames)
            .expect("the input encodes");
        let record = MessageRecord::new(1, payload)
            .with_sequence(sequence)
            .with_reliable_sequence(0);
        Datagram::new(
            Envelope::new(sequence, Compression::Plaintext),
            vec![record],
        )
        .encode()
        .expect("the datagram encodes")
    }

    /// A registered player who stands under the camera of `usual` with a greatsword.
    fn sessions_with_a_greatsword(player: SocketAddr, usual: &InputFrame) -> Sessions {
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), None);
        sessions.connect(player).expect("connect");
        answered_replies(sessions.on_app_data(player, &hex_bytes(CONNECT_REQUEST), CLOCK_MS));
        answered_replies(sessions.on_app_data(player, &hex_bytes(V3_REGISTRATION), CLOCK_MS));
        sessions.by_peer.get_mut(&player).expect("the peer").body = Some(Body::new(
            feet_from_wire(PlanarPoint::new(usual.camera[0], usual.camera[1])),
            Look {
                yaw: usual.yaw,
                pitch: usual.pitch,
            },
            CLOCK_MS,
            [WeaponKind::Greatsword; 2],
            [false; 2],
            everfall_world::EquipLoad::Fast,
        ));
        sessions
    }

    /// Draw, swing, send `wild` steps in the swing and swing again. "hidden" ones come behind a
    /// usual newest step, which the server also reads by itself.
    fn swing_through(what: &str, usual: InputFrame, wild: [InputFrame; 2]) {
        const DRAWS: u16 = 2;
        const SWINGS: [u16; 2] = [60, 100];
        // In the first swing, and right before the second.
        let is_wild = |step: u16| (64..80).contains(&step) || (84..100).contains(&step);
        let hidden = what.starts_with("hidden");
        let player = peer(27_010);
        let mut sessions = sessions_with_a_greatsword(player, &usual);
        let mut frames: Vec<InputFrame> = Vec::new();
        let mut held = None;
        let mut swings = 0;
        for step in 1..=140_u16 {
            let mut two = if !is_wild(step) {
                [usual; 2]
            } else if hidden {
                [wild[usize::from(step % 2)], usual]
            } else {
                wild
            };
            if step == DRAWS {
                two[1].actions = InputActions::of(&[InputAction::FirstWeapon]);
            } else if SWINGS.contains(&step) {
                two[1].actions = InputActions::of(&[InputAction::AttackPressed]);
            }
            for (id, frame) in (step * 2..).zip(two) {
                frames.insert(0, InputFrame { id, ..frame });
            }
            // A message repeats the frames of the ones before it.
            frames.truncate(5);
            let refused = frames
                .iter()
                .any(|frame| is_wild(frame.id / 2) && (!hidden || frame.id.is_multiple_of(2)));
            let (at_ms, clock_ms) = (u64::from(step) * 100, CLOCK_MS + u32::from(step) * 100);
            let datagram = input_datagram(20 + step, &frames);
            let answered = sessions.on_app_data(player, &datagram, clock_ms);
            assert!(matches!(answered, Outgoing::Answered { .. }), "{what}");
            let Outgoing::Answered { answer, .. } = answered else {
                return;
            };
            let input = answer.records.iter().find_map(|got| got.input.as_ref());
            let is_read = matches!(
                input,
                Some(InputObservation::Movement { frames: Ok(read), .. }) if read.len() == frames.len()
            );
            assert_eq!(is_read, !refused, "{what}: step {step} {input:?}");
            sessions.observe_inputs(player, &answer.records, at_ms, clock_ms);
            let gone = sessions.drain_movement(at_ms, clock_ms).disconnect;
            assert!(gone.is_empty(), "{what}: step {step}");
            let body = sessions.by_peer[&player].body.as_ref().expect("a body");
            let now = (body.feet(), body.height(), body.pose().motion);
            let swinging = matches!(now.2, Motion::WindUp(_) | Motion::Strike(_));
            if refused {
                assert_eq!(held, Some(now), "{what}: step {step}");
            } else {
                assert!(swinging || step != 63, "{what}: {now:?}");
                let began = held.is_none_or(|held| held.2 == Motion::Idle);
                swings += u8::from(swinging && began);
                held = Some(now);
            }
        }
        assert_eq!(swings, 2, "{what}: the player goes on");
        assert_eq!(sessions.by_peer[&player].movement.violations(), 0, "{what}");
    }

    /// Frames whose bytes are right and whose numbers no client has. Two such yaws in a swing
    /// used to stop the server.
    #[test]
    fn a_datagram_with_a_wild_look_or_place_is_refused_and_the_player_stays() {
        let (x, y) = a1_claim(0);
        let usual = InputFrame {
            id: 0,
            actions: InputActions::NONE,
            yaw: 0.5,
            pitch: 0.1,
            camera: [x, y, 87.5],
            velocity: [0.0; 3],
        };
        let look = |yaw, pitch| InputFrame {
            yaw,
            pitch,
            ..usual
        };
        let camera = |x, y| InputFrame {
            camera: [x, y, 87.5],
            ..usual
        };
        let yaws = [look(3e38, 0.1), look(-3e38, 0.1)];
        swing_through("yaw", usual, yaws);
        swing_through("hidden yaw", usual, yaws);
        let pitches = [look(0.5, 1e9), look(0.5, f32::NAN)];
        swing_through("pitch", usual, pitches);
        let places = [camera(3e38, y), camera(x, -3e38)];
        swing_through("place", usual, places);
        swing_through("hidden place", usual, places);
    }

    /// As a client that sends anything the reader lets through, and what it does not.
    #[test]
    fn no_frames_stop_the_sessions_or_leave_a_player_nowhere() {
        let mut state = 0x2545_f491_u32;
        let mut random = move || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state
        };
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), None);
        let player = peer(27_010);
        let (x, y) = a1_claim(0);
        for step in 0..20_000_u32 {
            if !sessions.contains_peer(player) {
                sessions.connect(player).expect("connect");
            }
            let mut record = walking_record(x, y);
            if let Some(InputObservation::Movement {
                frames: Ok(frames), ..
            }) = &mut record.input
            {
                let mut number = |usual: f32| match random() % 30 {
                    0 => f32::from_bits(random()),
                    1 => 3e38,
                    2 => -3e38,
                    part => usual + f32::from(part as u8) * 0.1,
                };
                let frame = &mut frames[0];
                (frame.yaw, frame.pitch) = (number(-1.5), number(-1.5));
                frame.camera = [number(x), number(y), number(87.5)];
                frame.velocity = [number(0.0), number(0.0), number(0.0)];
                frame.id = frame.id.wrapping_add((random() % 3) as u16);
            }
            let clock_ms = CLOCK_MS.wrapping_add(step * 50);
            let at_ms = u64::from(step) * 50;
            sessions.observe_inputs(player, &[record], at_ms, clock_ms);
            for gone in sessions.drain_movement(at_ms, clock_ms).disconnect {
                sessions.remove(gone);
            }
            if let Some(body) = sessions.by_peer.get(&player).and_then(|s| s.body.as_ref()) {
                let place = [body.feet().x, body.feet().y, body.height()];
                assert!(
                    place.iter().all(|part| part.abs() < 1e5),
                    "step {step}: {place:?}"
                );
            }
        }
    }

    /// The body knows how fast a player runs and takes the rest for the camera's own movement.
    /// That must not hide a client that claims to be faster, or elsewhere.
    #[test]
    fn a_forged_run_and_a_forged_leap_are_refused() {
        const FASTEST: f32 = 12.0;
        const STEP_S: f32 = 0.05;
        // The camera looks along y with a yaw of 0, and the key is the one ahead.
        for (what, (east, north), leaps) in [
            ("fast ahead", (0.0, 1.5), false),
            ("fast aside", (1.5, 0.0), false),
            ("leap ahead", (0.0, 60.0), true),
            ("leap aside", (60.0, 0.0), true),
        ] {
            let mut sessions = sessions_with_single_ladder(TrialConfig::default(), None);
            let cheat = peer(27_010);
            sessions.connect(cheat).expect("connect");
            let (x, y) = a1_claim(0);
            let mut start = None;
            for step in 0..=60_u16 {
                let gone = match (step, leaps) {
                    (0..=20, _) => 0.0,
                    (_, true) => 1.0,
                    (_, false) => f32::from(step - 20),
                };
                let record = walking_record(x + east * gone, y + north * gone);
                let at_ms = u64::from(step) * 50;
                let clock_ms = CLOCK_MS + u32::from(step) * 50;
                sessions.observe_inputs(cheat, &[record], at_ms, clock_ms);
                sessions.drain_movement(at_ms, clock_ms);
                let movement = &sessions.by_peer[&cheat].movement;
                let place = movement.position().expect("a place");
                let first = *start.get_or_insert(place);
                let went = (place.x - first.x).hypot(place.y - first.y);
                let most = FASTEST * STEP_S * f32::from(step) + 1.0;
                assert!(went <= most, "{what}: {went} after {step} steps");
            }
            let movement = &sessions.by_peer[&cheat].movement;
            assert!(movement.violations() > 0, "{what}");
        }
    }

    #[test]
    fn two_peers_keep_independent_movement_state_and_remove_isolates() {
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), None);
        let peer_a = peer(27_010);
        let peer_b = peer(27_011);
        sessions.connect(peer_a).expect("connect A");
        sessions.connect(peer_b).expect("connect B");

        // A walks the real A1 trajectory: 91 samples at 20 Hz, 22.9939 u.
        let start_x = 9341.434_f32;
        let start_y = 2790.1025_f32;
        let end_x = 9351.501_f32;
        let end_y = 2769.4297_f32;
        for i in 0..=90_u32 {
            let fraction = f64::from(i) / 90.0;
            let x =
                (f64::from(start_x) + (f64::from(end_x) - f64::from(start_x)) * fraction) as f32;
            let y =
                (f64::from(start_y) + (f64::from(end_y) - f64::from(start_y)) * fraction) as f32;
            let at_ms = u64::from(i) * 50;
            sessions.observe_inputs(peer_a, &[movement_record(x, y)], at_ms, CLOCK_MS);
            let drained = sessions.drain_movement(at_ms, at_ms as u32);
            assert!(drained.lines.iter().all(|(peer, _)| *peer == peer_a));
        }

        // B stands at (0, 0), then insists on a 900 u teleport 20 times.
        let ready = sessions.observe_inputs(peer_b, &[movement_record(0.0, 0.0)], 0, CLOCK_MS);
        assert_eq!(ready.len(), 1, "movement-ready for B");
        let _ = sessions.drain_movement(0, 0);
        let mut b_lines = Vec::new();
        for i in 0..20_u64 {
            let at_ms = 50 + i * 50;
            sessions.observe_inputs(peer_b, &[movement_record(0.0, 900.0)], at_ms, CLOCK_MS);
            for (peer, line) in sessions.drain_movement(at_ms, at_ms as u32).lines {
                if peer == peer_b {
                    b_lines.push(line);
                }
            }
        }

        let a = &sessions.by_peer[&peer_a].movement;
        assert_eq!(a.violations(), 0);
        assert_eq!(a.authority(), everfall_world::Authority::Client);
        let a_position = a.position().expect("A position");
        assert_close(a_position.x, end_x, 1e-3);
        assert_close(a_position.y, end_y, 1e-3);
        assert!(a.stream_should_flow());

        let b = &sessions.by_peer[&peer_b].movement;
        assert_eq!(b.violations(), 20);
        assert_eq!(
            b.position(),
            Some(everfall_world::PlanarPoint::new(0.0, 0.0))
        );
        assert!(!b.stream_should_flow());
        assert_eq!(
            b.last_action(),
            Some(everfall_world::CorrectionAction::Disconnect)
        );
        assert!(b_lines.iter().any(|line| line.starts_with("movement-held")));
        assert!(
            b_lines
                .iter()
                .any(|line| line.starts_with("movement-desync"))
        );
        assert!(
            b_lines
                .iter()
                .any(|line| line.contains("action=disconnect"))
        );

        // Queue one pending A claim, then retire A: B is untouched.
        sessions.observe_inputs(peer_a, &[movement_record(end_x, end_y)], 5000, CLOCK_MS);
        assert_eq!(sessions.by_peer[&peer_a].movement.pending_len(), 1);
        let b_position = sessions.by_peer[&peer_b].movement.position();
        let b_violations = sessions.by_peer[&peer_b].movement.violations();
        assert!(sessions.remove(peer_a));
        assert!(!sessions.remove(peer_a));
        assert!(!sessions.by_peer.contains_key(&peer_a));
        assert!(
            sessions
                .observe_inputs(peer_a, &[movement_record(0.0, 0.0)], 5000, CLOCK_MS)
                .is_empty()
        );
        let after = sessions.drain_movement(10_000, 10_000);
        assert!(after.lines.iter().all(|(peer, _)| *peer == peer_b));
        assert_eq!(sessions.by_peer[&peer_b].movement.position(), b_position);
        assert_eq!(
            sessions.by_peer[&peer_b].movement.violations(),
            b_violations
        );
    }

    #[test]
    fn two_movement_records_in_one_datagram_adopt_only_the_first() {
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), None);
        let peer_addr = peer(27_030);
        sessions.connect(peer_addr).expect("connect");
        let records = [movement_record(10.0, 10.0), movement_record(30.0, 30.0)];
        let events = sessions.observe_inputs(peer_addr, &records, 0, CLOCK_MS);
        assert_eq!(
            events
                .iter()
                .filter(|line| line.starts_with("movement-ready"))
                .count(),
            1
        );
        let movement = &sessions.by_peer[&peer_addr].movement;
        assert_eq!(movement.pending_len(), 1, "only one claim queued");
        assert_eq!(
            movement.dropped_nonmonotonic(),
            0,
            "the second record never becomes a claim"
        );
        let _ = sessions.drain_movement(0, 0);
        let movement = &sessions.by_peer[&peer_addr].movement;
        assert_eq!(
            movement.position(),
            Some(everfall_world::PlanarPoint::new(10.0, 10.0))
        );
        assert_eq!(movement.samples(), 1);
        assert_eq!(movement.violations(), 0);
    }

    #[test]
    fn drain_movement_orders_peers_deterministically() {
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), None);
        let peer_a = peer(27_020);
        let peer_b = peer(27_021);
        sessions.connect(peer_a).expect("connect A");
        sessions.connect(peer_b).expect("connect B");
        sessions.observe_inputs(peer_b, &[movement_record(2.0, 2.0)], 0, CLOCK_MS);
        sessions.observe_inputs(peer_a, &[movement_record(1.0, 1.0)], 0, CLOCK_MS);
        let outcome = sessions.drain_movement(0, 0);
        let peers: Vec<SocketAddr> = outcome.lines.iter().map(|(peer, _)| *peer).collect();
        let mut sorted = peers.clone();
        sorted.sort_unstable();
        assert_eq!(peers, sorted);
        assert!(peers.contains(&peer_a));
        assert!(peers.contains(&peer_b));
    }

    #[test]
    fn draining_movement_does_not_change_pacing_journal_time_acks_or_stream_bytes() {
        let trial = TrialConfig {
            actors: vec![[0x44; 16]],
            catalog: vec![0xaa, 0xbb],
        };
        let ladder = post_v3_ladder(Some([0x44; 16])).expect("ladder loads");
        let mut a = sessions_with_single_ladder(trial.clone(), Some(ladder.clone()));
        let mut b = sessions_with_single_ladder(trial, Some(ladder));
        let peer_addr = peer(27_012);
        for sessions in [&mut a, &mut b] {
            sessions.connect(peer_addr).expect("connect");
            let flight = answered_replies(sessions.on_app_data(
                peer_addr,
                &hex_bytes(CONNECT_REQUEST),
                CLOCK_MS,
            ));
            assert_eq!(flight.len(), 1);
            let registration = answered_replies(sessions.on_app_data(
                peer_addr,
                &hex_bytes(V3_REGISTRATION),
                CLOCK_MS + 100,
            ));
            assert_eq!(registration.len(), 2);
        }

        // Both peers start seeded from the shared spawn wire position. Only A
        // receives a movement observation, drained by the world tick; B keeps
        // its seed untouched.
        let b_seed = b.by_peer[&peer_addr].movement.position();
        assert!(b_seed.is_some(), "both peers are seeded from the spawn");
        let ready = a.observe_inputs(
            peer_addr,
            &[movement_record(9341.434, 2790.1025)],
            1000,
            CLOCK_MS,
        );
        assert_eq!(ready.len(), 1);
        let mut stats = crate::tick::TickStats::new();
        let disconnected = crate::tick::world_tick(0, 0, &mut stats, &mut a, 1000, 1000, None);
        assert!(disconnected.is_empty());
        assert!(a.by_peer[&peer_addr].movement.position().is_some());
        assert_eq!(b.by_peer[&peer_addr].movement.position(), b_seed);
        assert_eq!(a.by_peer[&peer_addr].movement.samples(), 1);
        let a_id = a.by_peer[&peer_addr].id;
        assert_eq!(a.world_state().len(), 1);
        assert!(
            a.world_state()
                .peer(a_id)
                .is_some_and(|view| view.samples == 1 && view.violations == 0)
        );
        let b_id = b.by_peer[&peer_addr].id;
        assert_eq!(b.world_state().len(), 1);
        assert!(
            b.world_state()
                .peer(b_id)
                .is_some_and(|view| view.position == b_seed && view.samples == 0)
        );

        let now = CLOCK_MS + 500;
        assert_eq!(a.wait_ms(now), b.wait_ms(now));
        let tracked = |sessions: &Sessions| {
            sessions.by_peer[&peer_addr]
                .session
                .tracked_objectives()
                .map(collect_objectives)
        };
        assert_eq!(tracked(&a), tracked(&b));
        assert_eq!(
            a.answer_time(peer_addr, 0x1111, 123_456_789, now)
                .expect("time reply A"),
            b.answer_time(peer_addr, 0x1111, 123_456_789, now)
                .expect("time reply B")
        );
        let out_a = answered_replies(a.on_app_data(peer_addr, &hex_bytes(CONNECT_REQUEST), now));
        let out_b = answered_replies(b.on_app_data(peer_addr, &hex_bytes(CONNECT_REQUEST), now));
        assert_eq!(out_a, out_b, "ACK/reply bytes unchanged by movement drain");

        let pumped_a = format!("{:?}", a.pump(now));
        let pumped_b = format!("{:?}", b.pump(now));
        assert_eq!(pumped_a, pumped_b, "ladder/pump pacing bytes unchanged");
        assert_ne!(pumped_a, "[]", "the ladder was armed for both peers");
    }

    #[test]
    fn connect_seeds_each_peer_from_spawn_wire_and_walk_a1_stays_plausible() {
        let ladder = post_v3_ladder(None).expect("ladder loads");
        let seed = ladder
            .spawn_position_wire()
            .expect("spawn position readable");
        assert_close(seed.x, 9341.441, 2e-3);
        assert_close(seed.y, 2790.1104, 2e-3);
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), Some(ladder));
        let peer_a = peer(27_031);
        let peer_b = peer(27_032);
        sessions.connect(peer_a).expect("connect A");
        sessions.connect(peer_b).expect("connect B");
        for peer_addr in [peer_a, peer_b] {
            let movement = &sessions.by_peer[&peer_addr].movement;
            assert_eq!(movement.position(), Some(seed));
            assert_eq!(movement.authority(), everfall_world::Authority::Held);
            assert_eq!(movement.violations(), 0);
        }

        let mut stats = crate::tick::TickStats::new();
        let clock = CLOCK_MS + 500;
        let start_x = 9341.434_f32;
        let start_y = 2790.1025_f32;
        let end_x = 9351.501_f32;
        let end_y = 2769.4297_f32;
        for i in 0..=90_u32 {
            let fraction = f64::from(i) / 90.0;
            let x =
                (f64::from(start_x) + (f64::from(end_x) - f64::from(start_x)) * fraction) as f32;
            let y =
                (f64::from(start_y) + (f64::from(end_y) - f64::from(start_y)) * fraction) as f32;
            let at_ms = u64::from(i) * 50;
            sessions.observe_inputs(peer_a, &[movement_record(x, y)], at_ms, CLOCK_MS);
            let disconnected = crate::tick::world_tick(
                u64::from(i),
                0,
                &mut stats,
                &mut sessions,
                at_ms,
                clock,
                None,
            );
            assert!(disconnected.is_empty());
        }
        let a = &sessions.by_peer[&peer_a].movement;
        assert_eq!(a.violations(), 0);
        assert_eq!(a.authority(), everfall_world::Authority::Client);
        let a_position = a.position().expect("A position");
        assert_close(a_position.x, end_x, 1e-3);
        assert_close(a_position.y, end_y, 1e-3);

        // B's first claim is a 900 u teleport from its own seed: refused, seed
        // retained and counted, while A is untouched.
        sessions.observe_inputs(
            peer_b,
            &[movement_record(seed.x, seed.y + 900.0)],
            0,
            CLOCK_MS,
        );
        let disconnected =
            crate::tick::world_tick(100, 0, &mut stats, &mut sessions, 0, clock, None);
        assert!(disconnected.is_empty());
        let b = &sessions.by_peer[&peer_b].movement;
        assert_eq!(b.violations(), 1);
        assert_eq!(b.position(), Some(seed));
        assert_eq!(b.authority(), everfall_world::Authority::Held);
        let a = &sessions.by_peer[&peer_a].movement;
        assert_eq!(a.violations(), 0);
        assert_eq!(a.position(), Some(a_position));
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one deterministic scenario walks freeze, recovery, re-freeze and disconnect across two peers"
    )]
    fn world_tick_pauses_resumes_and_disconnects_only_the_offender() {
        let ladder = post_v3_ladder(None).expect("ladder loads");
        let seed = ladder
            .spawn_position_wire()
            .expect("spawn position readable");
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), Some(ladder));
        let healthy = peer(27_040);
        let offender = peer(27_041);
        sessions.connect(healthy).expect("connect healthy");
        sessions.connect(offender).expect("connect offender");
        for (peer_addr, instance) in [(healthy, 1_i64), (offender, 2)] {
            let flight = answered_replies(sessions.on_app_data(
                peer_addr,
                &hex_bytes(CONNECT_REQUEST),
                CLOCK_MS,
            ));
            assert_eq!(flight.len(), 1);
            let character = everfall_identity::character_for_instance(Some(instance));
            let registration = answered_replies(sessions.on_app_data(
                peer_addr,
                &v3_registration(&character),
                CLOCK_MS + 100,
            ));
            assert_eq!(registration.len(), 2);
        }
        let clock = CLOCK_MS + 500;
        let mut stats = crate::tick::TickStats::new();

        // Healthy peer walks the real A1 trajectory: position advances, stream flows.
        let start_x = 9341.434_f32;
        let start_y = 2790.1025_f32;
        let end_x = 9351.501_f32;
        let end_y = 2769.4297_f32;
        for i in 0..=90_u32 {
            let fraction = f64::from(i) / 90.0;
            let x =
                (f64::from(start_x) + (f64::from(end_x) - f64::from(start_x)) * fraction) as f32;
            let y =
                (f64::from(start_y) + (f64::from(end_y) - f64::from(start_y)) * fraction) as f32;
            let at_ms = u64::from(i) * 50;
            sessions.observe_inputs(healthy, &[movement_record(x, y)], at_ms, CLOCK_MS);
            let disconnected = crate::tick::world_tick(
                u64::from(i),
                0,
                &mut stats,
                &mut sessions,
                at_ms,
                clock,
                None,
            );
            assert!(disconnected.is_empty());
        }
        let a_position = sessions.by_peer[&healthy]
            .movement
            .position()
            .expect("healthy position");
        assert_eq!(sessions.by_peer[&healthy].movement.violations(), 0);
        assert_close(a_position.x, end_x, 1e-3);
        assert_close(a_position.y, end_y, 1e-3);
        assert!(sessions.by_peer[&healthy].movement.stream_should_flow());
        assert!(!sessions.by_peer[&healthy].session.is_player_state_paused());

        // Offender starts at the seed, then claims 1 u every 50 ms (20 u/s > 12):
        // five speed violations freeze its policy and pause its RepSession stream.
        sessions.observe_inputs(offender, &[movement_record(seed.x, seed.y)], 5000, CLOCK_MS);
        let disconnected =
            crate::tick::world_tick(200, 0, &mut stats, &mut sessions, 5000, clock, None);
        assert!(disconnected.is_empty());
        for i in 1..=5_u32 {
            let at_ms = 5000 + u64::from(i) * 50;
            let x = (f64::from(seed.x) + f64::from(i)) as f32;
            sessions.observe_inputs(offender, &[movement_record(x, seed.y)], at_ms, CLOCK_MS);
            let disconnected = crate::tick::world_tick(
                200 + u64::from(i),
                0,
                &mut stats,
                &mut sessions,
                at_ms,
                clock,
                None,
            );
            assert!(disconnected.is_empty());
        }
        let b = &sessions.by_peer[&offender].movement;
        assert_eq!(b.violations(), 5);
        assert_eq!(
            b.last_action(),
            Some(everfall_world::CorrectionAction::Freeze)
        );
        assert!(!b.stream_should_flow());
        assert_eq!(b.position(), Some(seed));
        assert!(sessions.by_peer[&offender].session.is_player_state_paused());
        assert!(sessions.by_peer[&healthy].movement.stream_should_flow());
        assert!(!sessions.by_peer[&healthy].session.is_player_state_paused());

        // After a 600 ms gap the window is clear: three plausible claims near
        // the held position recover the stream on the third one.
        for step in 0..3_u32 {
            let at_ms = 6000 + u64::from(step) * 50;
            let x = (f64::from(seed.x) + f64::from(step) * 0.05) as f32;
            sessions.observe_inputs(offender, &[movement_record(x, seed.y)], at_ms, CLOCK_MS);
            let disconnected = crate::tick::world_tick(
                210 + u64::from(step),
                0,
                &mut stats,
                &mut sessions,
                at_ms,
                clock,
                None,
            );
            assert!(disconnected.is_empty());
            if step < 2 {
                assert!(sessions.by_peer[&offender].session.is_player_state_paused());
            }
        }
        let b = &sessions.by_peer[&offender].movement;
        assert_eq!(
            b.last_action(),
            Some(everfall_world::CorrectionAction::Accept)
        );
        assert!(b.stream_should_flow());
        assert_eq!(b.violations(), 5);
        assert!(!sessions.by_peer[&offender].session.is_player_state_paused());

        // Continue at +1 u / 50 ms from the held recovery position: two samples
        // are still within the 12 u/s window, then 15 rejections reach the
        // 20-violation Disconnect threshold.
        let mut disconnected_peers = Vec::new();
        for step in 1..=17_u32 {
            let at_ms = 6100 + u64::from(step) * 50;
            let x = (f64::from(seed.x) + 0.1 + f64::from(step)) as f32;
            sessions.observe_inputs(offender, &[movement_record(x, seed.y)], at_ms, CLOCK_MS);
            let disconnected = crate::tick::world_tick(
                220 + u64::from(step),
                0,
                &mut stats,
                &mut sessions,
                at_ms,
                clock,
                None,
            );
            if !disconnected.is_empty() {
                disconnected_peers = disconnected;
                assert_eq!(at_ms, 6100 + 17 * 50, "Disconnect lands on violation 20");
            }
        }
        assert_eq!(disconnected_peers, vec![offender]);
        assert!(!sessions.by_peer.contains_key(&offender));
        assert!(
            sessions.by_peer.contains_key(&healthy),
            "healthy peer stays"
        );
        assert_eq!(
            sessions.by_peer[&healthy].movement.position(),
            Some(a_position),
            "healthy position untouched by retirement"
        );
        assert_eq!(sessions.by_peer[&healthy].movement.violations(), 0);
        assert!(sessions.by_peer[&healthy].movement.stream_should_flow());
        assert!(!sessions.by_peer[&healthy].session.is_player_state_paused());
        // Pumping after retirement produces datagrams only for the healthy peer.
        let pumped = sessions.pump(CLOCK_MS + 2_300);
        assert!(!pumped.is_empty());
        assert!(pumped.iter().all(|action| match action {
            Pumped::Ladder { peer, .. }
            | Pumped::Resend { peer, .. }
            | Pumped::LadderError { peer, .. }
            | Pumped::ResendError { peer, .. }
            | Pumped::Stalled { peer, .. } => *peer == healthy,
        }));
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one deterministic scenario walks force activation, Hold/Freeze, release and 3-claim recovery"
    )]
    fn movement_force_freezes_stream_and_release_recovers_after_three_claims() {
        let ladder = post_v3_ladder(None).expect("ladder loads");
        let seed = ladder
            .spawn_position_wire()
            .expect("spawn position readable");
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), Some(ladder));
        let peer_addr = peer(27_060);
        sessions.connect(peer_addr).expect("connect");
        let flight = answered_replies(sessions.on_app_data(
            peer_addr,
            &hex_bytes(CONNECT_REQUEST),
            CLOCK_MS,
        ));
        assert_eq!(flight.len(), 1);
        let registration = answered_replies(sessions.on_app_data(
            peer_addr,
            &hex_bytes(V3_REGISTRATION),
            CLOCK_MS + 100,
        ));
        assert_eq!(registration.len(), 2);
        let clock = CLOCK_MS + 500;
        let mut stats = crate::tick::TickStats::new();
        let forced_point = everfall_world::PlanarPoint::new(9400.5, 2700.25);
        let forced = MovementForce::global(forced_point);

        let disconnected =
            crate::tick::world_tick(0, 0, &mut stats, &mut sessions, 0, clock, Some(forced));
        assert!(disconnected.is_empty());
        assert_eq!(
            sessions.by_peer[&peer_addr].movement.position(),
            Some(forced_point)
        );

        for i in 1..=5_u32 {
            let at_ms = u64::from(i) * 50;
            sessions.observe_inputs(
                peer_addr,
                &[movement_record(9341.434, 2790.1025)],
                at_ms,
                CLOCK_MS,
            );
            let disconnected = crate::tick::world_tick(
                u64::from(i),
                0,
                &mut stats,
                &mut sessions,
                at_ms,
                clock,
                Some(forced),
            );
            assert!(disconnected.is_empty());
            if i < 5 {
                assert!(sessions.by_peer[&peer_addr].movement.stream_should_flow());
                assert!(
                    !sessions.by_peer[&peer_addr]
                        .session
                        .is_player_state_paused()
                );
            }
        }
        let moved = &sessions.by_peer[&peer_addr].movement;
        assert_eq!(moved.violations(), 5);
        assert_eq!(
            moved.last_action(),
            Some(everfall_world::CorrectionAction::Freeze)
        );
        assert!(!moved.stream_should_flow());
        assert_eq!(moved.position(), Some(forced_point));
        assert!(
            sessions.by_peer[&peer_addr]
                .session
                .is_player_state_paused()
        );

        let disconnected =
            crate::tick::world_tick(100, 0, &mut stats, &mut sessions, 6000, clock, None);
        assert!(disconnected.is_empty());
        assert_eq!(sessions.by_peer[&peer_addr].movement.position(), Some(seed));
        assert!(
            sessions.by_peer[&peer_addr]
                .session
                .is_player_state_paused()
        );

        for step in 0..3_u32 {
            let at_ms = 6050 + u64::from(step) * 50;
            let x = (f64::from(seed.x) + f64::from(step) * 0.05) as f32;
            sessions.observe_inputs(peer_addr, &[movement_record(x, seed.y)], at_ms, CLOCK_MS);
            let disconnected = crate::tick::world_tick(
                101 + u64::from(step),
                0,
                &mut stats,
                &mut sessions,
                at_ms,
                clock,
                None,
            );
            assert!(disconnected.is_empty());
            if step < 2 {
                assert!(
                    sessions.by_peer[&peer_addr]
                        .session
                        .is_player_state_paused()
                );
            }
        }
        let moved = &sessions.by_peer[&peer_addr].movement;
        assert_eq!(moved.violations(), 5);
        assert_eq!(
            moved.last_action(),
            Some(everfall_world::CorrectionAction::Accept)
        );
        assert!(moved.stream_should_flow());
        assert!(
            !sessions.by_peer[&peer_addr]
                .session
                .is_player_state_paused()
        );
        assert_eq!(moved.authority(), everfall_world::Authority::Client);
    }

    #[test]
    fn movement_force_off_skips_peer_work_without_changing_state() {
        let ladder = post_v3_ladder(None).expect("ladder loads");
        let seed = ladder
            .spawn_position_wire()
            .expect("spawn position readable");
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), Some(ladder));
        let peer_a = peer(27_070);
        let peer_b = peer(27_071);
        sessions.connect(peer_a).expect("connect A");
        sessions.connect(peer_b).expect("connect B");
        sessions.observe_inputs(peer_a, &[movement_record(seed.x, seed.y)], 0, CLOCK_MS);
        let _ = sessions.drain_movement(0, 0);
        let a_position = sessions.by_peer[&peer_a].movement.position();
        let b_position = sessions.by_peer[&peer_b].movement.position();
        assert!(!sessions.force_engaged);

        assert!(sessions.apply_movement_force(None).is_empty());
        assert!(!sessions.force_engaged);
        assert_eq!(sessions.by_peer[&peer_a].movement.position(), a_position);
        assert_eq!(sessions.by_peer[&peer_b].movement.position(), b_position);
        assert_eq!(sessions.by_peer.len(), 2);
        assert!(sessions.by_peer.contains_key(&peer_a));
        assert!(sessions.by_peer.contains_key(&peer_b));

        let forced = MovementForce::global(everfall_world::PlanarPoint::new(9400.5, 2700.25));
        assert_eq!(sessions.apply_movement_force(Some(forced)).len(), 2);
        assert!(sessions.force_engaged);
        assert_eq!(sessions.apply_movement_force(None).len(), 2);
        assert!(!sessions.force_engaged);
        assert_eq!(sessions.by_peer[&peer_a].movement.position(), a_position);
        assert_eq!(sessions.by_peer[&peer_b].movement.position(), b_position);
        assert!(sessions.apply_movement_force(None).is_empty());
        assert_eq!(sessions.by_peer.len(), 2);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one deterministic 2-peer scenario checks selected freeze, healthy isolation and selective release"
    )]
    fn peer_scoped_movement_force_freezes_only_selected_peer_and_release_spares_healthy() {
        let actor_a = [0x11_u8; 16];
        let actor_b = [0x22_u8; 16];
        let ladder_a = post_v3_ladder(Some(actor_a)).expect("ladder A loads");
        let ladder_b = post_v3_ladder(Some(actor_b)).expect("ladder B loads");
        let seed = ladder_a
            .spawn_position_wire()
            .expect("spawn position readable");
        assert_eq!(ladder_b.spawn_position_wire(), Some(seed));
        let trial = TrialConfig {
            actors: vec![actor_a, actor_b],
            catalog: Vec::new(),
        };
        let mut sessions = Sessions::new(
            trial,
            vec![(actor_a, Some(ladder_a)), (actor_b, Some(ladder_b))],
        );
        let healthy = peer(27_000);
        let offender = peer(27_001);
        sessions.connect(healthy).expect("connect healthy");
        sessions.connect(offender).expect("connect offender");
        assert_eq!(sessions.peer_actor(healthy), Some(actor_a));
        assert_eq!(sessions.peer_actor(offender), Some(actor_b));
        let clock = CLOCK_MS + 500;
        let mut stats = crate::tick::TickStats::new();
        let forced_point = everfall_world::PlanarPoint::new(9400.5, 2700.25);
        let force = MovementForce::for_peer(offender, forced_point);

        let disconnected =
            crate::tick::world_tick(0, 0, &mut stats, &mut sessions, 0, clock, Some(force));
        assert!(disconnected.is_empty());
        assert_eq!(sessions.forced_peers.len(), 1);
        assert!(sessions.forced_peers.contains(&offender));
        assert!(!sessions.by_peer[&healthy].movement.is_force_active());
        assert_eq!(sessions.by_peer[&healthy].movement.position(), Some(seed));
        assert_eq!(
            sessions.by_peer[&offender].movement.position(),
            Some(forced_point)
        );
        assert!(sessions.by_peer[&offender].movement.is_force_active());

        let start_x = 9341.434_f32;
        let start_y = 2790.1025_f32;
        let end_x = 9351.501_f32;
        let end_y = 2769.4297_f32;
        for i in 0..=90_u32 {
            let fraction = f64::from(i) / 90.0;
            let x =
                (f64::from(start_x) + (f64::from(end_x) - f64::from(start_x)) * fraction) as f32;
            let y =
                (f64::from(start_y) + (f64::from(end_y) - f64::from(start_y)) * fraction) as f32;
            let at_ms = u64::from(i) * 50;
            sessions.observe_inputs(healthy, &[movement_record(x, y)], at_ms, CLOCK_MS);
            let disconnected = crate::tick::world_tick(
                u64::from(i),
                0,
                &mut stats,
                &mut sessions,
                at_ms,
                clock,
                Some(force),
            );
            assert!(disconnected.is_empty());
        }
        let healthy_position = sessions.by_peer[&healthy]
            .movement
            .position()
            .expect("healthy position");
        assert_eq!(sessions.by_peer[&healthy].movement.violations(), 0);
        assert!(sessions.by_peer[&healthy].movement.stream_should_flow());
        assert!(!sessions.by_peer[&healthy].session.is_player_state_paused());
        assert!(
            (f64::from(healthy_position.x) - f64::from(end_x)).abs() < 1e-3
                && (f64::from(healthy_position.y) - f64::from(end_y)).abs() < 1e-3
        );

        for i in 1..=5_u32 {
            let at_ms = 5000 + u64::from(i) * 50;
            sessions.observe_inputs(
                offender,
                &[movement_record(9341.434, 2790.1025)],
                at_ms,
                CLOCK_MS,
            );
            let disconnected = crate::tick::world_tick(
                200 + u64::from(i),
                0,
                &mut stats,
                &mut sessions,
                at_ms,
                clock,
                Some(force),
            );
            assert!(disconnected.is_empty());
        }
        let offender_state = &sessions.by_peer[&offender].movement;
        assert_eq!(offender_state.violations(), 5);
        assert_eq!(
            offender_state.last_action(),
            Some(everfall_world::CorrectionAction::Freeze)
        );
        assert!(!offender_state.stream_should_flow());
        assert_eq!(offender_state.position(), Some(forced_point));
        assert!(sessions.by_peer[&offender].session.is_player_state_paused());
        assert_eq!(sessions.by_peer[&healthy].movement.violations(), 0);
        assert!(sessions.by_peer[&healthy].movement.stream_should_flow());
        assert!(!sessions.by_peer[&healthy].session.is_player_state_paused());
        assert_eq!(
            sessions.by_peer[&healthy].movement.position(),
            Some(healthy_position)
        );

        let disconnected =
            crate::tick::world_tick(300, 0, &mut stats, &mut sessions, 6000, clock, None);
        assert!(disconnected.is_empty());
        assert!(sessions.forced_peers.is_empty());
        assert!(!sessions.force_engaged);
        assert_eq!(sessions.by_peer[&offender].movement.position(), Some(seed));
        assert!(!sessions.by_peer[&offender].movement.is_force_active());
        assert!(sessions.by_peer[&offender].session.is_player_state_paused());
        assert_eq!(
            sessions.by_peer[&healthy].movement.position(),
            Some(healthy_position)
        );
        assert!(!sessions.by_peer[&healthy].movement.is_force_active());
        assert!(sessions.by_peer[&healthy].movement.stream_should_flow());
        assert!(!sessions.by_peer[&healthy].session.is_player_state_paused());
    }

    #[test]
    fn movement_force_selector_switch_and_global_form_apply_only_to_targets() {
        let ladder = post_v3_ladder(None).expect("ladder loads");
        let seed = ladder
            .spawn_position_wire()
            .expect("spawn position readable");
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), Some(ladder));
        let peer_a = peer(27_080);
        let peer_b = peer(27_081);
        sessions.connect(peer_a).expect("connect A");
        sessions.connect(peer_b).expect("connect B");
        let point_b = everfall_world::PlanarPoint::new(9400.5, 2700.25);
        let point_a = everfall_world::PlanarPoint::new(9500.75, 2650.5);
        let point_global = everfall_world::PlanarPoint::new(9300.25, 2750.5);

        let forced_b = MovementForce::for_peer(peer_b, point_b);
        let events = sessions.apply_movement_force(Some(forced_b));
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].0, peer_b);
        assert_eq!(sessions.forced_peers.len(), 1);
        assert!(sessions.forced_peers.contains(&peer_b));
        assert_eq!(sessions.by_peer[&peer_b].movement.position(), Some(point_b));
        assert!(!sessions.by_peer[&peer_a].movement.is_force_active());
        assert_eq!(sessions.by_peer[&peer_a].movement.position(), Some(seed));

        // Switching the selector B -> A releases B and forces A only.
        let forced_a = MovementForce::for_peer(peer_a, point_a);
        let events = sessions.apply_movement_force(Some(forced_a));
        assert_eq!(events.len(), 2);
        assert!(events.iter().any(|(peer, line)| {
            *peer == peer_b && line.starts_with("movement-force-released:")
        }));
        assert!(
            events
                .iter()
                .any(|(peer, line)| { *peer == peer_a && line.starts_with("movement-forced:") })
        );
        assert_eq!(
            sessions.forced_peers.iter().copied().collect::<Vec<_>>(),
            vec![peer_a]
        );
        assert!(!sessions.by_peer[&peer_b].movement.is_force_active());
        assert_eq!(sessions.by_peer[&peer_b].movement.position(), Some(seed));
        assert!(sessions.by_peer[&peer_a].movement.is_force_active());
        assert_eq!(sessions.by_peer[&peer_a].movement.position(), Some(point_a));

        // The global form forces both.
        let global = MovementForce::global(point_global);
        let events = sessions.apply_movement_force(Some(global));
        assert_eq!(events.len(), 2);
        assert_eq!(sessions.forced_peers.len(), 2);
        assert_eq!(
            sessions.by_peer[&peer_a].movement.position(),
            Some(point_global)
        );
        assert_eq!(
            sessions.by_peer[&peer_b].movement.position(),
            Some(point_global)
        );
        assert!(sessions.force_engaged);

        // Removing releases both; a repeated off call is inert.
        let events = sessions.apply_movement_force(None);
        assert_eq!(events.len(), 2);
        assert!(
            events
                .iter()
                .all(|(_, line)| line.starts_with("movement-force-released:"))
        );
        assert!(sessions.forced_peers.is_empty());
        assert!(!sessions.force_engaged);
        assert_eq!(sessions.by_peer[&peer_a].movement.position(), Some(seed));
        assert_eq!(sessions.by_peer[&peer_b].movement.position(), Some(seed));
        assert!(sessions.apply_movement_force(None).is_empty());

        // A selector naming a disconnected peer leaves both healthy peers alone.
        let missing = MovementForce::for_peer(peer(27_999), point_a);
        assert!(sessions.apply_movement_force(Some(missing)).is_empty());
        assert!(sessions.forced_peers.is_empty());
        assert!(!sessions.force_engaged);
        assert_eq!(sessions.by_peer[&peer_a].movement.position(), Some(seed));
    }

    #[test]
    fn world_state_tracks_two_peers_independently_through_world_tick() {
        let ladder = post_v3_ladder(None).expect("ladder loads");
        let seed = ladder
            .spawn_position_wire()
            .expect("spawn position readable");
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), Some(ladder));
        let peer_a = peer(27_090);
        let peer_b = peer(27_091);
        sessions.connect(peer_a).expect("connect A");
        sessions.connect(peer_b).expect("connect B");
        let id_a = sessions.by_peer[&peer_a].id;
        let id_b = sessions.by_peer[&peer_b].id;
        assert_ne!(id_a, id_b);
        assert_eq!(sessions.world_state().len(), 2);
        let initial = *sessions.world_state().peer(id_a).expect("initial A view");
        assert_eq!(initial.position, Some(seed));
        assert_eq!(initial.authority, everfall_world::Authority::Held);
        assert!(!initial.frozen);
        assert_eq!(
            (
                initial.violations,
                initial.samples,
                initial.adopted,
                initial.held
            ),
            (0, 0, 0, 0)
        );
        assert_eq!(sessions.world_state().peer(id_b), Some(&initial));

        let mut stats = crate::tick::TickStats::new();
        let clock = CLOCK_MS + 500;
        for i in 0..=90_u32 {
            let (x, y) = a1_claim(i);
            let at_ms = u64::from(i) * 50;
            sessions.observe_inputs(peer_a, &[movement_record(x, y)], at_ms, CLOCK_MS);
            let disconnected = crate::tick::world_tick(
                u64::from(i),
                0,
                &mut stats,
                &mut sessions,
                at_ms,
                clock,
                None,
            );
            assert!(disconnected.is_empty());
        }
        let (end_x, end_y) = a1_claim(90);
        let view_a = *sessions.world_state().peer(id_a).expect("A view");
        let position_a = view_a.position.expect("A position");
        assert_close(position_a.x, end_x, 1e-3);
        assert_close(position_a.y, end_y, 1e-3);
        assert_eq!(view_a.authority, everfall_world::Authority::Client);
        assert!(!view_a.frozen);
        assert_eq!(view_a.violations, 0);
        assert_eq!(view_a.samples, 91);
        assert_eq!(view_a.adopted, 91);
        assert_eq!(view_a.held, 0);
        let view_b = *sessions.world_state().peer(id_b).expect("B view");
        assert_eq!(view_b.position, Some(seed));
        assert_eq!(view_b.authority, everfall_world::Authority::Held);
        assert_eq!(view_b.samples, 0);
        assert_eq!(view_b.violations, 0);

        // B walks; A's view stays byte-identical.
        for i in 0..=90_u32 {
            let (x, y) = a1_claim(i);
            let at_ms = 5000 + u64::from(i) * 50;
            sessions.observe_inputs(peer_b, &[movement_record(x, y)], at_ms, CLOCK_MS);
            let disconnected = crate::tick::world_tick(
                200 + u64::from(i),
                0,
                &mut stats,
                &mut sessions,
                at_ms,
                clock,
                None,
            );
            assert!(disconnected.is_empty());
        }
        let view_b = *sessions.world_state().peer(id_b).expect("B final view");
        let position_b = view_b.position.expect("B position");
        assert_close(position_b.x, end_x, 1e-3);
        assert_close(position_b.y, end_y, 1e-3);
        assert_eq!(view_b.samples, 91);
        assert_eq!(view_b.violations, 0);
        assert_eq!(
            sessions.world_state().peer(id_a),
            Some(&view_a),
            "B moving does not touch A's view"
        );

        assert!(sessions.remove(peer_a));
        assert_eq!(sessions.world_state().len(), 1);
        assert_eq!(sessions.world_state().peer(id_a), None);
        assert_eq!(sessions.world_state().peer(id_b), Some(&view_b));
        assert!(sessions.remove(peer_b));
        assert!(sessions.world_state().is_empty());
        assert_eq!(sessions.world_state().peers().count(), 0);
    }

    #[test]
    fn world_state_freeze_and_disconnect_touch_only_the_offender() {
        let ladder = post_v3_ladder(None).expect("ladder loads");
        let seed = ladder
            .spawn_position_wire()
            .expect("spawn position readable");
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), Some(ladder));
        let healthy = peer(27_092);
        let offender = peer(27_093);
        sessions.connect(healthy).expect("connect healthy");
        sessions.connect(offender).expect("connect offender");
        let healthy_id = sessions.by_peer[&healthy].id;
        let offender_id = sessions.by_peer[&offender].id;
        let healthy_view = *sessions
            .world_state()
            .peer(healthy_id)
            .expect("healthy view");
        assert_eq!(healthy_view.position, Some(seed));

        let clock = CLOCK_MS + 500;
        let mut stats = crate::tick::TickStats::new();
        let forced_point = everfall_world::PlanarPoint::new(9400.5, 2700.25);
        let force = MovementForce::for_peer(offender, forced_point);
        let disconnected =
            crate::tick::world_tick(0, 0, &mut stats, &mut sessions, 0, clock, Some(force));
        assert!(disconnected.is_empty());
        assert_eq!(
            sessions
                .world_state()
                .peer(offender_id)
                .expect("offender")
                .position,
            Some(forced_point)
        );
        assert_eq!(
            sessions.world_state().peer(healthy_id).expect("healthy"),
            &healthy_view
        );

        let mut disconnected_peers = Vec::new();
        for i in 1..=20_u32 {
            let at_ms = 1000 + u64::from(i) * 50;
            sessions.observe_inputs(
                offender,
                &[movement_record(9341.434, 2790.1025)],
                at_ms,
                CLOCK_MS,
            );
            let disconnected = crate::tick::world_tick(
                u64::from(i),
                0,
                &mut stats,
                &mut sessions,
                at_ms,
                clock,
                Some(force),
            );
            if !disconnected.is_empty() {
                assert_eq!(i, 20, "disconnect lands on violation 20");
                assert_eq!(disconnected, vec![offender]);
                disconnected_peers = disconnected;
            }
            if i == 5 {
                let view = *sessions
                    .world_state()
                    .peer(offender_id)
                    .expect("offender view");
                assert!(view.frozen);
                assert_eq!(view.violations, 5);
                assert_eq!(view.samples, 5);
                assert_eq!(view.adopted, 0);
                assert_eq!(view.held, 5);
                assert_eq!(view.position, Some(forced_point));
                assert_eq!(
                    sessions.world_state().peer(healthy_id),
                    Some(&healthy_view),
                    "healthy view untouched at offender Freeze"
                );
            }
        }
        assert_eq!(disconnected_peers, vec![offender]);
        assert_eq!(sessions.world_state().len(), 1);
        assert_eq!(sessions.world_state().peer(offender_id), None);
        assert_eq!(sessions.world_state().peer(healthy_id), Some(&healthy_view));
        assert!(!sessions.by_peer.contains_key(&offender));
        assert!(sessions.by_peer.contains_key(&healthy));
    }
}
