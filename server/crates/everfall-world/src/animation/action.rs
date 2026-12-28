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

/// The body goes on aiming this long after the button is released.
const AIM_LINGERS_MS: u32 = 100;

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

/// A weapon that casts.
#[derive(Debug, PartialEq, Eq)]
struct Magic {
    /// While the button is down, at most [`CHARGE_MS`].
    windup: u16,
    /// The light casts, in the order a chain plays them.
    lights: &'static [Clip],
    /// A press this long into a light cast is known to chain. shortcut: one 50 ms in is
    /// known not to; measure between the two when a chain is seen to break.
    chain_press_ms: u32,
    /// When the next light cast of a chain starts.
    chain_ms: u32,
    heavy: Clip,
    /// The right button waits this long into a heavy cast.
    heavy_leaves_ms: u32,
    /// What the right button plays while held and once released, for a weapon without a guard.
    channel: Option<(u16, Clip)>,
}

const FIRE_STAFF: Magic = Magic {
    windup: 131,
    lights: &[clip(3949, 1_200)],
    chain_press_ms: 400,
    chain_ms: 950,
    heavy: clip(3575, 1_100),
    heavy_leaves_ms: 900,
    channel: None,
};

const LIFE_STAFF: Magic = Magic {
    windup: 933,
    lights: &[clip(139, 1_200)],
    chain_press_ms: 400,
    chain_ms: 950,
    heavy: clip(140, 1_250),
    heavy_leaves_ms: 900,
    channel: None,
};

const ICE_GAUNTLET: Magic = Magic {
    windup: 3623,
    lights: &[clip(103, 1_350)],
    chain_press_ms: 400,
    chain_ms: 900,
    heavy: clip(2617, 1_050),
    heavy_leaves_ms: 800,
    channel: None,
};

const VOID_GAUNTLET: Magic = Magic {
    windup: 115,
    // shortcut: 118 was always cut by the next press, 1,450 ms in at the latest; raise it
    // once one is seen to end by itself.
    lights: &[clip(118, 1_450), clip(119, 1_700)],
    chain_press_ms: 400,
    chain_ms: 900,
    heavy: clip(2426, 1_650),
    heavy_leaves_ms: 800,
    channel: Some((120, clip(127, 1_350))),
};

#[derive(Debug, PartialEq, Eq)]
struct Reload {
    /// Nothing cuts this.
    start: Clip,
    /// Aiming cuts this, and the weapon is loaded all the same.
    finish: Option<Clip>,
}

/// A weapon that aims and shoots.
#[derive(Debug, PartialEq, Eq)]
struct Ranged {
    /// The whole body, standing, while it aims.
    aim_idle: u16,
    aim_pose: u16,
    ready: Clip,
    aim: u16,
    lower: Clip,
    /// A shot from the hip.
    shot: Clip,
    /// The shot that empties the weapon ends here, for the reload.
    last_shot_ms: u32,
    /// `AimPose` of a shot from the hip, and from when to when it plays.
    shot_pose: (u16, u32, u32),
    /// A shot while aiming. Not measured to its end for the bow and the blunderbuss, which
    /// play the shot from the hip.
    aimed_shot: Option<Clip>,
    /// From when a press during a shot is known to ask for another, and when that one
    /// starts. `None` ignores the press.
    chain: Option<(u32, u32)>,
    /// Shots before the reload, and the reload. The bow has none.
    reload: Option<(u8, Reload)>,
}

const MUSKET: Ranged = Ranged {
    aim_idle: 4028,
    aim_pose: 405,
    ready: clip(3543, 250),
    aim: 4248,
    lower: clip(3526, 1_000),
    shot: clip(73, 1_100),
    last_shot_ms: 1_100,
    shot_pose: (415, 100, 1_100),
    aimed_shot: Some(clip(1534, 300)),
    chain: None,
    reload: Some((
        1,
        Reload {
            start: clip(887, 600),
            finish: Some(clip(1715, 900)),
        },
    )),
};

const BLUNDERBUSS: Ranged = Ranged {
    aim_idle: 4026,
    aim_pose: 407,
    ready: clip(4224, 150),
    aim: 4247,
    lower: clip(4240, 100),
    shot: clip(96, 900),
    last_shot_ms: 800,
    shot_pose: (415, 0, 900),
    aimed_shot: None,
    chain: None,
    reload: Some((
        2,
        Reload {
            start: clip(95, 600),
            finish: None,
        },
    )),
};

