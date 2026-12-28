//! Weapon actions that play on the arms while the body stands or walks: casts, shots,
//! aiming and reloads. Swings and guards are whole-body motions and live in `motion`.
//!
//! Every number was read from the owner's own client, one sample each 50 ms
//! (`research/findings/2026-12-28-observer-cast-clock-restarted.md`). What nobody
//! measured has no number here, and that finding lists it.

use everfall_wire::{InputAction, InputActions};

use super::Playing;
use super::stance::CHARGE_MS;
use crate::weapon::WeaponKind;

/// Script states of the client's `player` script.
const SHOOT: u16 = 32;
const AIM: u16 = 35;
const RELOAD: u16 = 38;
const AIM_POSE: u16 = 45;

/// The body goes on aiming this long after the arms begin to come down.
const AIM_LINGERS_MS: u32 = 100;
/// A gun that was away this long is loaded when it comes back, counted from the end of
/// putting it away or from the key of the other weapon. One away for 1,350 ms was not.
const AWAY_LOADS_MS: u32 = 1_750;

/// The action bits of one step, read in one place.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct ActionInput {
    /// `InputAction::Block` (mouse2): block for melee, aim for ranged.
    pub(super) secondary: bool,
    /// `InputAction::AttackPressed` (mouse1 went down).
    pub(super) attack_pressed: bool,
    /// `InputAction::AttackHeld` (mouse1 still down).
    pub(super) attack_held: bool,
}

impl ActionInput {
    pub(super) fn read(actions: &InputActions) -> Self {
        Self {
            secondary: actions.contains(InputAction::Block),
            attack_pressed: actions.contains(InputAction::AttackPressed),
            attack_held: actions.contains(InputAction::AttackHeld),
        }
    }

    const fn button(self) -> bool {
        self.attack_pressed || self.attack_held
    }
}

/// A sequence and how long it plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Clip {
    sequence: u16,
    lasts_ms: u32,
}

const fn clip(sequence: u16, lasts_ms: u32) -> Clip {
    Clip { sequence, lasts_ms }
}

/// Something else a player asks for while the arms cast or shoot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Wish {
    Dodge,
    OtherWeapon,
    PutAway,
}

/// What the owner's client does with a [`Wish`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Answer {
    Now,
    /// Not yet, and it remembers the key.
    Later,
    Never,
}

/// When a cast or a shot gives way, in milliseconds from the start of its clip.
#[derive(Debug, PartialEq, Eq)]
struct Leaves {
    /// A dodge asked for until here starts at once.
    dodge_until: Option<u32>,
    /// A later one waits for this. `None` ignores it.
    dodge: Option<u32>,
    /// The key of the other weapon waits for this.
    weapon: u32,
    /// The key that puts the weapon away counts from here on. `None` ignores it.
    put_away: Option<u32>,
}

/// `dodge_until`, `dodge` and `weapon` of a cast. No cast was seen put away.
const fn cast_leaves(dodge_until: Option<u32>, dodge: u32, weapon: u32) -> Leaves {
    Leaves {
        dodge_until,
        dodge: Some(dodge),
        weapon,
        put_away: None,
    }
}

/// A weapon that casts.
#[derive(Debug, PartialEq, Eq)]
struct Magic {
    /// While the button is down, at most [`CHARGE_MS`], by the place in the chain.
    windups: &'static [u16],
    /// The light casts, in the order a chain plays them.
    lights: &'static [Clip],
    /// When the next light cast of a chain starts, after a light cast and after a heavy one.
    chain_ms: u32,
    heavy_chain_ms: u32,
    /// The heavy casts, in the same order.
    heavies: &'static [Clip],
    light_leaves: Leaves,
    heavy_leaves: Leaves,
    /// The right button waits this long into a light cast, and into a heavy one.
    light_right_ms: u32,
    heavy_right_ms: u32,
    /// What the right button plays while held and once released, for a weapon without a guard.
    channel: Option<(u16, Clip)>,
}

