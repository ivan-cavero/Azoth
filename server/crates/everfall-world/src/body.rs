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

use crate::animation::{Animator, Look, Motion, Pose, Posture, SequenceTable, Support};
use crate::equip_load::EquipLoad;
use crate::weapon::WeaponKind;

mod clock;
mod leap;
mod lunge;
mod pace;
mod posture;
mod support;
mod view;

use self::clock::Clock;
use self::leap::Leap;
use self::lunge::Lunge;
use self::pace::Mover;
use self::posture::{Unconfirmed, Verdict};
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
/// A dodge goes this part of a run.
const DODGE: f32 = 1.29;
/// How far a step may miss the numbers above before the camera distance explains it.
const STEP_SLACK: f32 = 0.07;
/// Steps after which a player who backs away does so at full speed.
const BACKING_STEPS: u8 = 6;
/// Whoever goes aside goes at least this far in one step.
const SLIDES: f32 = 0.02;
/// From this step on. Before it a player only begins to move.
const HELD_STEPS: u8 = 3;
/// The camera of a player who aims, and after how many steps it is where the aim or the wheel
/// wants it.
const AIM_DISTANCE: f32 = 1.0;
const ARRIVES: u32 = 14;
/// A camera this near to where it belongs is there: what is left is an error of the feet.
const NEAR: f32 = 0.35;
/// Nothing holds a camera that is only this much short of it.
const SLIGHT: f32 = 0.15;
/// A player who goes at least this far ahead in a step moves the camera, unless something is in
/// their way for so many steps.
const RUNS: f32 = 0.1;
const BLOCKED_STEPS: u8 = 2;
const FOLLOWS: u8 = 6;
/// A client that draws five times a second leaves out this many steps.
const LONGEST_UNDRAWN: u8 = 4;
/// A camera this far beyond an aim is not that of an aim.
const AIM_DOUBT: f32 = 0.6;
/// So much of that error goes in each step of a player who moves.
const NEARS: f32 = 0.1;
/// While the player moves, a correction takes at most this part of a step from them, so it
/// never turns them round.
const CORRECTS: f32 = 0.6;
/// And this much when they stand, or barely move.
const CREEPS: f32 = 0.03;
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
    clock: Clock,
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
    /// `pace` is what the player does next, not what the camera showed last.
    knows_pace: bool,
    doubt: Doubt,
    going: Going,
    /// Where the camera is if nothing holds it, and for how many steps.
    free_distance: f32,
    free_steps: u32,
    /// How a camera nobody turns comes to a stop behind a player who stands.
    settling: Settling,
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
    idle_steps: u32,
    moving_steps: u8,
    /// Steps left in which the distance of a camera that does not turn is the one the
    /// player set. A player enters the world with any distance.
    wheel_steps: u32,
    look: Look,
    unconfirmed: Option<Unconfirmed>,
    animator: Animator,
}

/// What the camera has not told yet.
#[derive(Debug, Clone, Copy)]
struct Doubt {
    /// Whether `set_distance` is that for sure. Something may hold the camera of a player who
    /// enters.
    set_is_known: bool,
    /// The camera had to tell where the player went since it was last known, so `distance` may
    /// be far off.
    guessed: bool,
    /// The last thing the player did was an attack.
    lunged: bool,
}

/// How a player goes whose steps are known.
#[derive(Debug, Clone, Copy)]
struct Going {
    /// How far in the next step.
    pace: PlanarPoint,
    /// The camera has moved since they began to go, and what they went before it did.
    began: bool,
    owed: f32,
    waited: PlanarPoint,
    /// They go aside and the camera does not.
    stays_aside: bool,
    /// For how many steps the camera stayed behind.
    blocked: u8,
    /// For how many steps it came along at the distance the player set.
    follows: u8,
    /// `pace` is that of this attack, and how far what is left of a run took them.
    lunge: Option<Lunge>,
    run: f32,
}

