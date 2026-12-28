//! Where a player stands, from what their client reports.
//!
//! The input (`0x635`) carries the camera, not the player. The camera orbits a point
//! above the player at a distance the player sets with the wheel, comes closer when
//! something is in its way, and lags behind in height. None of that is in the message.
//! So the camera says where the player is only while the player does something that
//! moves them. At all other times the feet stay, and the camera tells its own distance.
//! Measured against the client's own position in `run-20261224-input-timeline`.

use everfall_sim::PlanarPoint;
use everfall_wire::{InputAction, InputFrame};

use crate::animation::{Animator, Look, Motion, Pose, SequenceTable, Support, Way};
use crate::equip_load::EquipLoad;
use crate::weapon::WeaponKind;

mod leap;
mod posture;
mod roll;
mod support;
mod view;

use self::leap::Leap;
use self::posture::{Unconfirmed, Verdict};
use self::roll::Roll;
use self::support::Rise;
use self::view::{View, dot, length, minus};

/// How long one input frame lasts.
pub(crate) const STEP_MS: u32 = 50;
/// Camera distance before the wheel is used, the client's default.
const DEFAULT_DISTANCE: f32 = 4.0;
/// The distances the wheel can set, how far one turn goes and how fast it gets there.
const SET_DISTANCES: (f32, f32) = (2.0, 5.0);
const WHEEL_TURN: f32 = 1.0;
const WHEEL_SPEED: f32 = 0.26;
/// Steps after which the camera has reached the distance the wheel set.
const WHEEL_STEPS: u32 = 25;
/// The camera is never nearer or further than this from the point it orbits.
const DISTANCES: core::ops::RangeInclusive<f32> = 0.3..=9.0;
/// Height of the orbit point above the feet of a player who stands or crouches.
const STANDING: f32 = 1.66;
const CROUCHING: f32 = 0.98;
const PRONE: f32 = 0.72;
/// How fast the orbit point goes from one height to the other, per step.
const POSTURE_STEP: f32 = 0.07;
/// The furthest a run takes a player in one step, and how much of it each step of a
/// start adds.
const RUN_STEP: f32 = 0.28;
const RUN_GAIN: f32 = 0.05;
/// The furthest an attack takes a player in one step.
const LUNGE_STEP: f32 = 0.6;
/// How far a step may miss the numbers above before the camera distance explains it.
const STEP_SLACK: f32 = 0.07;
/// Steps after which a player who backs away does so at full speed.
const BACKING_STEPS: u8 = 6;
/// Whoever goes aside goes at least this far in one step.
const SLIDES: f32 = 0.02;
/// From this step on. Before it a player only begins to move.
const HELD_STEPS: u8 = 3;
/// The first step of a dodge is this much shorter.
const DODGE_SLACK: f32 = 0.1;
/// A camera that stays the same for longer than this is one that something holds.
const LONGEST_UNSEEN: u8 = 6;
/// Steps after the last action until the player has stopped.
const SETTLE_STEPS: u32 = 8;
/// Steps after the last action until the camera height has settled.
const HEIGHT_SETTLE_STEPS: u32 = 40;
/// While a player climbs, their body is as far ahead of the camera as it goes in this
/// many steps.
const CLIMB_AHEAD: f32 = 3.0;
/// How much of a new ground height the camera follows in one step.
const CAMERA_CLIMB: f32 = 0.15;
/// Something the player stands on is at least this high, and this fast the height above
/// the ground follows it.
const ON_TOP: f32 = 0.1;
const ON_TOP_SPEED: f32 = 0.6;
/// This far above where a jump takes it, the camera follows a player who landed on
/// something.
const ON_THING: f32 = 0.3;
/// A body at rest sinks less than this. A player who goes down further fell.
const SINKS: f32 = 0.4;
/// A player this far below the ground is under it, in a cellar.
const CELLAR: f32 = -0.7;
/// How much of the difference between the two ways to place the feet is left after a step.
const BLEND: f32 = 0.7;
/// The wheel sets whole distances, this well.
const LEVEL_SLACK: f32 = 0.02;
/// Two camera directions this far apart place the feet by themselves, if they agree this well.
const APART: f32 = 0.3;
const AGREE: f32 = 0.03;
/// Something else moved the player when the camera is this far to the side of standing feet.
const PUSHED: f32 = 0.6;