/// A channel lasts at least this long, however short the button was down.
const SHORTEST_CHANNEL_MS: u32 = 300;
/// A press this long into a cast chains the next one. One 50 ms earlier does not.
/// shortcut: into a heavy cast the earliest press tried was at 300 ms.
const CHAIN_PRESS_MS: u32 = 250;

const FIRE_STAFF: Magic = Magic {
    windups: &[131],
    lights: &[clip(3949, 1_200)],
    chain_ms: 950,
    heavy_chain_ms: 850,
    heavies: &[clip(3575, 1_100)],
    light_leaves: cast_leaves(Some(50), 600, 950),
    heavy_leaves: cast_leaves(None, 450, 900),
    light_right_ms: 950,
    heavy_right_ms: 900,
    channel: None,
};

const LIFE_STAFF: Magic = Magic {
    windups: &[933],
    lights: &[clip(139, 1_200)],
    chain_ms: 950,
    heavy_chain_ms: 850,
    heavies: &[clip(140, 1_250)],
    light_leaves: cast_leaves(None, 600, 950),
    heavy_leaves: cast_leaves(None, 600, 900),
    light_right_ms: 950,
    heavy_right_ms: 900,
    channel: None,
};

const ICE_GAUNTLET: Magic = Magic {
    windups: &[3623],
    lights: &[clip(103, 1_350)],
    chain_ms: 900,
    heavy_chain_ms: 800,
    heavies: &[clip(2617, 1_050)],
    light_leaves: cast_leaves(Some(50), 700, 900),
    heavy_leaves: cast_leaves(None, 700, 800),
    light_right_ms: 900,
    heavy_right_ms: 800,
    channel: None,
};

const VOID_GAUNTLET: Magic = Magic {
    windups: &[115, 117],
    lights: &[clip(118, 1_650), clip(119, 1_700)],
    chain_ms: 900,
    heavy_chain_ms: 750,
    heavies: &[clip(2426, 1_650), clip(4937, 1_700)],
    light_leaves: cast_leaves(Some(50), 700, 900),
    heavy_leaves: cast_leaves(Some(150), 600, 800),
    light_right_ms: 750,
    heavy_right_ms: 800,
    channel: Some((120, clip(127, 1_350))),
};

#[derive(Debug, PartialEq, Eq)]
struct Reload {
    /// Nothing cuts this.
    start: Clip,
    /// The weapon is loaded by now. Aiming ends this earlier.
    finish: Option<(Clip, u32)>,
    /// With the aim held, a press from here on shoots after the reload. Without the aim no
    /// press does, 350 and 450 ms in included.
    press_ms: u32,
    /// Without the aim, a press shoots at once from here on.
    leaves_ms: u32,
}

/// How the bow shoots while aiming: when the button comes up again. Then it takes the next
/// arrow while the aim is held.
#[derive(Debug, PartialEq, Eq)]
struct Nock {
    /// While the button is still down.
    pull: u16,
    clip: Clip,
    /// A press from here on asks for the next shot, and when that starts at the earliest.
    press_ms: u32,
    shot_ms: u32,
    /// What follows an aimed shot instead once the aim is released.
    released: Clip,
}

/// A weapon that aims and shoots.
#[derive(Debug, PartialEq, Eq)]
struct Ranged {
    /// The whole body, standing, while it aims.
    aim_idle: u16,
    aim_pose: u16,
    /// The same two while it walks.
    walk: u16,
    walk_pose: u16,
    ready: Clip,
    /// A shot asked for before the weapon is up starts here.
    ready_shot_ms: u32,
    /// And so does a dodge.
    ready_dodge_ms: u32,
    aim: u16,
    lower: Clip,
    /// Aiming again waits this long. shortcut: measured for the bow only.
    lower_leaves_ms: u32,
    /// A dodge asked for as the weapon begins to come down starts here.
    lower_dodge_ms: u32,
    /// A shot from the hip.
    shot: Clip,
    /// The shot that empties the weapon ends here, for the reload.
    last_shot_ms: u32,
    /// `AimPose` of a shot from the hip, and from when to when it plays.
    shot_pose: (u16, u32, u32),
    /// When the shot from the hip gives way.
    shot_leaves: Leaves,
    /// A shot while aiming.
    aimed_shot: Clip,
    /// A dodge asked for during it starts here. `None` ignores it.
    aimed_dodge_ms: Option<u32>,
    nock: Option<Nock>,
    /// From when a press during a shot is known to ask for another, and when that one
    /// starts. `None` ignores the press.
    chain: Option<(u32, u32)>,
    /// Shots before the reload, and the reload. The bow has none.
    reload: Option<(u8, Reload)>,
}