const BOW: Ranged = Ranged {
    aim_idle: 4007,
    aim_pose: 421,
    ready: clip(2224, 400),
    aim: 3301,
    lower: clip(2957, 800),
    shot: clip(4719, 1_600),
    last_shot_ms: 1_600,
    shot_pose: (4169, 50, 950),
    aimed_shot: None,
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
    Heavy,
    Channel,
    ChannelEnd,
    Shot,
    AimedShot,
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
    /// Shots since the last reload.
    spent: u8,
    /// When the aim began, and when its button was last down.
    aim: Option<(u32, u32)>,
}

impl Actions {
    /// Whether the right button still has to wait for a heavy cast.
    pub(super) fn holds_secondary(&self, now_ms: u32) -> bool {
        match (self.kind.map(buttons), self.run) {
            (Some(Buttons::Magic(magic)), Some(run)) if run.phase == Phase::Heavy => {
                elapsed(run, now_ms) < magic.heavy_leaves_ms
            }
            _ => false,
        }
    }

    /// Follow one step's buttons with the drawn weapon, `None` while none is drawn.
    ///
    /// With busy hands nothing plays: a cast is over, and a shot or a reload goes on
    /// afterwards.
    pub(super) fn step(
        &mut self,
        kind: Option<WeaponKind>,
        input: ActionInput,
        hands: Hands,
        now_ms: u32,
    ) -> ActionOverlay {
        if kind != self.kind {
            *self = Self {
                kind,
                ..Self::default()
            };
        }
        match kind.map(buttons) {
            None | Some(Buttons::Melee) => ActionOverlay::default(),
            Some(Buttons::Magic(_)) if hands == Hands::Busy => {
                self.run = None;
                self.queued = false;
                ActionOverlay::default()
            }
            Some(Buttons::Ranged(_)) if hands == Hands::Busy => {
                self.aim = None;
                ActionOverlay::default()
            }
            Some(Buttons::Magic(magic)) => {
                self.run = self.next_cast(magic, input, now_ms);
                ActionOverlay {
                    upper: self.run.map(|run| run.playing),
                    ..ActionOverlay::default()
                }
            }
            Some(Buttons::Ranged(ranged)) => {
                self.run = self.next_shot(ranged, input, now_ms);
                self.aim_overlay(ranged, input, now_ms)
            }
        }
    }