/// Follows one player from input frame to input frame.
#[derive(Debug, Clone)]
pub struct Body {
    /// Number of the newest frame taken, and the server time it stands for.
    frame_id: Option<u16>,
    at_ms: u32,
    feet: PlanarPoint,
    height: f32,
    /// Camera distance now, and the one the player set.
    distance: f32,
    set_distance: f32,
    /// The ground as high as the camera has followed it, and how far above the ground the
    /// player stands.
    late_ground: Option<f32>,
    on_top: f32,
    /// The player fell from something after coming to rest.
    fell: bool,
    leap: Option<Leap>,
    /// A dodge straight back that is not over yet.
    roll: Option<Roll>,
    rise: Rise,
    /// The ground under the feet in the last step.
    ground: Option<f32>,
    /// Height of the orbit point above the feet.
    above: f32,
    /// The player attacked while something held the camera close, so `distance` is a guess.
    recovering: bool,
    /// Where the camera put the feet in the last step.
    seen: PlanarPoint,
    /// What to add to `seen` so the feet do not jump when they start to move.
    blend: PlanarPoint,
    /// Camera yaw, and where the feet are if nothing holds the camera close, at some
    /// earlier step of the same rest.
    sighting: Option<(f32, PlanarPoint)>,
    /// Where the last movement went, see [`Motion::ahead`].
    heading: Option<f32>,
    /// The camera the client drew last, and the steps since then.
    drawn: Option<([f32; 3], Look)>,
    unseen: Unseen,
    /// How far the player went per step while the camera showed it.
    pace: PlanarPoint,
    idle_steps: u32,
    moving_steps: u8,
    /// Steps left in which the distance of a camera that does not turn is the one the
    /// player set. A player enters the world with any distance.
    wheel_steps: u32,
    look: Look,
    unconfirmed: Option<Unconfirmed>,
    animator: Animator,
}

/// Steps a slow client took without drawing them. Its camera then shows them all at once.
#[derive(Debug, Clone, Copy, Default)]
struct Unseen {
    steps: u8,
    /// The furthest the keys can have taken the player ahead in these steps, and what a run
    /// does.
    furthest: f32,
    expected: f32,
}

impl Body {
    /// A player who appears at `feet` at server time `now_ms`, wearing the two weapons
    /// `kinds` (empty: [`WeaponKind::Unarmed`]), `shields` of which are held with the one
    /// shield.
    #[must_use]
    pub fn new(
        feet: PlanarPoint,
        look: Look,
        now_ms: u32,
        kinds: [WeaponKind; 2],
        shields: [bool; 2],
        load: EquipLoad,
    ) -> Self {
        Self {
            frame_id: None,
            at_ms: now_ms,
            feet,
            height: 0.0,
            distance: DEFAULT_DISTANCE,
            set_distance: DEFAULT_DISTANCE,
            late_ground: None,
            on_top: 0.0,
            fell: false,
            leap: None,
            roll: None,
            rise: Rise::NONE,
            ground: None,
            above: STANDING,
            recovering: false,
            seen: feet,
            blend: PlanarPoint::new(0.0, 0.0),
            sighting: None,
            heading: None,
            drawn: None,
            unseen: Unseen::default(),
            pace: PlanarPoint::new(0.0, 0.0),
            idle_steps: SETTLE_STEPS + 1,
            moving_steps: 0,
            wheel_steps: WHEEL_STEPS,
            look,
            unconfirmed: None,
            animator: Animator::new(look, now_ms, kinds, shields, load),
        }
    }

    /// Follow an equip or an unequip of either weapon slot or armour, mid-play.
    pub const fn wear(&mut self, kinds: [WeaponKind; 2], shields: [bool; 2], load: EquipLoad) {
        self.animator.wear(kinds, shields, load);
    }

    /// Where the player stands.
    #[must_use]
    pub const fn feet(&self) -> PlanarPoint {
        self.feet
    }

    /// The height of the ground under the player.
    #[must_use]
    pub const fn height(&self) -> f32 {
        self.height
    }

    /// The server time this place and pose belong to.
    #[must_use]
    pub const fn at_ms(&self) -> u32 {
        self.at_ms
    }

    /// What the body does.
    #[must_use]
    pub const fn pose(&self) -> Pose {
        self.animator.pose()
    }