impl Ranged {
    fn is_empty(&self, spent: u8) -> bool {
        self.reload
            .as_ref()
            .is_some_and(|&(shots, _)| spent >= shots)
    }
}

const MUSKET: Ranged = Ranged {
    aim_idle: 4028,
    aim_pose: 405,
    walk: 2096,
    walk_pose: 404,
    ready: clip(3543, 250),
    ready_shot_ms: 250,
    ready_dodge_ms: 300,
    aim: 4248,
    lower: clip(3526, 1_000),
    lower_leaves_ms: 0,
    lower_dodge_ms: 100,
    shot: clip(73, 1_100),
    last_shot_ms: 1_100,
    shot_pose: (415, 100, 1_100),
    shot_leaves: Leaves {
        dodge_until: None,
        dodge: None,
        weapon: 1_250,
        put_away: None,
    },
    aimed_shot: clip(1534, 300),
    aimed_dodge_ms: None,
    nock: None,
    chain: None,
    reload: Some((
        1,
        Reload {
            start: clip(887, 600),
            finish: Some((clip(1715, 900), 600)),
            press_ms: 200,
            leaves_ms: u32::MAX,
        },
    )),
};

const BLUNDERBUSS: Ranged = Ranged {
    aim_idle: 4026,
    aim_pose: 407,
    walk: 1070,
    walk_pose: 406,
    ready: clip(4224, 150),
    ready_shot_ms: 300,
    ready_dodge_ms: 0,
    aim: 4247,
    lower: clip(4240, 100),
    lower_leaves_ms: 0,
    lower_dodge_ms: 0,
    shot: clip(96, 900),
    last_shot_ms: 800,
    shot_pose: (415, 0, 900),
    shot_leaves: Leaves {
        dodge_until: Some(150),
        dodge: Some(600),
        weapon: 950,
        put_away: None,
    },
    aimed_shot: clip(93, 750),
    aimed_dodge_ms: Some(600),
    nock: None,
    chain: None,
    reload: Some((
        2,
        Reload {
            start: clip(95, 600),
            finish: None,
            press_ms: 350,
            leaves_ms: 550,
        },
    )),
};

const BOW: Ranged = Ranged {
    aim_idle: 4007,
    aim_pose: 421,
    walk: 1245,
    walk_pose: 420,
    ready: clip(2224, 400),
    ready_shot_ms: 350,
    ready_dodge_ms: 300,
    aim: 3301,
    lower: clip(2957, 800),
    lower_leaves_ms: 400,
    lower_dodge_ms: 100,
    shot: clip(4719, 1_600),
    last_shot_ms: 1_600,
    shot_pose: (4169, 50, 950),
    shot_leaves: Leaves {
        dodge_until: Some(150),
        dodge: Some(1_000),
        weapon: 1_000,
        put_away: Some(1_000),
    },
    aimed_shot: clip(34, 450),
    aimed_dodge_ms: Some(450),
    nock: Some(Nock {
        pull: 28,
        clip: clip(2205, 1_150),
        press_ms: 350,
        shot_ms: 650,
        released: clip(1732, 1_000),
    }),
    chain: Some((500, 950)),
    reload: None,
};