impl Going {
    const REST: Self = Self {
        pace: PlanarPoint::new(0.0, 0.0),
        began: false,
        owed: 0.0,
        waited: PlanarPoint::new(0.0, 0.0),
        stays_aside: false,
        blocked: 0,
        follows: 0,
        lunge: None,
        run: 0.0,
    };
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

/// How a camera nobody turns came to a stop. One that something holds stops at once; one that
/// reaches its own distance slows down first.
#[derive(Debug, Clone, Copy, Default)]
struct Settling {
    last: Option<(PlanarPoint, Look)>,
    /// How far it went in the last step it moved, and for how many steps it went less each time.
    step: f32,
    slower: u8,
    is_still: bool,
    /// It stands at its own distance.
    is_free: bool,
}

impl Settling {
    fn take(&mut self, camera: PlanarPoint, look: Look) {
        /// It slows down for so many steps, to less than this.
        const SLOWS: u8 = 3;
        const STOPS: f32 = 0.05;
        const STILL: f32 = 0.004;
        let Some((before, _)) = self
            .last
            .replace((camera, look))
            .filter(|last| last.1 == look)
        else {
            *self = Self {
                last: self.last,
                ..Self::default()
            };
            return;
        };
        let step = length(minus(camera, before));
        self.is_still = step < STILL;
        if self.is_still {
            self.is_free |= self.slower >= SLOWS && self.step < STOPS;
            self.slower = 0;
        } else {
            self.is_free = false;
            self.slower = if step < self.step {
                self.slower.saturating_add(1)
            } else {
                0
            };
            self.step = step;
        }
    }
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
            clock: Clock::new(now_ms),
            feet,
            height: 0.0,
            distance: DEFAULT_DISTANCE,
            set_distance: DEFAULT_DISTANCE,
            late_ground: None,
            on_top: 0.0,
            fell: false,
            leap: None,
            knows_pace: true,
            doubt: Doubt {
                set_is_known: false,
                guessed: true,
                lunged: false,
            },
            going: Going::REST,
            free_distance: DEFAULT_DISTANCE,
            free_steps: ARRIVES,
            settling: Settling::default(),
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

    /// Move the body to `feet` on the next control order, dropping a move in progress.
    ///
    /// This is for local test control: the owner's client is not told, so its next
    /// camera frame may move the feet again unless the client agrees with the server.
    pub fn place(&mut self, feet: PlanarPoint, look: Look, now_ms: u32, ground: Option<f32>) {
        self.clock = Clock::new(now_ms);
        self.feet = feet;
        self.seen = feet;
        self.blend = PlanarPoint::new(0.0, 0.0);
        self.height = ground.unwrap_or(self.height);
        self.ground = ground;
        self.late_ground = ground;
        self.on_top = 0.0;
        self.fell = false;
        self.leap = None;
        self.going = Going::REST;
        self.doubt = Doubt {
            set_is_known: false,
            guessed: true,
            lunged: false,
        };
        self.settling = Settling::default();
        self.sighting = None;
        self.heading = None;
        self.drawn = None;
        self.unseen = Unseen::default();
        self.idle_steps = SETTLE_STEPS + 1;
        self.moving_steps = 0;
        self.wheel_steps = WHEEL_STEPS;
        self.look = look;
        self.unconfirmed = None;
        self.recovering = false;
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
        self.clock.at_ms()
    }

    /// What the body does.
    #[must_use]
    pub const fn pose(&self) -> Pose {
        self.animator.pose()
    }

    /// Whether the body's whole-body motion is one that moves the player.
    #[must_use]
    pub fn is_moving(&self) -> bool {
        self.animator.pose().motion.is_moving()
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
            let steps = self.frame_id.map_or(1, |last| frame.id.wrapping_sub(last));
            // While the world loads the camera has no place yet.
            let placed = frame.camera[0] != 0.0 || frame.camera[1] != 0.0;
            if steps == 0 || steps > NEWER || !placed || !frame.is_plausible() {
                continue;
            }
            // The first frame stands for the time the player appeared.
            if self.frame_id.is_some() && !self.clock.count(steps, now_ms) {
                continue;
            }
            self.frame_id = Some(frame.id);
            self.step(frame, sequences);
            self.take_height(frame, ground(self.feet));
            self.check_posture(frame);
        }
    }