    /// Take the frames of one message, newest first, received at `now_ms`. A message
    /// repeats the frames of the ones before it; those are skipped.
    pub fn observe(
        &mut self,
        frames: &[InputFrame],
        now_ms: u32,
        sequences: &SequenceTable,
        mut ground: impl FnMut(PlanarPoint) -> Option<f32>,
    ) {
        /// A message holds fewer frames than this, so a larger difference is an old frame.
        const NEWER: u16 = u16::MAX / 2;
        for frame in frames.iter().rev() {
            let steps = match self.frame_id {
                Some(last) => frame.id.wrapping_sub(last),
                None => 1,
            };
            // While the world loads the camera has no place yet.
            let placed = frame.camera[0] != 0.0 || frame.camera[1] != 0.0;
            if steps == 0 || steps > NEWER || !placed {
                continue;
            }
            self.frame_id = Some(frame.id);
            self.keep_time(steps, now_ms);
            self.step(frame, sequences);
            self.take_height(frame, ground(self.feet));
            self.check_posture(frame);
        }
    }

    /// Give the next frame a time. Frames are `STEP_MS` apart for the client, but arrive
    /// unevenly; others must see them evenly, or a steady run would look jerky.
    fn keep_time(&mut self, steps: u16, now_ms: u32) {
        /// Further off than this, the client paused or its clock is another one.
        const LOST_MS: i32 = 250;
        /// Part of the delay that is taken as real in each step.
        const CATCH_UP: i32 = 16;
        let expected = self
            .at_ms
            .wrapping_add(u32::from(steps).wrapping_mul(STEP_MS));
        let late = now_ms.wrapping_sub(expected).cast_signed();
        self.at_ms = if (0..LOST_MS).contains(&late) {
            expected.wrapping_add((late / CATCH_UP).cast_unsigned())
        } else {
            now_ms
        };
    }

    fn step(&mut self, frame: &InputFrame, sequences: &SequenceTable) {
        self.turn_wheel(frame);
        let was_jumping = matches!(self.animator.pose().motion, Motion::Jump(_));
        let support = self.support(frame);
        self.animator
            .step(&frame.actions, self.look, support, self.at_ms, sequences);
        if self.animator.pose().motion == Motion::Climb
            && let Some(yaw) = self.rise.heading()
        {
            self.animator.face(yaw);
        }
        let pose = self.animator.pose();
        if let Motion::Jump(way) = pose.motion
            && !was_jumping
        {
            self.leap = Some(Leap::jump(self.height, way));
        }
        let walking = pose.motion.is_moving();
        if walking || pose.motion.is_attack() {
            self.idle_steps = 0;
        } else {
            self.idle_steps = self.idle_steps.saturating_add(1);
        }
        self.moving_steps = if walking {
            self.moving_steps.saturating_add(1)
        } else {
            0
        };

        let above = posture::height(pose.posture);
        self.above += (above - self.above).clamp(-POSTURE_STEP, POSTURE_STEP);

        let view = View::new(frame);
        if self.idle_steps <= SETTLE_STEPS {
            self.follow_camera(frame, &view);
        } else {
            self.drawn = Some((frame.camera, self.look));
            self.unseen = Unseen::default();
            self.roll = None;
            self.stand(frame, &view);
        }
    }

    /// Correct a posture that the camera denies, see [`Unconfirmed`].
    fn check_posture(&mut self, frame: &InputFrame) {
        /// Looking further up or down, a wrong camera distance would show another height.
        const LEVEL: f32 = 0.35;
        /// The furthest a slope lets the camera sink.
        const SINKS: f32 = 0.25;
        /// The camera has not followed the ground yet.
        const LATE: f32 = 0.04;
        const KEYS: [InputAction; 5] = [
            InputAction::Crouch,
            InputAction::Prone,
            InputAction::FirstWeapon,
            InputAction::SecondWeapon,
            InputAction::Sheathe,
        ];
        let pose = self.animator.pose();
        if self.leap.is_some() || pose.motion == Motion::Climb {
            self.unconfirmed = None;
            return;
        }
        if KEYS.iter().any(|&key| frame.actions.contains(key)) {
            let check = if let Some(check) = self.unconfirmed {
                check.again(pose.posture)
            } else {
                let expected = self.late_ground.map(|late| late + self.on_top);
                let sunk = expected.map_or(0.0, |expected| expected - self.seen_height(frame));
                Unconfirmed::new(pose.posture, self.on_top, sunk.clamp(0.0, SINKS))
            };
            self.unconfirmed = Some(check);
            return;
        }
        let Some(mut check) = self.unconfirmed else {
            return;
        };
        let orbit = self
            .ground
            .zip(self.late_ground)
            .filter(|(ground, late)| (ground - late).abs() < LATE && frame.pitch.abs() < LEVEL)
            .map(|(_, late)| self.seen_height(frame) + self.above - late - check.on_top);
        let verdict = check.take(pose.posture, orbit);
        self.unconfirmed = (verdict == Verdict::Unknown).then_some(check);
        if let Verdict::Is(posture) = verdict {
            self.animator.hold(posture);
            self.above = posture::height(posture);
            self.on_top = check.on_top;
            self.unconfirmed = Some(check.again(posture));
        }
    }