/// What the two mouse buttons do with a weapon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Buttons {
    /// Swing and guard with the whole body.
    Melee,
    Magic(&'static Magic),
    Ranged(&'static Ranged),
}

const fn buttons(kind: WeaponKind) -> Buttons {
    match kind {
        WeaponKind::FireStaff => Buttons::Magic(&FIRE_STAFF),
        WeaponKind::LifeStaff => Buttons::Magic(&LIFE_STAFF),
        WeaponKind::IceGauntlet => Buttons::Magic(&ICE_GAUNTLET),
        WeaponKind::VoidGauntlet => Buttons::Magic(&VOID_GAUNTLET),
        WeaponKind::Musket => Buttons::Ranged(&MUSKET),
        WeaponKind::Blunderbuss => Buttons::Ranged(&BLUNDERBUSS),
        WeaponKind::Bow => Buttons::Ranged(&BOW),
        _ => Buttons::Melee,
    }
}

/// Whether the left button swings this weapon with the whole body.
pub(super) const fn swings(kind: WeaponKind) -> bool {
    matches!(buttons(kind), Buttons::Melee)
}

/// Whether the right button raises a guard with this weapon.
pub(super) const fn guards(kind: WeaponKind) -> bool {
    match buttons(kind) {
        Buttons::Melee => true,
        Buttons::Magic(magic) => magic.channel.is_none(),
        Buttons::Ranged(_) => false,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    WindUp { place: usize },
    Cast { place: usize },
    Heavy { place: usize },
    Channel,
    ChannelEnd,
    Shot,
    Pull,
    AimedShot,
    Nock,
    NockReleased,
    ReloadStart,
    ReloadFinish,
    Ready,
    Aim,
    Lower,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Run {
    phase: Phase,
    playing: Playing,
}

impl Run {
    /// A new state, also when the one before it had the same number: the owner's client
    /// starts state 32 again for the cast after a windup and for each cast of a chain.
    const fn start(phase: Phase, state: u16, sequence: u16, now_ms: u32) -> Self {
        Self {
            phase,
            playing: Playing {
                state,
                state_since_ms: now_ms,
                sequence: Some(sequence),
                sequence_since_ms: now_ms,
            },
        }
    }

    /// The next sequence of the same state.
    const fn follow(self, phase: Phase, sequence: u16, now_ms: u32) -> Self {
        Self {
            phase,
            playing: Playing {
                sequence: Some(sequence),
                sequence_since_ms: now_ms,
                ..self.playing
            },
        }
    }
}

/// Whether the arms can take an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hands {
    Free,
    /// The arms or the whole body do something else.
    Busy,
}

/// What the action path adds over the ordinary motion and arms this step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct ActionOverlay {
    /// Full-body idle sequence while aiming (layer 0 state 30).
    pub(super) idle: Option<u16>,
    /// Full-body and `AimPose` sequence of a player who walks while aiming (state 26).
    pub(super) walk: Option<(u16, u16)>,
    /// The arms.
    pub(super) upper: Option<Playing>,
    /// Third layer (`AimPose`, state 45).
    pub(super) aim: Option<Playing>,
}

/// The action of the drawn weapon.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Actions {
    kind: Option<WeaponKind>,
    run: Option<Run>,
    /// The next attack of a chain was asked for.
    queued: bool,
    /// The key of the other weapon waits for the end of the shot, which then goes on past
    /// its reload.
    leaving: bool,
    /// Shots since the last reload.
    spent: u8,
    /// When the aim began.
    aim: Option<u32>,
    /// Since when the weapon is out of the hands.
    away: Option<u32>,
}

impl Actions {
    /// Whether the right button still has to wait for a heavy cast.
    pub(super) fn holds_secondary(&self, now_ms: u32) -> bool {
        match (self.kind.map(buttons), self.run) {
            (Some(Buttons::Magic(magic)), Some(run))
                if matches!(run.phase, Phase::Heavy { .. }) =>
            {
                elapsed(run, now_ms) < magic.heavy_right_ms
            }
            (Some(Buttons::Magic(magic)), Some(run)) if matches!(run.phase, Phase::Cast { .. }) => {
                elapsed(run, now_ms) < magic.light_right_ms
            }
            _ => false,
        }
    }