    fn step(&mut self, frame: &InputFrame, sequences: &SequenceTable) {
        self.turn_wheel(frame);
        let was_jumping = matches!(self.animator.pose().motion, Motion::Jump(_));
        let support = self.support(frame);
        self.animator.step(
            &frame.actions,
            self.look,
            support,
            self.clock.at_ms(),
            sequences,
        );
        if self.animator.pose().motion == Motion::Climb
            && let Some(yaw) = self.rise.heading()
        {
            self.animator.face(yaw);
        }
        self.aim_camera();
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

        let camera = PlanarPoint::new(frame.camera[0], frame.camera[1]);
        self.settling.take(camera, self.look);
        let view = View::new(frame);
        if self.go_as_known(frame, &view) {
            // The player went where such a player always goes.
        } else if !self.knows_pace && self.idle_steps <= SETTLE_STEPS {
            self.follow_camera(frame, &view);
        } else {
            self.drawn = Some((frame.camera, self.look));
            self.unseen = Unseen::default();
            self.knows_pace = true;
            self.going = Going::REST;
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
        const KEYS: [InputAction; 2] = [InputAction::Crouch, InputAction::Prone];
        /// These make a player who lies down get up. One who stands goes on standing.
        const WEAPONS: [InputAction; 3] = [
            InputAction::FirstWeapon,
            InputAction::SecondWeapon,
            InputAction::Sheathe,
        ];
        let pose = self.animator.pose();
        if self.leap.is_some() || pose.motion == Motion::Climb {
            self.unconfirmed = None;
            return;
        }
        let pressed = |keys: &[InputAction]| keys.iter().any(|&key| frame.actions.contains(key));
        if pressed(&KEYS) || (pose.posture != Posture::Stand && pressed(&WEAPONS)) {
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
            .filter(|(ground, late)| {
                (ground - late).abs() < LATE && frame.pitch.abs() < LEVEL && !self.doubt.guessed
            })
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
        } else if !settled && !self.doubt.lunged {
            // An attack climbs nothing, and a wrong camera distance would show that it does.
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
        self.doubt.set_is_known = true;
        self.wheel_steps = WHEEL_STEPS;
    }

    /// Keep where the camera belongs: close to a player who aims.
    fn aim_camera(&mut self) {
        let free = if self.animator.aims() {
            AIM_DISTANCE
        } else {
            self.set_distance
        };
        self.free_steps = if free.to_bits() == self.free_distance.to_bits() {
            self.free_steps.saturating_add(1)
        } else {
            0
        };
        self.free_distance = free;
    }

    /// The furthest the camera can be now, once it had the time to come close.
    fn furthest_camera(&self) -> f32 {
        if self.free_steps >= ARRIVES && (self.doubt.set_is_known || self.animator.aims()) {
            self.free_distance
        } else {
            *DISTANCES.end()
        }
    }

    /// Move a player whose steps are known, and take the camera distance from it. The camera
    /// still tells how far aside they go. Returns whether they move that way.
    fn go_as_known(&mut self, frame: &InputFrame, view: &View) -> bool {
        let pose = self.animator.pose();
        let moves = pose.motion.is_moving();
        let going = Mover {
            pose,
            actions: &frame.actions,
            load: self.animator.load(),
            aims: self.animator.aims(),
            kind: self.animator.worn(),
            since_ms: self
                .clock
                .at_ms()
                .wrapping_sub(pose.full_body.sequence_since_ms),
        };
        let Some(gone) = self.next_step(frame, &going, view) else {
            return false;
        };
        let strikes = self.going.lunge.is_some();
        if !moves && !strikes && length(gone) <= 0.0 {
            return false;
        }
        self.knows_pace = true;
        self.doubt.lunged = strikes;
        let camera = (frame.camera, self.look);
        if self.drawn == Some(camera) && self.go_unseen(gone, &going, view) {
            return true;
        }
        self.going.began = moves && self.drawn != Some(camera);
        self.drawn = Some(camera);
        self.unseen = Unseen::default();
        self.sighting = None;
        let shown = minus(view.feet(frame, self.distance), self.seen);
        let (shown, shown_aside) = (dot(shown, view.forward), dot(shown, view.right));
        let (ahead, aside) = (dot(gone, view.forward), dot(gone, view.right));
        let owed = core::mem::take(&mut self.going.owed);
        let waited = core::mem::replace(&mut self.going.waited, PlanarPoint::new(0.0, 0.0));
        if shown > ahead + RUNS && owed > RUNS {
            // They had begun long before the client drew it.
            self.going.pace = waited;
        }
        let stays_aside = aside.abs() > 2.0 * SLIDES && shown_aside * aside.signum() < SLIDES;
        self.going.stays_aside = stays_aside;
        let ahead = if stays_aside && !matches!(pose.motion, Motion::Dodge(_)) {
            // Who cannot go aside may not go back either: that is for the camera to show.
            shown.max(ahead.min(0.0)).min(ahead.max(0.0))
        } else {
            shown.max(ahead).min(ahead + owed)
        };
        self.take_distance(ahead, shown, view);
        let told = self.distance;
        self.keep_distance();
        if strikes && self.distance > told {
            // No camera goes past the player, and one that says so does not take them along.
            let past = (self.distance - told) * view.flat;
            let feet = view.feet(frame, self.distance);
            self.go_to(PlanarPoint::new(
                feet.x - view.forward.x * past,
                feet.y - view.forward.y * past,
            ));
            return true;
        }
        if (self.free_distance - self.distance).abs() < NEAR && self.free_steps >= ARRIVES {
            self.distance += (self.free_distance - self.distance) * NEARS;
        }
        self.go_to(view.feet(frame, self.distance));
        true
    }

    /// How far the player went in this step, and what they do in the next one. `None` when only
    /// the camera can tell.
    fn next_step(
        &mut self,
        frame: &InputFrame,
        going: &Mover<'_>,
        view: &View,
    ) -> Option<PlanarPoint> {
        const REST: PlanarPoint = PlanarPoint::new(0.0, 0.0);
        let motion = going.pose.motion;
        // An attack stops as it ends.
        let before = if self.going.lunge.is_some() {
            REST
        } else {
            self.going.pace
        };
        let known = self.knows_pace || motion.is_moving() || motion.is_attack();
        let Some(next) = going.pace(before, view).filter(|_| known) else {
            if !self.going.began {
                self.going.pace = REST;
            }
            self.knows_pace = false;
            self.going.lunge = None;
            return None;
        };
        let mut gone = core::mem::replace(&mut self.going.pace, next);
        let mut lunge = self.going.lunge;
        if let Some(lunge) = &mut lunge {
            let (sin, cos) = lunge.yaw.sin_cos();
            let ahead = PlanarPoint::new(-sin, cos);
            let shown = (self.drawn != Some((frame.camera, self.look))).then(|| {
                let shown = minus(view.feet(frame, self.distance), self.seen);
                dot(shown, ahead)
            });
            let (step, left) = lunge.step(frame, self.going.run, shown);
            gone = PlanarPoint::new(ahead.x * (step + left), ahead.y * (step + left));
            self.going.run = left;
        } else {
            self.going.run = length(gone);
        }
        self.going.lunge = motion.is_attack().then_some(Lunge {
            kind: going.kind,
            motion,
            since_ms: going.since_ms,
            yaw: going.pose.yaw,
            gone: lunge
                .filter(|last| last.motion == motion && last.since_ms < going.since_ms)
                .map_or(0.0, |last| last.gone),
        });
        Some(gone)
    }

    /// The camera is where it was. Either the client did not draw, and the player went on, or
    /// something is in their way. Returns `false` when it takes too long for the first.
    fn go_unseen(&mut self, gone: PlanarPoint, going: &Mover<'_>, view: &View) -> bool {
        let motion = going.pose.motion;
        let ahead = dot(gone, view.forward);
        let dodges = matches!(motion, Motion::Dodge(_));
        let waits = motion.is_moving() && (dodges || !self.going.began) || self.going.owed > 0.0;
        if waits && ahead > -SLIDES && !motion.is_attack() {
            // Nothing holds the camera of a player who goes away from it, so they have not
            // begun to, something is in their way, or the client did not draw it yet.
            self.unseen.steps = self.unseen.steps.saturating_add(1);
            if !dodges {
                self.going.pace = gone;
            }
            let waited = self.going.waited;
            self.going.owed += dot(waited, view.forward).max(ahead).max(0.0);
            self.going.waited = going.pace(waited, view).unwrap_or(gone);
            return true;
        }
        if motion.is_attack() && ahead > -SLIDES {
            // It hits something, or the client did not draw it. That shows a few steps later.
            self.unseen.steps = self.unseen.steps.saturating_add(1);
            self.going.owed = if self.unseen.steps > LONGEST_UNDRAWN {
                0.0
            } else {
                self.going.owed + ahead.max(0.0)
            };
            return true;
        }
        if self.unseen.steps >= LONGEST_UNDRAWN {
            return false;
        }
        self.unseen.steps += 1;
        if self.going.blocked < BLOCKED_STEPS {
            self.seen = PlanarPoint::new(self.seen.x + gone.x, self.seen.y + gone.y);
            self.feet = PlanarPoint::new(self.feet.x + gone.x, self.feet.y + gone.y);
        }
        true
    }

    /// Take the camera distance from a player who went `ahead` while the camera, at the old
    /// distance, would show that they went `shown`.
    fn take_distance(&mut self, ahead: f32, shown: f32, view: &View) {
        // An attack that hits something stops at once.
        let patience = if self.going.lunge.is_some() {
            1
        } else {
            BLOCKED_STEPS
        };
        let least = if self.going.blocked < patience {
            RUNS
        } else {
            SLIDES
        };
        // Only a player whose way is blocked leaves the camera where it is.
        let is_blocked = ahead > least && shown < SLIDES;
        self.going.blocked = if (is_blocked || self.going.stays_aside) && self.free_steps >= ARRIVES
        {
            self.going.blocked.saturating_add(1)
        } else {
            0
        };
        if self.going.blocked < patience || !is_blocked {
            self.distance += (ahead - shown) / view.flat;
        } else if !self.doubt.set_is_known && !self.animator.aims() {
            // It took these steps for a camera that something had held.
            let further = (self.distance - self.set_distance).max(0.0) * (1.0 - BLEND);
            self.distance -= further;
            // The feet go back slowly.
            let (x, y) = (
                view.forward.x * further * view.flat,
                view.forward.y * further * view.flat,
            );
            self.seen = PlanarPoint::new(self.seen.x - x, self.seen.y - y);
            self.blend = PlanarPoint::new(self.blend.x + x, self.blend.y + y);
        }
        // The camera of a player who runs from what holds it does not come along.
        let follows = ahead > RUNS
            && shown > RUNS
            && !self.animator.aims()
            && (self.set_distance - self.distance).abs() < SLIGHT;
        self.going.follows = if follows {
            self.going.follows.saturating_add(1)
        } else {
            0
        };
        self.doubt.set_is_known |= self.going.follows >= FOLLOWS;
    }

    /// Keep the camera distance to what is possible.
    fn keep_distance(&mut self) {
        // Much further away, the player does not aim as their keys tell.
        let furthest = self.furthest_camera();
        let furthest = if self.animator.aims() && self.distance > furthest + AIM_DOUBT {
            *DISTANCES.end()
        } else {
            furthest
        };
        self.distance = self.distance.min(furthest).max(*DISTANCES.start());
    }

    /// The camera shows the feet at `seen`: go there, and pay back a part of what they were off.
    fn go_to(&mut self, seen: PlanarPoint) {
        let step = length(minus(seen, self.seen));
        let off = length(self.blend);
        let paid = (off * (1.0 - BLEND)).min((step * CORRECTS).max(CREEPS));
        let left = if off > paid { 1.0 - paid / off } else { 0.0 };
        self.blend = PlanarPoint::new(self.blend.x * left, self.blend.y * left);
        self.seen = seen;
        self.feet = PlanarPoint::new(seen.x + self.blend.x, seen.y + self.blend.y);
    }

    /// The player moves: the camera carries the feet along.
    fn follow_camera(&mut self, frame: &InputFrame, view: &View) {
        self.doubt.guessed = true;
        self.doubt.lunged = self.animator.pose().motion.is_attack();
        if self.wheel_steps > 0 && !self.animator.aims() {
            self.distance += (self.set_distance - self.distance) * WHEEL_SPEED;
        }
        self.sighting = None;
        let pose = self.animator.pose();
        // How far the keys can take the player away from the camera in this step.
        let heading = if let Motion::Dodge(way) = pose.motion {
            let (x, y) = way.rolls(pose.yaw);
            Some(dot(PlanarPoint::new(x, y), view.forward) * DODGE)
        } else {
            pose.motion.ahead(pose.posture, &frame.actions)
        };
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
        } else if self.distance < self.free_distance {
            // Something held the camera close. It falls back before the player runs ahead,
            // and no attack takes a player backwards.
            let missing = (unseen.expected - advance).max(0.0);
            self.distance = (self.distance + missing).min(self.free_distance);
            self.recovering |= pose.motion.is_attack();
        }
        self.keep_distance();
        let seen = view.feet(frame, self.distance);
        let steps = f32::from(unseen.steps + 1);
        // The first step also takes up what the feet were off while the player stood.
        self.going.pace = if self.moving_steps == 1 {
            PlanarPoint::new(0.0, 0.0)
        } else {
            let gone = minus(seen, self.seen);
            PlanarPoint::new(gone.x / steps, gone.y / steps)
        };
        if unseen.steps > 0 {
            self.blend = minus(self.feet, seen);
        }
        self.go_to(seen);
    }

    /// The client has not drawn since the last step, so its camera shows an old place. The
    /// player goes on as before, or comes to rest.
    fn go_on(&mut self) {
        /// A player who lets go of the keys still slides this many steps.
        const SLIDE_STEPS: u32 = 2;
        self.feet = if self.idle_steps <= SLIDE_STEPS {
            PlanarPoint::new(
                self.feet.x + self.going.pace.x,
                self.feet.y + self.going.pace.y,
            )
        } else {
            let off = minus(self.feet, self.seen);
            PlanarPoint::new(self.seen.x + off.x * BLEND, self.seen.y + off.y * BLEND)
        };
    }

    /// Correct the feet from two directions of a camera that nothing holds close.
    fn take_bearings(&mut self, frame: &InputFrame, view: &View) {
        let free = view.feet(frame, self.free_distance);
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

    /// Correct the feet of a player who stands from a camera that came to rest where it belongs.
    fn settle(&mut self, frame: &InputFrame, view: &View) {
        // The camera of a player who lies down is closer, and further to the middle.
        if self.animator.pose().posture != Posture::Stand {
            return;
        }
        // How far aside the player stands does not depend on the camera distance.
        if self.settling.is_still && self.distance > AIM_DISTANCE - LEVEL_SLACK {
            let aside = dot(minus(view.feet(frame, 0.0), self.feet), view.right) * (1.0 - BLEND);
            self.feet = PlanarPoint::new(
                self.feet.x + view.right.x * aside,
                self.feet.y + view.right.y * aside,
            );
        }
        if self.free_steps < ARRIVES || self.wheel_steps > 0 {
            return;
        }
        let short = self.free_distance - self.distance;
        if self.animator.aims() && (self.set_distance - self.distance).abs() < NEAR {
            // It is where it belongs without an aim, whatever the keys tell.
            return;
        }
        if short < -NEAR && !self.doubt.set_is_known && !self.animator.aims() {
            // It was held when they entered, and is no more.
            if self.settling.is_free {
                self.set_distance = self.distance.round();
                self.doubt.set_is_known = true;
            }
            return;
        }
        // A wall can also slow a camera down, so that alone does not deny a known way.
        let is_free =
            short < SLIGHT || (self.settling.is_free && (self.doubt.guessed || short < NEAR));
        self.doubt.guessed &= !self.settling.is_still || short.abs() > LEVEL_SLACK;
        if self.settling.is_still && (short < 0.0 || is_free) {
            self.doubt.guessed = false;
            self.doubt.lunged = false;
            let off = minus(view.feet(frame, self.free_distance), self.feet);
            let left = length(off);
            let paid = (left * (1.0 - BLEND)).min(CREEPS);
            if left > LEVEL_SLACK {
                self.feet = PlanarPoint::new(
                    self.feet.x + off.x * paid / left,
                    self.feet.y + off.y * paid / left,
                );
            }
        }
    }

    /// The player stands: whatever the camera does, the feet stay.
    fn stand(&mut self, frame: &InputFrame, view: &View) {
        if self.recovering {
            // Whoever moved has most likely left behind what was in the way.
            self.distance += (self.free_distance - self.distance) * (1.0 - BLEND);
            self.feet = view.feet(frame, self.distance);
            self.recovering = self.free_distance - self.distance > LEVEL_SLACK;
        }
        if !self.animator.in_inventory() {
            let from_camera = minus(self.feet, view.feet(frame, 0.0));
            let distance = dot(from_camera, view.forward) / view.flat;
            let aside = dot(from_camera, view.right).abs();
            if DISTANCES.contains(&distance) && aside < PUSHED {
                self.distance = distance;
                let level = distance.round();
                let farther = (distance - level).abs() < LEVEL_SLACK && level > self.set_distance;
                let farther = farther && self.settling.is_still;
                if !self.animator.aims() && (self.wheel_steps > 0 || farther) {
                    self.set_distance = distance;
                    self.free_distance = distance;
                    self.doubt.set_is_known |=
                        self.settling.is_still && (distance - level).abs() < LEVEL_SLACK;
                }
                self.take_bearings(frame, view);
                self.settle(frame, view);
            } else {
                self.feet = view.feet(frame, self.distance);
            }
        }
        self.seen = view.feet(frame, self.distance);
        self.blend = minus(self.feet, self.seen);
    }
}

#[cfg(test)]
mod replay;
#[cfg(test)]
#[path = "body_tests.rs"]
mod tests;