    /// The height at which the camera shows the feet.
    fn seen_height(&self, frame: &InputFrame) -> f32 {
        frame.camera[2] - self.distance * frame.pitch.sin() - self.above
    }

    /// What the player has under their feet in this step.
    fn support(&mut self, frame: &InputFrame) -> Support {
        let aside = self
            .drawn
            .map_or(PlanarPoint::new(0.0, 0.0), |(camera, _)| {
                PlanarPoint::new(frame.camera[0] - camera[0], frame.camera[1] - camera[1])
            });
        let seen = self.seen_height(frame);
        self.rise.take(seen, aside);
        let motion = self.animator.pose().motion;
        if let Some(leap) = self.leap {
            if !leap.is_fall() && self.rise.is_climb(motion) {
                self.leap = None;
                return Support::Ledge;
            }
            if leap.is_fall() && self.rise.is_caught() {
                self.leap = None;
                return Support::Ground;
            }
            // The camera should be where this leap takes it. If it stays above, the player
            // came down on something.
            let expected = self.late_ground.map(|late| late + self.on_top);
            let above = expected.map_or(0.0, |expected| seen - expected);
            if !leap.is_fall()
                && leap.comes_down()
                && above > ON_THING
                && let Some(ground) = self.ground
            {
                self.leap = None;
                self.late_ground = Some(ground);
                self.on_top = seen - ground;
                return Support::Ground;
            }
            let floor = self.ground.map(|ground| ground + self.on_top);
            return if leap.lands(floor) {
                Support::Ground
            } else {
                Support::Air
            };
        }
        if self.idle_steps <= SETTLE_STEPS
            && motion != Motion::Climb
            && let Some(ground) = self.ground
            && let Some((from, speed)) = self.rise.fall(seen - ground)
        {
            self.on_top = 0.0;
            self.leap = Some(Leap::fall(from, speed));
            return Support::Air;
        }
        Support::Ground
    }

    /// The camera height lags on slopes and sinks with the body of a player who stands on
    /// one. So the height is that of the ground, and the camera only tells how far above
    /// the ground the thing is that the player stands on. Without ground it tells all.
    ///
    /// The camera follows a jump too late to tell its height, so a jump runs its own course.
    fn take_height(&mut self, frame: &InputFrame, ground: Option<f32>) {
        self.ground = ground;
        let floor = ground.map(|ground| ground + self.on_top);
        self.leap = self.leap.and_then(|mut leap| {
            let height = leap.next(floor)?;
            self.height = floor.map_or(height, |floor| height.max(floor));
            Some(leap)
        });
        if self.leap.is_some() {
            if let Some(ground) = ground {
                let late = self.late_ground.unwrap_or(ground);
                let under = self.height - self.on_top;
                self.late_ground = Some(late + (under - late) * CAMERA_CLIMB);
            }
            return;
        }
        let settled = self.idle_steps >= HEIGHT_SETTLE_STEPS || self.animator.in_inventory();
        let climbs = self.animator.pose().motion == Motion::Climb;
        let ahead = if climbs {
            self.rise.now().max(0.0) * CLIMB_AHEAD
        } else {
            0.0
        };
        let seen = self.seen_height(frame) + ahead;
        let Some(ground) = ground else {
            self.late_ground = None;
            if !settled {
                self.height = seen;
            }
            return;
        };
        let late = self.late_ground.unwrap_or(ground);
        let late = late + (ground - late) * CAMERA_CLIMB;
        self.late_ground = Some(late);
        if climbs {
            self.on_top = (seen - ground).max(self.on_top);
        } else if !settled {
            let above = seen - late;
            let on_top = if (CELLAR..ON_TOP).contains(&above) {
                0.0
            } else {
                above
            };
            // A body that comes to rest sinks. What it stands on does not.
            let lower = self.on_top - on_top;
            self.fell = self.idle_steps > 1 && (self.fell || lower > SINKS);
            let sinks = self.idle_steps > 1 && !self.fell && lower > 0.0;
            if !sinks {
                self.on_top += (on_top - self.on_top) * ON_TOP_SPEED;
            }
        }
        self.height = ground + self.on_top;
    }