    /// What the arms say to another key. Aiming, channels, windups and reloads let go at once.
    ///
    /// A dodge that has to wait goes where the keys point once it starts, not where they did
    /// when it was asked for.
    ///
    /// shortcut: a change of weapon was not measured during an aimed shot, the nocking, and
    /// while the aim goes up or down, so those let go at once too.
    pub(super) fn answer(&mut self, wish: Wish, now_ms: u32) -> Answer {
        let (Some(kind), Some(run)) = (self.kind, self.run) else {
            return Answer::Now;
        };
        let elapsed = elapsed(run, now_ms);
        let from = |from_ms| match from_ms {
            Some(from_ms) if elapsed >= from_ms => Answer::Now,
            Some(_) => Answer::Later,
            None => Answer::Never,
        };
        let leaves = match (buttons(kind), run.phase) {
            (Buttons::Magic(magic), Phase::Cast { .. }) => &magic.light_leaves,
            (Buttons::Magic(magic), Phase::Heavy { .. }) => &magic.heavy_leaves,
            (Buttons::Ranged(ranged), Phase::Shot) => &ranged.shot_leaves,
            (Buttons::Ranged(ranged), Phase::AimedShot) if wish == Wish::Dodge => {
                return from(ranged.aimed_dodge_ms);
            }
            (Buttons::Ranged(ranged), Phase::Ready) if wish == Wish::Dodge => {
                return from(Some(ranged.ready_dodge_ms));
            }
            (Buttons::Ranged(ranged), Phase::Lower) if wish == Wish::Dodge => {
                return from(Some(ranged.lower_dodge_ms));
            }
            (_, Phase::AimedShot | Phase::Ready) if wish == Wish::PutAway => return Answer::Never,
            _ => return Answer::Now,
        };
        match wish {
            Wish::Dodge if leaves.dodge_until.is_some_and(|until| elapsed <= until) => Answer::Now,
            Wish::Dodge => from(leaves.dodge),
            Wish::OtherWeapon => {
                self.leaving = true;
                from(Some(leaves.weapon))
            }
            Wish::PutAway if from(leaves.put_away) == Answer::Now => Answer::Now,
            Wish::PutAway => Answer::Never,
        }
    }

    /// Whether the body aims, which walks slowly and brings the camera close.
    pub(super) const fn aims(&self) -> bool {
        self.aim.is_some()
    }

    /// Whether the weapon has to be loaded before it can aim or shoot.
    pub(super) fn is_empty(&self) -> bool {
        matches!(self.kind.map(buttons), Some(Buttons::Ranged(ranged)) if ranged.is_empty(self.spent))
    }

    /// The weapon leaves the hands for the other one.
    pub(super) fn leave(&mut self, now_ms: u32) {
        self.stop(now_ms);
        self.away = Some(now_ms);
    }

    fn stop(&mut self, now_ms: u32) {
        if let (Some(Buttons::Ranged(ranged)), Some(run)) = (self.kind.map(buttons), self.run)
            && run.phase == Phase::Shot
            && let Some(until_ms) = ranged.shot_leaves.dodge_until
            && elapsed(run, now_ms) <= until_ms
        {
            // It ended before the shot left.
            self.spent = self.spent.saturating_sub(1);
        }
        self.run = None;
        self.queued = false;
        self.leaving = false;
        self.aim = None;
    }

    /// Follow one step's buttons with the drawn weapon, `None` while it is not in the hands.
    ///
    /// With busy hands nothing plays, and what played is over. An empty weapon reloads from
    /// the start afterwards.
    pub(super) fn step(
        &mut self,
        kind: Option<WeaponKind>,
        input: ActionInput,
        hands: Hands,
        now_ms: u32,
    ) -> ActionOverlay {
        let Some(kind) = kind else {
            self.stop(now_ms);
            if hands == Hands::Free {
                self.away.get_or_insert(now_ms);
            }
            return ActionOverlay::default();
        };
        if self.kind != Some(kind) {
            *self = Self {
                kind: Some(kind),
                ..Self::default()
            };
        }
        if let Some(away_ms) = self.away.take()
            && now_ms.wrapping_sub(away_ms) >= AWAY_LOADS_MS
        {
            self.spent = 0;
        }
        match buttons(kind) {
            _ if hands == Hands::Busy => {
                self.stop(now_ms);
                ActionOverlay::default()
            }
            Buttons::Melee => ActionOverlay::default(),
            Buttons::Magic(magic) => {
                self.run = self.next_cast(magic, input, now_ms);
                ActionOverlay {
                    upper: self.run.map(|run| run.playing),
                    ..ActionOverlay::default()
                }
            }
            Buttons::Ranged(ranged) => {
                self.run = self.next_shot(ranged, input, now_ms);
                self.aim_overlay(ranged, input, now_ms)
            }
        }
    }