    fn next_cast(&mut self, magic: &Magic, input: ActionInput, now_ms: u32) -> Option<Run> {
        let start = |phase, sequence| Some(Run::start(phase, SHOOT, sequence, now_ms));
        let light = |place: usize| start(Phase::Cast { place }, magic.lights[place].sequence);
        let windup = |place| start(Phase::WindUp { place }, magic.windup);
        if let Some(run) = self.run {
            let elapsed = elapsed(run, now_ms);
            match (run.phase, magic.channel) {
                (Phase::WindUp { place }, _) if !input.button() => return light(place),
                (Phase::WindUp { .. }, _) if elapsed >= CHARGE_MS => {
                    return start(Phase::Heavy, magic.heavy.sequence);
                }
                (Phase::WindUp { .. }, _) => return Some(run),
                (Phase::Cast { place }, _) => {
                    if elapsed < magic.chain_ms {
                        self.queued |= input.attack_pressed && elapsed >= magic.chain_press_ms;
                        return Some(run);
                    }
                    if self.queued {
                        self.queued = false;
                        let next = (place + 1) % magic.lights.len();
                        return if input.button() {
                            windup(next)
                        } else {
                            light(next)
                        };
                    }
                    if elapsed < magic.lights[place].lasts_ms && !input.attack_pressed {
                        return Some(run);
                    }
                }
                (Phase::Heavy, _)
                    if elapsed < magic.heavy.lasts_ms
                        && !(input.secondary && elapsed >= magic.heavy_leaves_ms) =>
                {
                    return Some(run);
                }
                (Phase::Channel, _) if input.secondary => return Some(run),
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
        let magazine = ranged.reload.as_ref();
        let empty = |spent| magazine.is_some_and(|&(shots, _)| spent >= shots);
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
                    let lasts_ms = if empty(self.spent) {
                        ranged.last_shot_ms
                    } else {
                        ranged.shot.lasts_ms
                    };
                    if elapsed < lasts_ms {
                        return Some(run);
                    }
                }
                (Phase::AimedShot, _) => {
                    if ranged
                        .aimed_shot
                        .is_some_and(|shot| elapsed < shot.lasts_ms)
                    {
                        return Some(run);
                    }
                }
                (Phase::ReloadStart, Some(reload)) => {
                    if elapsed < reload.start.lasts_ms {
                        return Some(run);
                    }
                    self.spent = 0;
                    if let Some(finish) = reload.finish {
                        return Some(run.follow(Phase::ReloadFinish, finish.sequence, now_ms));
                    }
                }
                (Phase::ReloadFinish, Some(reload)) => {
                    let over = reload.finish.is_none_or(|clip| elapsed >= clip.lasts_ms);
                    if !over && !input.secondary {
                        return Some(run);
                    }
                }
                (Phase::Ready | Phase::Aim, _) if !input.secondary => {
                    return Some(run.follow(Phase::Lower, ranged.lower.sequence, now_ms));
                }
                (Phase::Ready, _) if elapsed < ranged.ready.lasts_ms => return Some(run),
                // A button that is still down shoots as soon as the weapon is up.
                (Phase::Ready, _) if input.button() => {
                    return Some(self.shoot_aimed(ranged, run, now_ms));
                }
                (Phase::Ready, _) => {
                    return Some(run.follow(Phase::Aim, ranged.aim, now_ms));
                }
                (Phase::Aim, _) if input.attack_pressed => {
                    return Some(self.shoot_aimed(ranged, run, now_ms));
                }
                (Phase::Aim, _) => return Some(run),
                (Phase::Lower, _)
                    if elapsed < ranged.lower.lasts_ms
                        && !input.secondary
                        && !input.attack_pressed =>
                {
                    return Some(run);
                }
                _ => {}
            }
        }
        self.queued = false;
        if let Some((_, reload)) = magazine
            && empty(self.spent)
        {
            let sequence = reload.start.sequence;
            return Some(Run::start(Phase::ReloadStart, RELOAD, sequence, now_ms));
        }
        if input.secondary {
            let sequence = ranged.ready.sequence;
            return Some(Run::start(Phase::Ready, AIM, sequence, now_ms));
        }
        input.attack_pressed.then(|| self.shoot(ranged, now_ms))
    }

    const fn shoot(&mut self, ranged: &Ranged, now_ms: u32) -> Run {
        self.queued = false;
        self.spent = self.spent.saturating_add(1);
        Run::start(Phase::Shot, SHOOT, ranged.shot.sequence, now_ms)
    }

    const fn shoot_aimed(&mut self, ranged: &Ranged, aim: Run, now_ms: u32) -> Run {
        let Some(shot) = ranged.aimed_shot else {
            return self.shoot(ranged, now_ms);
        };
        self.spent = self.spent.saturating_add(1);
        aim.follow(Phase::AimedShot, shot.sequence, now_ms)
    }

    /// The three layers of a weapon that aims. The body aims from the button on, also while
    /// the arms still reload.
    fn aim_overlay(&mut self, ranged: &Ranged, input: ActionInput, now_ms: u32) -> ActionOverlay {
        let shoots_aimed = self.run.is_some_and(|run| run.phase == Phase::AimedShot);
        self.aim = match self.aim {
            Some((since_ms, _)) if input.secondary => Some((since_ms, now_ms)),
            None if input.secondary => Some((now_ms, now_ms)),
            Some((_, down_ms))
                if !shoots_aimed && now_ms.wrapping_sub(down_ms) > AIM_LINGERS_MS =>
            {
                None
            }
            aim => aim,
        };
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
            upper: self.run.map(|run| run.playing),
            aim: hip.or_else(|| {
                self.aim
                    .map(|(since_ms, _)| pose(ranged.aim_pose, since_ms))
            }),
        }
    }
}

const fn elapsed(run: Run, now_ms: u32) -> u32 {
    now_ms.wrapping_sub(run.playing.sequence_since_ms)
}

#[cfg(test)]
#[path = "action_tests.rs"]
mod tests;