    fn turn_wheel(&mut self, frame: &InputFrame) {
        let turned = (self.look.yaw, self.look.pitch) != (frame.yaw, frame.pitch);
        self.look = Look {
            yaw: frame.yaw,
            pitch: frame.pitch,
        };
        // In a new direction something may hold the camera close.
        self.wheel_steps = if turned {
            0
        } else {
            self.wheel_steps.saturating_sub(1)
        };
        let turn = if frame.actions.contains(InputAction::ZoomIn) {
            -WHEEL_TURN
        } else if frame.actions.contains(InputAction::ZoomOut) {
            WHEEL_TURN
        } else {
            return;
        };
        let (nearest, furthest) = SET_DISTANCES;
        self.set_distance = (self.set_distance + turn).round().clamp(nearest, furthest);
        self.wheel_steps = WHEEL_STEPS;
    }

    /// Follow a dodge straight back once something holds the camera behind it.
    fn roll_back(&mut self, frame: &InputFrame, view: &View) -> bool {
        let pose = self.animator.pose();
        let step = match (pose.motion, self.animator.dodge_load()) {
            (Motion::Dodge(Way::Back), Some(load)) => Roll::path(load).map(|(first, other)| {
                if pose.full_body.sequence_since_ms == self.at_ms {
                    first
                } else {
                    other
                }
            }),
            _ => None,
        };
        let camera = PlanarPoint::new(frame.camera[0], frame.camera[1]);
        let mut roll = match (self.roll, step) {
            (None, None) => return false,
            (None, Some(_)) => Roll::new(camera, frame.yaw, self.distance),
            (Some(roll), _) => roll,
        };
        // The first picture after a pause may be an old one.
        let paused = (1..LONGEST_UNSEEN).contains(&self.unseen.steps);
        let same = self.drawn == Some((frame.camera, self.look));
        roll.next(camera, view, step.unwrap_or(0.0));
        if !paused && (!same || self.unseen.steps >= LONGEST_UNSEEN) {
            roll.look();
        }
        let distance = roll.distance(view);
        self.roll = (!roll.is_over() && !roll.turned(frame.yaw)).then_some(roll);
        let Some(distance) = distance.filter(|_| !roll.turned(frame.yaw)) else {
            return false;
        };
        self.distance = distance.clamp(*DISTANCES.start(), *DISTANCES.end());
        self.drawn = Some((frame.camera, self.look));
        self.unseen = Unseen::default();
        self.pace = PlanarPoint::new(0.0, 0.0);
        self.seen = view.feet(frame, self.distance);
        self.blend = PlanarPoint::new(self.blend.x * BLEND, self.blend.y * BLEND);
        self.feet = PlanarPoint::new(self.seen.x + self.blend.x, self.seen.y + self.blend.y);
        true
    }