    fn next_cast(&mut self, magic: &Magic, input: ActionInput, now_ms: u32) -> Option<Run> {
        let start = |phase, sequence| Some(Run::start(phase, SHOOT, sequence, now_ms));
        let light = |place: usize| start(Phase::Cast { place }, magic.lights[place].sequence);
        let windup = |place| start(Phase::WindUp { place }, magic.windups[place]);
        if let Some(run) = self.run {
            let elapsed = elapsed(run, now_ms);
            match (run.phase, magic.channel) {
                (Phase::WindUp { place }, _) if !input.button() => return light(place),
                (Phase::WindUp { place }, _) if elapsed >= CHARGE_MS => {
                    return start(Phase::Heavy { place }, magic.heavies[place].sequence);
                }
                (Phase::WindUp { .. }, _) => return Some(run),
                (Phase::Cast { place } | Phase::Heavy { place }, _) => {
                    let (chain_ms, lasts_ms) = match run.phase {
                        Phase::Cast { .. } => (magic.chain_ms, magic.lights[place].lasts_ms),
                        _ => (magic.heavy_chain_ms, magic.heavies[place].lasts_ms),
                    };
                    let chains = (CHAIN_PRESS_MS..=chain_ms).contains(&elapsed);
                    self.queued |= input.attack_pressed && !input.secondary && chains;
                    if elapsed < chain_ms && !input.secondary {
                        return Some(run);
                    }
                    if core::mem::take(&mut self.queued) && !input.secondary {
                        let next = (place + 1) % magic.lights.len();
                        return if input.button() {
                            windup(next)
                        } else {
                            light(next)
                        };
                    }
                    if elapsed < lasts_ms && !input.attack_pressed && !input.secondary {
                        return Some(run);
                    }
                }
                (Phase::Channel, _) if input.attack_pressed => return windup(0),
                (Phase::Channel, _) if input.secondary || elapsed < SHORTEST_CHANNEL_MS => {
                    return Some(run);
                }
                (Phase::Channel, Some((_, end))) => {
                    return Some(run.follow(Phase::ChannelEnd, end.sequence, now_ms));
                }
                (Phase::ChannelEnd, Some((_, end)))
                    if elapsed < end.lasts_ms && !input.attack_pressed && !input.secondary =>
                {
                    return Some(run);
                }
                _ => {}
            }
        }
        match magic.channel {
            _ if input.attack_pressed => windup(0),
            Some((held, _)) if input.secondary => start(Phase::Channel, held),
            _ => None,
        }
    }

