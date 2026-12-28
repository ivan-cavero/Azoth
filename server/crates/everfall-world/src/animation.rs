//! Which animation a player shows to the others.
//!
//! The owner's client picks its animation itself and sends only its keys. This follows
//! the same keys to the same animation, one input frame at a time. States, sequences and
//! durations are the ones the owner's own body went through in
//! `run-20261224-input-timeline`, whose steps are the test of this file.
//!
//! The numbers themselves come from `sequences`, the server's own table built by
//! `everfall-pak weapon-anims` from the game's files
//! (`research/findings/2026-12-25-slayer-sequence-id-is-a-table-index.md`), keyed by the
//! two worn weapons' [`WeaponKind`]s. shortcut: with no table loaded, or for the one cell
//! a weapon's row is missing, this falls back to the numbers measured for the two
//! weapons every player spawns with: the greatsword and the hatchet.

mod action;
mod arms;
mod hands;
mod motion;
mod pose;
pub(crate) mod sequences;
mod stance;

use core::f32::consts::{PI, TAU};

pub use everfall_wire::WeaponSlot as Weapon;
use everfall_wire::{InputAction, InputActions};

use self::action::{ActionData, ActionId, ActionInput, ActionOverlay, Actions, action_data};
use self::arms::Arms;
use self::hands::weapon_in_hand;
pub(crate) use self::motion::Support;
use self::motion::direction;
pub use self::motion::{Motion, Posture, Way};
pub use self::pose::{Look, Playing, Pose};
pub use self::sequences::SequenceTable;
use self::stance::{LAND_MS, START, Stance};
use crate::equip_load::EquipLoad;
use crate::stamina::Stamina;
use crate::weapon::WeaponKind;

/// A run stopped before this, also one that goes on from a jump, ends with a short step.
const SHORT_RUN_MS: u32 = 250;
/// From here on a movement key ends an attack. Measured on light attacks only.
const ATTACK_LEAVE_MS: u32 = 1250;
/// A dodge asked for during another one starts here, and so does the guard.
const DODGE_AGAIN_MS: u32 = 450;
const STANDING_JUMP_LEAVE_MS: u32 = 950;
/// A weapon key counts this long after it was pressed: `BackTicks` of the client's script
/// `playeractions_sheathe`.
const WEAPON_KEY_MS: u32 = 2400;
/// Part of the way to the camera's heading that the body still has to turn after a step.
const TURN_LEFT: f32 = 0.55;

/// `weapon`'s place in a `[T; 2]` indexed by [`Weapon::First`]/[`Weapon::Second`].
pub(super) const fn weapon_index(weapon: Weapon) -> usize {
    match weapon {
        Weapon::First => 0,
        Weapon::Second => 1,
    }
}

/// What a player asked for before their body was free for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Queued {
    Attack,
    Dodge,
}

/// Follows one player's keys to keep its [`Pose`].
#[derive(Debug, Clone)]
pub(crate) struct Animator {
    stance: Stance,
    arms: Arms,
    /// The two worn weapons' kinds, [`Weapon::First`] then [`Weapon::Second`]. Set at
    /// [`Self::new`] and followed by [`Self::wear`] on every equip or unequip.
    kinds: [WeaponKind; 2],
    /// Whether each of the two weapons is held together with the one shield.
    shields: [bool; 2],
    /// Current equip load class of the worn items.
    load: EquipLoad,
    /// Class picked when the current dodge began, so a gear change mid-roll waits.
    dodge_load: Option<EquipLoad>,
    /// Aim, shoot and reload of the drawn weapon (musket today; data per weapon).
    actions: Actions,
    /// What was asked for during an attack or a dodge and follows it.
    queued: Option<Queued>,
    /// The weapon whose key was pressed and not used yet, and when. The hands of a player
    /// who jumps take it on landing. A player who lies down gets up for it again, also for
    /// the weapon they already held.
    wants_weapon: Option<(Weapon, u32)>,
    /// This run goes on from a jump.
    jumped: bool,
    /// The last steps were taken with the walk key.
    walked: bool,
    /// A dodge began in this step, maybe the same as the one before.
    dodged: bool,
    stamina: Stamina,
    /// Where the body faced when the arms began their sequence.
    turned_from: f32,
    pose: Pose,
}