    /// The player moves: the camera carries the feet along.
    fn follow_camera(&mut self, frame: &InputFrame, view: &View) {
        if self.roll_back(frame, view) {
            return;
        }
        if self.wheel_steps > 0 {
            self.distance += (self.set_distance - self.distance) * WHEEL_SPEED;
        }
        self.sighting = None;
        let pose = self.animator.pose();
        // How far the keys can take the player away from the camera in this step.
        let heading = pose.motion.ahead(pose.posture, &frame.actions);
        let gone = minus(view.feet(frame, self.distance), self.seen);
        let advance = dot(gone, view.forward);
        // A wall that holds the camera lets it slide along. A player who goes aside and whose
        // camera does not is the one something holds.
        let aside = pose.motion.aside(&frame.actions);
        let held = self.moving_steps > HELD_STEPS
            && heading.is_some_and(|ahead| ahead < 0.0)
            && aside != 0.0
            && dot(gone, view.right) * aside < SLIDES;
        if heading.is_some() || pose.motion.is_attack() {
            self.heading = heading;
        }
        let furthest = match (pose.motion, self.heading) {
            (motion, _) if motion.is_attack() => LUNGE_STEP,
            // Only a dodge surely goes back as far as this. Anything else may be blocked.
            (Motion::Dodge(_), Some(ahead)) if ahead < 0.0 => RUN_STEP * ahead + DODGE_SLACK,
            // The camera is behind a player who backs away, so a wall holds it first.
            (_, Some(ahead)) if ahead < 0.0 && self.moving_steps > BACKING_STEPS => {
                RUN_STEP * ahead
            }
            // A player who comes to a halt still goes where they ran.
            (_, Some(ahead)) => (RUN_STEP * ahead).max(0.0),
            (_, None) => RUN_STEP,
        };
        let gained = RUN_GAIN * f32::from(self.moving_steps.saturating_sub(1));
        self.unseen.furthest += furthest;
        self.unseen.expected += heading.unwrap_or(0.0) * RUN_STEP.min(gained);
        if self.drawn == Some((frame.camera, self.look)) && self.unseen.steps < LONGEST_UNSEEN {
            self.unseen.steps += 1;
            self.go_on();
            return;
        }
        self.drawn = Some((frame.camera, self.look));
        let unseen = core::mem::take(&mut self.unseen);
        if held || matches!(pose.motion, Motion::Fall(_) | Motion::FallEnd(_)) {
            // The camera shows where the player is.
        } else if advance > unseen.furthest + STEP_SLACK {
            // The camera came closer, not the player further.
            self.distance -= advance - unseen.furthest;
        } else if self.distance < self.set_distance {
            // Something held the camera close. It falls back before the player runs ahead,
            // and no attack takes a player backwards.
            let missing = (unseen.expected - advance).max(0.0);
            self.distance = (self.distance + missing).min(self.set_distance);
            self.recovering |= pose.motion.is_attack();
        }
        self.distance = self.distance.clamp(*DISTANCES.start(), *DISTANCES.end());
        let seen = view.feet(frame, self.distance);
        let steps = f32::from(unseen.steps + 1);
        // The first step also takes up what the feet were off while the player stood.
        self.pace = if self.moving_steps == 1 {
            PlanarPoint::new(0.0, 0.0)
        } else {
            let gone = minus(seen, self.seen);
            PlanarPoint::new(gone.x / steps, gone.y / steps)
        };
        self.seen = seen;
        if unseen.steps > 0 {
            self.blend = minus(self.feet, seen);
        }
        self.blend = PlanarPoint::new(self.blend.x * BLEND, self.blend.y * BLEND);
        self.feet = PlanarPoint::new(self.seen.x + self.blend.x, self.seen.y + self.blend.y);
    }

    /// The client has not drawn since the last step, so its camera shows an old place. The
    /// player goes on as before, or comes to rest.
    fn go_on(&mut self) {
        /// A player who lets go of the keys still slides this many steps.
        const SLIDE_STEPS: u32 = 2;
        self.feet = if self.idle_steps <= SLIDE_STEPS {
            PlanarPoint::new(self.feet.x + self.pace.x, self.feet.y + self.pace.y)
        } else {
            let off = minus(self.feet, self.seen);
            PlanarPoint::new(self.seen.x + off.x * BLEND, self.seen.y + off.y * BLEND)
        };
    }

    /// Correct the feet from two directions of a camera that nothing holds close.
    fn take_bearings(&mut self, frame: &InputFrame, view: &View) {
        let free = view.feet(frame, self.set_distance);
        match self.sighting {
            Some((yaw, earlier)) if length(minus(free, earlier)) < AGREE => {
                if (frame.yaw - yaw).sin().abs() > APART {
                    self.feet = PlanarPoint::new(
                        free.x + (self.feet.x - free.x) * BLEND,
                        free.y + (self.feet.y - free.y) * BLEND,
                    );
                }
            }
            _ => self.sighting = Some((frame.yaw, free)),
        }
    }

    /// The player stands: whatever the camera does, the feet stay.
    fn stand(&mut self, frame: &InputFrame, view: &View) {
        if self.recovering {
            // Whoever moved has most likely left behind what was in the way.
            self.distance += (self.set_distance - self.distance) * (1.0 - BLEND);
            self.feet = view.feet(frame, self.distance);
            self.recovering = self.set_distance - self.distance > LEVEL_SLACK;
        }
        if !self.animator.in_inventory() {
            let from_camera = minus(self.feet, view.feet(frame, 0.0));
            let distance = dot(from_camera, view.forward) / view.flat;
            let aside = dot(from_camera, view.right).abs();
            if DISTANCES.contains(&distance) && aside < PUSHED {
                self.distance = distance;
                let level = distance.round();
                let farther = (distance - level).abs() < LEVEL_SLACK && level > self.set_distance;
                if self.wheel_steps > 0 || farther {
                    self.set_distance = distance;
                }
                self.take_bearings(frame, view);
            } else {
                self.feet = view.feet(frame, self.distance);
            }
        }
        self.seen = view.feet(frame, self.distance);
        self.blend = minus(self.feet, self.seen);
    }
}

#[cfg(test)]
#[path = "body_tests.rs"]
mod tests;