    fn next_shot(&mut self, ranged: &Ranged, input: ActionInput, now_ms: u32) -> Option<Run> {
        let start = |phase, state, clip: Clip| Run::start(phase, state, clip.sequence, now_ms);
        let magazine = ranged.reload.as_ref();
        if let Some(run) = self.run {
            let elapsed = elapsed(run, now_ms);
            let reload = magazine.map(|(_, reload)| reload);
            match (run.phase, reload) {
                (Phase::Shot, _) => {
                    if let Some((press_ms, starts_ms)) = ranged.chain {
                        self.queued |= input.attack_pressed && elapsed >= press_ms;
                        if self.queued && elapsed >= starts_ms {
                            return Some(self.shoot(ranged, now_ms));
                        }
                    }
                    let lasts_ms = if self.leaving {
                        ranged.shot_leaves.weapon
                    } else if ranged.is_empty(self.spent) {
                        ranged.last_shot_ms
                    } else {
                        ranged.shot.lasts_ms
                    };
                    if elapsed < lasts_ms {
                        return Some(run);
                    }
                }
                (Phase::ReloadStart, Some(reload)) => {
                    self.keep_press(reload, input, elapsed);
                    let shoots = input.attack_pressed && !input.secondary;
                    if elapsed < reload.start.lasts_ms && !(shoots && elapsed >= reload.leaves_ms) {
                        return Some(run);
                    }
                    self.spent = 0;
                    if let Some((finish, _)) = reload.finish {
                        return Some(run.follow(Phase::ReloadFinish, finish.sequence, now_ms));
                    }
                }
                (Phase::ReloadFinish, Some(reload)) => {
                    self.keep_press(reload, input, elapsed.saturating_add(reload.start.lasts_ms));
                    let over = reload.finish.is_none_or(|(clip, aimed_ms)| {
                        elapsed >= clip.lasts_ms || (input.secondary && elapsed >= aimed_ms)
                    });
                    if !over {
                        return Some(run);
                    }
                }
                _ => {
                    let next = self.next_aim(ranged, run, input, now_ms);
                    if next.is_some() {
                        return next;
                    }
                }
            }
        }
        let queued = core::mem::take(&mut self.queued);
        if let Some((_, reload)) = magazine
            && ranged.is_empty(self.spent)
        {
            return Some(start(Phase::ReloadStart, RELOAD, reload.start));
        }
        if input.secondary {
            self.queued = queued;
            return Some(start(Phase::Ready, AIM, ranged.ready));
        }
        input.attack_pressed.then(|| self.shoot(ranged, now_ms))
    }

    /// What follows a phase of the aim. `None` leaves it to the reload and the buttons.
    fn next_aim(
        &mut self,
        ranged: &Ranged,
        run: Run,
        input: ActionInput,
        now_ms: u32,
    ) -> Option<Run> {
        let start = |phase, state, clip: Clip| Run::start(phase, state, clip.sequence, now_ms);
        let elapsed = elapsed(run, now_ms);
        let empty = ranged.is_empty(self.spent);
        match (run.phase, &ranged.nock) {
            (Phase::AimedShot, _) if elapsed < ranged.aimed_shot.lasts_ms => {
                return Some(run);
            }
            (Phase::AimedShot, Some(nock)) => {
                return Some(if input.secondary {
                    start(Phase::Nock, RELOAD, nock.clip)
                } else {
                    run.follow(Phase::NockReleased, nock.released.sequence, now_ms)
                });
            }
            (Phase::AimedShot, None) if !empty => {
                return Some(if input.secondary {
                    run.follow(Phase::Aim, ranged.aim, now_ms)
                } else {
                    run.follow(Phase::Lower, ranged.lower.sequence, now_ms)
                });
            }
            (Phase::Nock, _) if !input.secondary => {
                self.queued = false;
                return Some(start(Phase::Lower, AIM, ranged.lower));
            }
            (Phase::Nock, Some(nock)) => {
                if self.queued && elapsed >= nock.shot_ms {
                    return Some(self.shoot_aimed(ranged, run, input, now_ms));
                }
                self.queued |= input.attack_pressed && elapsed >= nock.press_ms;
                if elapsed < nock.clip.lasts_ms {
                    return Some(run);
                }
                return Some(Run::start(Phase::Aim, AIM, ranged.aim, now_ms));
            }
            (Phase::NockReleased, Some(nock))
                if elapsed < nock.released.lasts_ms && !input.secondary =>
            {
                return Some(run);
            }
            (Phase::Ready | Phase::Aim, _) if !input.secondary => {
                self.queued = false;
                return Some(run.follow(Phase::Lower, ranged.lower.sequence, now_ms));
            }
            (Phase::Pull, _) => {
                return Some(self.shoot_aimed(ranged, run, input, now_ms));
            }
            (Phase::Ready, _) => {
                self.queued |= input.attack_pressed;
                // A button that is still down shoots as soon as the weapon is up.
                if self.queued || input.button() {
                    if elapsed >= ranged.ready_shot_ms {
                        return Some(self.shoot_aimed(ranged, run, input, now_ms));
                    }
                } else if elapsed >= ranged.ready.lasts_ms {
                    return Some(run.follow(Phase::Aim, ranged.aim, now_ms));
                }
                return Some(run);
            }
            (Phase::Aim, _) => {
                if self.queued || (input.attack_pressed && ranged.nock.is_none()) {
                    return Some(self.shoot_aimed(ranged, run, input, now_ms));
                }
                self.queued = input.attack_pressed;
                return Some(run);
            }
            (Phase::Lower, _)
                if elapsed < ranged.lower.lasts_ms
                    && !(input.secondary && elapsed >= ranged.lower_leaves_ms)
                    && !input.attack_pressed =>
            {
                return Some(run);
            }
            _ => {}
        }
        None
    }