impl Animator {
    pub(crate) fn new(
        look: Look,
        now_ms: u32,
        kinds: [WeaponKind; 2],
        shields: [bool; 2],
        load: EquipLoad,
    ) -> Self {
        Self {
            stance: START,
            arms: Arms::Free,
            kinds,
            shields,
            load,
            dodge_load: None,
            actions: Actions::default(),
            queued: None,
            wants_weapon: None,
            jumped: false,
            walked: false,
            dodged: false,
            stamina: Stamina::full(now_ms),
            turned_from: look.yaw,
            pose: Pose::standing(look, now_ms),
        }
    }

    /// Follow an equip or an unequip of either weapon slot or armour, mid-play.
    pub(crate) const fn wear(
        &mut self,
        kinds: [WeaponKind; 2],
        shields: [bool; 2],
        load: EquipLoad,
    ) {
        self.kinds = kinds;
        self.shields = shields;
        self.load = load;
    }

    pub(crate) const fn pose(&self) -> Pose {
        self.pose
    }

    /// Invalid/unknown action ids seen and replaced by the neutral pose.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "action contract guard count, read by operator tests"
        )
    )]
    pub(crate) const fn invalid_actions(&self) -> u64 {
        self.actions.invalid_actions()
    }

    /// Turn the body of a player whose keys do not tell where they face.
    pub(crate) const fn face(&mut self, yaw: f32) {
        self.pose.yaw = yaw;
    }

    /// Correct the posture of a player whose camera shows another one than their keys told.
    pub(crate) const fn hold(&mut self, posture: Posture) {
        self.stance.posture = posture;
        self.stance.stowed = self.stance.is_prone();
    }

    pub(crate) const fn in_inventory(&self) -> bool {
        self.arms.is_inventory()
    }

    /// Take the keys of one input frame that stands for server time `now_ms`.
    pub(crate) fn step(
        &mut self,
        actions: &InputActions,
        look: Look,
        support: Support,
        now_ms: u32,
        sequences: &SequenceTable,
    ) {
        let before = self.stance;
        self.dodged = false;
        let input = ActionInput::read(actions);
        let profile = *action_data(self.stance.kind(self.kinds));
        let motion = self.next_motion(actions, input, &profile, support, now_ms);
        let arms = self
            .next_arms(actions, input, motion, now_ms)
            .with_motion(self.arms, motion);
        let arms = self.follow_stance(motion, arms, now_ms);
        self.stance.tired = self.stamina.is_exhausted(now_ms);

        let load = if matches!(motion, Motion::Dodge(_)) {
            self.dodge_load.unwrap_or(self.load)
        } else {
            self.load
        };
        let drawn = self.stance.drawn && !self.stance.stowed;
        let kind = drawn.then(|| self.stance.kind(self.kinds));
        let overlay = self.actions.step(kind, input, now_ms);
        let overlay = if arms == Arms::Free {
            overlay
        } else {
            ActionOverlay::default()
        };
        let mut sequence = Some(self.stance.sequence(motion, self.kinds, sequences, load));
        if arms == Arms::Free
            && matches!(motion, Motion::Idle)
            && let Some(idle) = overlay.idle
        {
            sequence = Some(idle);
        }
        if motion != self.pose.motion || self.dodged {
            self.pose.full_body.play(motion.state(), sequence, now_ms);
        } else if self.stance != before || sequence != self.pose.full_body.sequence {
            // The same motion in another stance goes on where it was.
            self.pose.full_body.sequence = sequence;
        }
        let (state, sequence, action_active) = if let Some(clip) = overlay.upper {
            (clip.state, Some(clip.sequence), true)
        } else {
            let (state, sequence) = arms.script(motion, self.kinds, sequences);
            (state, sequence, false)
        };
        if action_active || arms != self.arms || state != self.pose.upper_body.state {
            if arms == Arms::OpenInventory && !action_active {
                self.pose.yaw = look.yaw;
            }
            if !action_active && arms != self.arms {
                self.turned_from = self.pose.yaw;
            }
            self.pose.upper_body.play(state, sequence, now_ms);
        } else if sequence != self.pose.upper_body.sequence {
            self.pose.upper_body.sequence = sequence;
        }
        self.pose.aim = overlay.aim.map(|clip| {
            let prior = self.pose.aim;
            let state_since_ms = prior
                .filter(|playing| playing.state == clip.state)
                .map_or(now_ms, |playing| playing.state_since_ms);
            let sequence_since_ms = prior
                .filter(|playing| {
                    playing.state == clip.state && playing.sequence == Some(clip.sequence)
                })
                .map_or(now_ms, |playing| playing.sequence_since_ms);
            Playing {
                state: clip.state,
                state_since_ms,
                sequence: Some(clip.sequence),
                sequence_since_ms,
            }
        });
        self.arms = arms;
        let elapsed = if motion.is_attack() {
            // An attack takes the weapon without waiting for the draw.
            u32::MAX
        } else {
            now_ms.wrapping_sub(self.pose.upper_body.sequence_since_ms)
        };
        self.pose.weapon = weapon_in_hand(self.stance, arms, elapsed, self.shields);
        self.pose.motion = motion;
        self.pose.posture = self.stance.posture;
        self.pose.look = look;
        // A player who only looks around does not turn their body.
        if let Motion::Dodge(way) = motion {
            self.pose.yaw = look.yaw + way.turn();
        } else if motion.is_moving() || motion.is_attack() || motion == Motion::Guard {
            let turn = (look.yaw - self.pose.yaw + PI).rem_euclid(TAU) - PI;
            self.pose.yaw = look.yaw - turn * TURN_LEFT;
        } else if matches!(arms, Arms::OpenInventory | Arms::CloseInventory) {
            let elapsed = now_ms.wrapping_sub(self.pose.upper_body.sequence_since_ms);
            self.pose.yaw = self.turned_from + arms.turn(elapsed);
        }
    }

    /// What a motion does to the posture and to the weapon in the hands.
    fn follow_stance(&mut self, motion: Motion, arms: Arms, now_ms: u32) -> Arms {
        let whole_body = matches!(
            motion,
            Motion::Dodge(_) | Motion::Jump(_) | Motion::Climb | Motion::Fall(_)
        );
        let gets_up =
            whole_body || motion.is_attack() || matches!(motion, Motion::Guard | Motion::GuardWalk);
        if gets_up && (self.dodged || motion != self.pose.motion) {
            let rolls = matches!(motion, Motion::Dodge(_)) && self.stance.is_prone();
            self.stance.posture = if rolls {
                Posture::Crouch
            } else {
                Posture::Stand
            };
        }
        if motion.is_attack() {
            self.stance.drawn = true;
            self.stance.stowed = false;
        }
        if self.stance.posture == Posture::Prone {
            self.stance.stowed = true;
            return arms;
        }
        let elapsed = if motion == self.pose.motion {
            now_ms.wrapping_sub(self.pose.full_body.sequence_since_ms)
        } else {
            0
        };
        if !self.stance.stowed || whole_body || elapsed < self.stance.redraw_after_ms(motion) {
            return arms;
        }
        self.stance.stowed = false;
        match (self.stance.drawn, self.stance.posture) {
            (false, _) => arms,
            (true, Posture::Crouch) => Arms::DrawRising(self.stance.weapon),
            (true, _) => Arms::Draw(self.stance.weapon),
        }
    }

    /// Follow the keys that change what the arms do.
    fn next_arms(
        &mut self,
        actions: &InputActions,
        input: ActionInput,
        motion: Motion,
        now_ms: u32,
    ) -> Arms {
        if actions.contains(InputAction::Inventory) {
            return if self.in_inventory() {
                Arms::CloseInventory
            } else {
                self.stance.drawn = false;
                Arms::OpenInventory
            };
        }
        for (key, weapon) in [
            (InputAction::FirstWeapon, Weapon::First),
            (InputAction::SecondWeapon, Weapon::Second),
        ] {
            if actions.contains(key) {
                self.wants_weapon = Some((weapon, now_ms));
            }
        }
        if let Some(arms) = self.take_weapon(motion, now_ms) {
            return arms;
        }
        let weapon = self.stance.weapon;
        if actions.contains(InputAction::Sheathe) {
            if self.stance.stowed {
                return self.unsheathe(weapon);
            }
            self.stance.drawn = !self.stance.drawn;
            return if self.stance.drawn {
                Arms::Draw(weapon)
            } else {
                Arms::Sheathe(weapon)
            };
        }
        let guarding = matches!(self.arms, Arms::GuardUp(_) | Arms::Guard(_));
        match (input.secondary, guarding) {
            (true, false) if matches!(motion, Motion::Guard | Motion::GuardWalk) => {
                self.stance.drawn = true;
                return Arms::GuardUp(weapon);
            }
            (false, true) => return Arms::GuardDown(weapon),
            _ => {}
        }
        let elapsed = now_ms.wrapping_sub(self.pose.upper_body.sequence_since_ms);
        match self.arms.next() {
            Some((after, next)) if elapsed >= after => next,
            _ => self.arms,
        }
    }

    /// Take the weapon whose key was pressed, once the body is free for it.
    fn take_weapon(&mut self, motion: Motion, now_ms: u32) -> Option<Arms> {
        let (weapon, pressed_ms) = self.wants_weapon?;
        if now_ms.wrapping_sub(pressed_ms) > WEAPON_KEY_MS {
            self.wants_weapon = None;
            return None;
        }
        let lies_down = self.stance.is_prone() && matches!(motion, Motion::Shift(_));
        let in_hand = self.stance.drawn && !self.stance.stowed && self.stance.weapon == weapon;
        if matches!(motion, Motion::Jump(_)) || lies_down || in_hand {
            return None;
        }
        self.wants_weapon = None;
        Some(self.unsheathe(weapon))
    }

    /// Draw a weapon. No weapon can be drawn lying down, so the player gets up into a crouch.
    fn unsheathe(&mut self, weapon: Weapon) -> Arms {
        self.stance.weapon = weapon;
        self.stance.drawn = true;
        self.stance.stowed = false;
        match self.stance.posture {
            Posture::Stand => Arms::Draw(weapon),
            Posture::Crouch | Posture::Prone => {
                self.stance.posture = Posture::Crouch;
                Arms::DrawLow(weapon)
            }
        }
    }

    fn next_motion(
        &mut self,
        actions: &InputActions,
        input: ActionInput,
        profile: &ActionData,
        support: Support,
        now_ms: u32,
    ) -> Motion {
        let motion = self.pose.motion;
        let elapsed = now_ms.wrapping_sub(self.pose.full_body.sequence_since_ms);
        let over = self
            .stance
            .duration_ms(motion, self.kinds)
            .is_some_and(|duration| elapsed >= duration);
        let pressed = input.attack_pressed;
        let button = pressed || input.attack_held;
        match (motion, support) {
            (Motion::Jump(_) | Motion::Fall(_), Support::Ledge) => return Motion::Climb,
            (Motion::Fall(_), Support::Ground) => {
                return Motion::FallEnd(Way::of(actions));
            }
            (Motion::Jump(Some(_)), Support::Ground) => {
                return Motion::Land(Way::of(actions));
            }
            (Motion::Fall(_), Support::Air) => return motion,
            (Motion::Jump(_) | Motion::Climb, _) => {}
            (motion, Support::Air) if !motion.is_attack() => {
                return Motion::Fall(Way::of(actions));
            }
            _ => {}
        }
        match motion {
            Motion::WindUp(place) if !button => return self.strike(place),
            Motion::WindUp(place) if over => return Motion::Heavy(place),
            Motion::WindUp(_) | Motion::Jump(Some(_)) => return motion,
            Motion::Strike(place) => {
                if actions.contains(InputAction::Dodge) {
                    self.queued = Some(Queued::Dodge);
                }
                if self.queued == Some(Queued::Dodge)
                    && elapsed >= self.stance.dodge_from_ms(self.kinds)
                    && let Some(dodge) = self.dodge(actions, now_ms)
                {
                    return dodge;
                }
                if let Some(chain) = self.stance.chain(place, self.kinds) {
                    if pressed && elapsed >= chain.press_from_ms {
                        self.queued = Some(Queued::Attack);
                    }
                    if self.queued == Some(Queued::Attack) && elapsed >= chain.starts_ms {
                        return if button {
                            Motion::WindUp(chain.next)
                        } else {
                            self.strike(chain.next)
                        };
                    }
                }
                let leaves = elapsed >= ATTACK_LEAVE_MS && direction(actions).is_some();
                if !over && !leaves {
                    return motion;
                }
            }
            Motion::Heavy(_) | Motion::Climb | Motion::FallEnd(Some(_)) if !over => return motion,
            Motion::Dodge(_) => {
                if actions.contains(InputAction::Dodge) {
                    self.queued = Some(Queued::Dodge);
                }
                if self.queued.is_some()
                    && elapsed >= DODGE_AGAIN_MS
                    && let Some(next) = self.dodge(actions, now_ms)
                {
                    return next;
                }
                let guards = input.secondary && elapsed >= DODGE_AGAIN_MS;
                if !over && !guards {
                    return motion;
                }
            }
            Motion::Jump(None) if over => return Motion::Idle,
            Motion::Jump(None) => {
                if elapsed < STANDING_JUMP_LEAVE_MS || direction(actions).is_none() {
                    return motion;
                }
            }
            Motion::Land(_) | Motion::FallEnd(None) if elapsed < LAND_MS => return motion,
            _ if pressed && profile.attack == ActionId::LightAttack => {
                return Motion::WindUp(0);
            }
            _ => {}
        }
        if actions.contains(InputAction::Dodge)
            && let Some(dodge) = self.dodge(actions, now_ms)
        {
            return dodge;
        }
        if actions.contains(InputAction::Jump) && self.load != EquipLoad::Overburdened {
            return Motion::Jump(Way::of(actions));
        }
        self.movement(actions, input, profile, elapsed)
    }

    /// A dodge, unless the player is too tired or carrying too much for one.
    fn dodge(&mut self, actions: &InputActions, now_ms: u32) -> Option<Motion> {
        self.queued = None;
        if self.load == EquipLoad::Overburdened {
            return None;
        }
        self.dodged = self.stamina.dodge(now_ms, self.load.dodge_stamina());
        self.dodged.then(|| {
            self.dodge_load = Some(self.load);
            Motion::Dodge(Way::of(actions).unwrap_or(Way::Back))
        })
    }

    fn strike(&mut self, place: u8) -> Motion {
        self.queued = None;
        Motion::Strike(place)
    }

    /// The motion of a player who does not attack.
    fn movement(
        &mut self,
        actions: &InputActions,
        input: ActionInput,
        profile: &ActionData,
        elapsed: u32,
    ) -> Motion {
        let motion = self.pose.motion;
        let over = self
            .stance
            .duration_ms(motion, self.kinds)
            .is_some_and(|duration| elapsed >= duration);
        let direction = direction(actions);
        let aimed = profile.secondary == ActionId::Aim;
        if input.secondary && !self.stance.is_prone() && !aimed {
            return if direction.is_some() {
                Motion::GuardWalk
            } else {
                Motion::Guard
            };
        }
        let draws = self.arms.is_draw();
        let asked = if matches!(motion, Motion::Shift(_)) && !over {
            None
        } else if actions.contains(InputAction::Prone) && !draws {
            Some(Posture::Prone)
        } else if actions.contains(InputAction::Crouch) {
            Some(Posture::Crouch)
        } else {
            None
        };
        let before = self.stance.posture;
        if let Some(asked) = asked {
            self.stance.posture = if before == asked {
                Posture::Stand
            } else {
                asked
            };
            if direction.is_none() {
                return Motion::Shift(before);
            }
        }
        let walks = actions.contains(InputAction::Walk) && self.stance.posture != Posture::Prone;
        self.jumped &= matches!(motion, Motion::Run);
        if direction.is_some() {
            self.walked = walks || matches!(motion, Motion::Land(Some(_)));
        }
        match (direction, motion) {
            (Some((_, ahead)), _) if ahead < 0.0 || walks => Motion::Strafe,
            (Some(_), Motion::RunStart) if over => Motion::Run,
            (Some(_), Motion::RunStart | Motion::Run) => motion,
            (Some(_), Motion::Land(Some(_))) => {
                self.jumped = true;
                Motion::Run
            }
            (Some(_), Motion::Dodge(_) | Motion::FallEnd(_)) => Motion::Run,
            (Some(_), _) if self.stance.posture != Posture::Stand => Motion::Run,
            // The script passes one step through its walking state.
            (Some(_), Motion::RunStop | Motion::StepStop | Motion::StrafeStop) => Motion::Strafe,
            (Some(_), _) => Motion::RunStart,
            (None, Motion::RunStart) if elapsed < SHORT_RUN_MS => Motion::StepStop,
            (None, Motion::Run) if self.jumped && elapsed < SHORT_RUN_MS => Motion::StepStop,
            // After a walk; a player who backs away at full speed ends with a short step.
            (None, Motion::Strafe) if self.walked || self.stance.posture != Posture::Stand => {
                Motion::StrafeStop
            }
            (None, Motion::Strafe) => Motion::StepStop,
            (None, Motion::Land(Some(way))) if way.is_back() => Motion::StrafeStop,
            (None, Motion::RunStart | Motion::Run | Motion::Land(Some(_))) => Motion::RunStop,
            (None, Motion::GuardWalk | Motion::Guard) => Motion::Idle,
            (None, _) if over => Motion::Idle,
            (None, _) => motion,
        }
    }
}

#[cfg(test)]
#[path = "animation_tests.rs"]
mod tests;