    /// Keep a press for after the reload while the aim is held, `elapsed` since it began.
    const fn keep_press(&mut self, reload: &Reload, input: ActionInput, elapsed: u32) {
        self.queued |= input.attack_pressed && elapsed >= reload.press_ms;
        self.queued &= input.secondary;
    }

    const fn shoot(&mut self, ranged: &Ranged, now_ms: u32) -> Run {
        self.queued = false;
        self.leaving = false;
        self.spent = self.spent.saturating_add(1);
        Run::start(Phase::Shot, SHOOT, ranged.shot.sequence, now_ms)
    }

    /// A bow whose button is still down waits for it.
    fn shoot_aimed(&mut self, ranged: &Ranged, run: Run, input: ActionInput, now_ms: u32) -> Run {
        self.queued = false;
        let aim = if run.playing.state == AIM {
            run
        } else {
            Run::start(Phase::Aim, AIM, ranged.aim, now_ms)
        };
        if let Some(nock) = &ranged.nock
            && input.button()
        {
            return match run.phase {
                Phase::Pull => run,
                _ => aim.follow(Phase::Pull, nock.pull, now_ms),
            };
        }
        self.spent = self.spent.saturating_add(1);
        aim.follow(Phase::AimedShot, ranged.aimed_shot.sequence, now_ms)
    }

    /// The three layers of a weapon that aims. The body aims from the button on, also while
    /// the arms still reload.
    fn aim_overlay(&mut self, ranged: &Ranged, input: ActionInput, now_ms: u32) -> ActionOverlay {
        let phase = self.run.map(|run| (run.phase, elapsed(run, now_ms)));
        let aims = match phase {
            // Aiming waits for the end of a shot from the hip.
            Some((Phase::Shot, _)) => false,
            Some((Phase::Pull | Phase::AimedShot, _)) => true,
            Some((Phase::Lower | Phase::NockReleased, elapsed)) if elapsed < AIM_LINGERS_MS => true,
            _ => input.secondary,
        };
        self.aim = aims.then(|| self.aim.unwrap_or(now_ms));
        let pose = |sequence, since_ms| Playing {
            state: AIM_POSE,
            state_since_ms: since_ms,
            sequence: Some(sequence),
            sequence_since_ms: since_ms,
        };
        let (shot_pose, from_ms, to_ms) = ranged.shot_pose;
        let hip = self
            .run
            .filter(|&run| {
                run.phase == Phase::Shot && (from_ms..to_ms).contains(&elapsed(run, now_ms))
            })
            .map(|run| {
                let since_ms = run.playing.sequence_since_ms.wrapping_add(from_ms);
                pose(shot_pose, since_ms)
            });
        ActionOverlay {
            idle: self.aim.map(|_| ranged.aim_idle),
            walk: self.aim.map(|_| (ranged.walk, ranged.walk_pose)),
            upper: self.run.map(|run| run.playing),
            aim: hip.or_else(|| self.aim.map(|since_ms| pose(ranged.aim_pose, since_ms))),
        }
    }
}

const fn elapsed(run: Run, now_ms: u32) -> u32 {
    now_ms.wrapping_sub(run.playing.sequence_since_ms)
}

#[cfg(test)]
#[path = "action_tests.rs"]
mod tests;
