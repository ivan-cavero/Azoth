//! Weapon action path: the same named input bits reach every weapon, and only
//! the per-weapon numbers live in data.
//!
//! Today the live-measured rows are sword+shield (block, light and heavy attack
//! through the ordinary motion/arms tables) and musket (aim, shoot and reload on
//! three layers). The contract for every weapon is still being written: adding a
//! weapon means filling its data row, not adding a branch in the animator.

use everfall_wire::{InputAction, InputActions};

use crate::weapon::WeaponKind;

/// Logical action the client asked for through named input bits.
///
/// The names come from the measured input bits (`Block` 126, `AttackPressed` 168,
/// `AttackHeld` 191). No numeric action ids are invented here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ActionId {
    /// Right button on a blocking weapon.
    Block,
    /// Attack pressed for less than the charge.
    LightAttack,
    /// Attack held past the charge.
    HeavyAttack,
    /// Right button on an aimed weapon.
    Aim,
    /// Attack on a ranged weapon.
    Shoot,
    /// Reload of a ranged weapon.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "no R input bit is named yet; the contract action id is kept ready"
        )
    )]
    Reload,
}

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
}

/// One measured upper-body action clip: script state and sequence id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ActionClip {
    pub(super) state: u16,
    pub(super) sequence: u16,
}

impl ActionClip {
    const fn new(state: u16, sequence: u16) -> Self {
        Self { state, sequence }
    }

    /// The action states proven today: shoot 32, aim 35, reload 38, `AimPose` 45.
    fn valid(self) -> bool {
        matches!(self.state, 32 | 35 | 38 | 45) && self.sequence != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ShotData {
    upper: ActionClip,
    aim_pose: ActionClip,
    duration_ms: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ReloadData {
    start: ActionClip,
    finish: ActionClip,
    switch_ms: u32,
    total_ms: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RangedData {
    aim_idle: u16,
    aim_upper: ActionClip,
    aim_pose: ActionClip,
    hip: ShotData,
    aimed: Option<ShotData>,
    reload: ReloadData,
}

/// Data for one weapon's action path. Fields stay None where the weapon does
/// not use the third layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ActionData {
    pub(super) secondary: ActionId,
    pub(super) attack: ActionId,
    charged: Option<ActionId>,
    ranged: Option<RangedData>,
}

impl ActionData {
    fn supports(self, action: ActionId) -> bool {
        match action {
            ActionId::Block => self.secondary == ActionId::Block,
            ActionId::Aim => self.secondary == ActionId::Aim,
            ActionId::LightAttack => self.attack == ActionId::LightAttack,
            ActionId::HeavyAttack => self.charged == Some(ActionId::HeavyAttack),
            ActionId::Shoot => self.attack == ActionId::Shoot,
            ActionId::Reload => self.ranged.is_some(),
        }
    }

    fn wanted(self, input: ActionInput) -> Option<ActionId> {
        if input.attack_pressed {
            Some(self.attack)
        } else if input.attack_held && self.charged.is_some() {
            self.charged
        } else if input.secondary {
            Some(self.secondary)
        } else {
            None
        }
    }
}

/// The explicit live-measured row for sword and shield. Its action ids come
/// from the measured Block and Attack bits; the sequences remain the ordinary
/// motion/arms tables.
const SWORD_SHIELD: ActionData = ActionData {
    secondary: ActionId::Block,
    attack: ActionId::LightAttack,
    charged: Some(ActionId::HeavyAttack),
    ranged: None,
};

/// Musket clips measured live: owner and observer layers 30:4028, 35:4248,
/// 45:405, 35:1534, 38:887/1715, 32:73, 45:415.
const MUSKET_RANGED: RangedData = RangedData {
    aim_idle: 4028,
    aim_upper: ActionClip::new(35, 4248),
    aim_pose: ActionClip::new(45, 405),
    hip: ShotData {
        upper: ActionClip::new(32, 73),
        aim_pose: ActionClip::new(45, 415),
        duration_ms: 1_100,
    },
    aimed: Some(ShotData {
        upper: ActionClip::new(35, 1534),
        aim_pose: ActionClip::new(45, 405),
        duration_ms: 300,
    }),
    reload: ReloadData {
        start: ActionClip::new(38, 887),
        finish: ActionClip::new(38, 1715),
        switch_ms: 600,
        total_ms: 1_500,
    },
};

const MUSKET: ActionData = ActionData {
    secondary: ActionId::Aim,
    attack: ActionId::Shoot,
    charged: None,
    ranged: Some(MUSKET_RANGED),
};

/// Melee fallback for the weapons whose row the contract still has to fill.
const MELEE: ActionData = ActionData {
    secondary: ActionId::Block,
    attack: ActionId::LightAttack,
    charged: Some(ActionId::HeavyAttack),
    ranged: None,
};

/// Ranged/magic fallback before their measured action row exists: block stays
/// on the right button and attack does nothing yet.
const PENDING_RANGED: ActionData = ActionData {
    secondary: ActionId::Block,
    attack: ActionId::Shoot,
    charged: None,
    ranged: None,
};

/// The per-weapon row. Only sword+shield and musket are proven today; the
/// other kinds keep the ordinary pre-ranged motion/arms path until their
/// contract lands.
pub(super) fn action_data(kind: WeaponKind) -> &'static ActionData {
    match kind {
        WeaponKind::SwordShield => &SWORD_SHIELD,
        WeaponKind::Musket => &MUSKET,
        kind if kind.is_ranged_or_magic() => &PENDING_RANGED,
        _ => &MELEE,
    }
}

/// What the action path adds over the ordinary motion/arms pose this step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct ActionOverlay {
    /// Full-body idle sequence while aiming (layer 0 state 30).
    pub(super) idle: Option<u16>,
    /// Upper-body (or action) clip: state and sequence.
    pub(super) upper: Option<ActionClip>,
    /// Third layer (`AimPose`, state 45).
    pub(super) aim: Option<ActionClip>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ShotRun {
    started_ms: u32,
    aimed: bool,
}

/// Aim, shoot and reload state for the drawn weapon.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Actions {
    kind: Option<WeaponKind>,
    aiming: bool,
    shot: Option<ShotRun>,
    reload_ms: Option<u32>,
    invalid_count: u64,
}

impl Actions {
    /// Follow one step's action bits for kind (drawn weapon), or reset while
    /// no weapon is drawn. Invalid/unsupported action data falls back to the
    /// neutral pose and is counted.
    pub(super) fn step(
        &mut self,
        kind: Option<WeaponKind>,
        input: ActionInput,
        now_ms: u32,
    ) -> ActionOverlay {
        if kind != self.kind {
            self.kind = kind;
            self.aiming = false;
            self.shot = None;
            self.reload_ms = None;
        }
        let Some(kind) = kind else {
            return ActionOverlay::default();
        };
        let data = *action_data(kind);
        self.advance(&data, now_ms);
        if let Some(wanted) = data.wanted(input)
            && !self.accept(data, wanted)
        {
            return ActionOverlay::default();
        }
        let Some(ranged) = data.ranged else {
            self.aiming = false;
            return ActionOverlay::default();
        };
        let secondary = data.secondary == ActionId::Aim && input.secondary;
        if data.attack == ActionId::Shoot && input.attack_pressed {
            let aimed = secondary && ranged.aimed.is_some();
            self.shot = Some(ShotRun {
                started_ms: now_ms,
                aimed,
            });
            self.reload_ms = None;
        }
        self.aiming = secondary;
        self.overlay(&ranged, now_ms)
    }

    fn advance(&mut self, data: &ActionData, now_ms: u32) {
        let Some(ranged) = data.ranged else {
            return;
        };
        if let Some(run) = self.shot {
            let shot = if run.aimed {
                ranged.aimed.unwrap_or(ranged.hip)
            } else {
                ranged.hip
            };
            if now_ms.wrapping_sub(run.started_ms) >= shot.duration_ms {
                self.shot = None;
                self.reload_ms = Some(now_ms);
            }
        }
        if let Some(started) = self.reload_ms
            && now_ms.wrapping_sub(started) >= ranged.reload.total_ms
        {
            self.reload_ms = None;
        }
    }

    fn overlay(&mut self, ranged: &RangedData, now_ms: u32) -> ActionOverlay {
        let idle = self.aiming.then_some(ranged.aim_idle);
        if let Some(run) = self.shot {
            let shot = if run.aimed {
                ranged.aimed.unwrap_or(ranged.hip)
            } else {
                ranged.hip
            };
            let mut invalid = false;
            let upper = self.clip(shot.upper, &mut invalid);
            let aim = self.clip(shot.aim_pose, &mut invalid);
            if invalid {
                return ActionOverlay::default();
            }
            return ActionOverlay { idle, upper, aim };
        }
        if let Some(started) = self.reload_ms {
            let clip = if now_ms.wrapping_sub(started) < ranged.reload.switch_ms {
                ranged.reload.start
            } else {
                ranged.reload.finish
            };
            let mut invalid = false;
            let upper = self.clip(clip, &mut invalid);
            let aim = if self.aiming {
                self.clip(ranged.aim_pose, &mut invalid)
            } else {
                None
            };
            if invalid {
                return ActionOverlay::default();
            }
            return ActionOverlay { idle, upper, aim };
        }
        if self.aiming {
            let mut invalid = false;
            let upper = self.clip(ranged.aim_upper, &mut invalid);
            let aim = self.clip(ranged.aim_pose, &mut invalid);
            if invalid {
                return ActionOverlay::default();
            }
            return ActionOverlay { idle, upper, aim };
        }
        ActionOverlay::default()
    }

    /// Validate one clip from the data; an invalid/unknown state or missing
    /// sequence falls back neutral and is counted.
    fn clip(&mut self, clip: ActionClip, invalid: &mut bool) -> Option<ActionClip> {
        if clip.valid() {
            Some(clip)
        } else {
            *invalid = true;
            self.invalid_count = self.invalid_count.saturating_add(1);
            None
        }
    }

    /// Validate one action id for the weapon; unsupported ids fall back neutral
    /// and are counted.
    fn accept(&mut self, data: ActionData, action: ActionId) -> bool {
        if data.supports(action) {
            true
        } else {
            self.invalid_count = self.invalid_count.saturating_add(1);
            false
        }
    }

    pub(super) const fn invalid_actions(&self) -> u64 {
        self.invalid_count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(keys: &[InputAction]) -> ActionInput {
        ActionInput::read(&InputActions::of(keys))
    }

    #[test]
    fn musket_aim_shoot_and_reload_play_the_measured_sequences() {
        let mut actions = Actions::default();
        let musket = Some(WeaponKind::Musket);
        let overlay = actions.step(musket, input(&[InputAction::Block]), 100);
        assert_eq!(overlay.idle, Some(4028));
        assert_eq!(overlay.upper, Some(ActionClip::new(35, 4248)));
        assert_eq!(overlay.aim, Some(ActionClip::new(45, 405)));

        let overlay = actions.step(
            musket,
            input(&[InputAction::Block, InputAction::AttackPressed]),
            200,
        );
        assert_eq!(overlay.upper, Some(ActionClip::new(35, 1534)));
        assert_eq!(overlay.aim, Some(ActionClip::new(45, 405)));

        let overlay = actions.step(musket, input(&[]), 600);
        assert_eq!(overlay.upper, Some(ActionClip::new(38, 887)));
        assert_eq!(overlay.aim, None);

        let overlay = actions.step(musket, input(&[]), 1_200);
        assert_eq!(overlay.upper, Some(ActionClip::new(38, 1715)));
        let overlay = actions.step(musket, input(&[]), 2_100);
        assert_eq!(overlay, ActionOverlay::default());
    }

    #[test]
    fn a_musket_hipfire_shoots_in_state_32_and_aims_pose_415() {
        let mut actions = Actions::default();
        let musket = Some(WeaponKind::Musket);
        let overlay = actions.step(musket, input(&[InputAction::AttackPressed]), 100);
        assert_eq!(overlay.upper, Some(ActionClip::new(32, 73)));
        assert_eq!(overlay.aim, Some(ActionClip::new(45, 415)));
        let overlay = actions.step(musket, input(&[]), 1_200);
        assert_eq!(overlay.upper, Some(ActionClip::new(38, 887)));
    }

    #[test]
    fn only_proven_weapons_have_explicit_action_rows() {
        let sword = action_data(WeaponKind::SwordShield);
        assert_eq!(sword.secondary, ActionId::Block);
        assert_eq!(sword.attack, ActionId::LightAttack);
        assert_eq!(sword.charged, Some(ActionId::HeavyAttack));
        assert!(sword.ranged.is_none());

        let musket = action_data(WeaponKind::Musket);
        assert_eq!(musket.secondary, ActionId::Aim);
        assert_eq!(musket.attack, ActionId::Shoot);
        assert!(musket.ranged.is_some());

        for kind in [
            WeaponKind::Bow,
            WeaponKind::Blunderbuss,
            WeaponKind::FireStaff,
        ] {
            let row = action_data(kind);
            assert_eq!(row.secondary, ActionId::Block);
            assert!(row.ranged.is_none());
        }
        let mut actions = Actions::default();
        let overlay = actions.step(Some(WeaponKind::Bow), input(&[InputAction::Block]), 100);
        assert_eq!(overlay, ActionOverlay::default());
    }

    #[test]
    fn releasing_aim_keeps_the_aimed_shot_and_a_shot_during_reload_restarts_it() {
        let mut actions = Actions::default();
        let musket = Some(WeaponKind::Musket);
        actions.step(
            musket,
            input(&[InputAction::Block, InputAction::AttackPressed]),
            100,
        );
        let released = actions.step(musket, input(&[]), 150);
        assert_eq!(released.idle, None);
        assert_eq!(released.upper, Some(ActionClip::new(35, 1534)));
        assert_eq!(released.aim, Some(ActionClip::new(45, 405)));
        let reload = actions.step(musket, input(&[]), 400);
        assert_eq!(reload.upper, Some(ActionClip::new(38, 887)));
        // Attack during reload starts a new hip shot and cancels the reload.
        let again = actions.step(musket, input(&[InputAction::AttackPressed]), 500);
        assert_eq!(again.upper, Some(ActionClip::new(32, 73)));
        let reload = actions.step(musket, input(&[]), 1_600);
        assert_eq!(reload.upper, Some(ActionClip::new(38, 887)));
        // Changing weapon clears the action state.
        assert_eq!(
            actions.step(Some(WeaponKind::Sword), input(&[]), 1_700),
            ActionOverlay::default()
        );
        assert_eq!(
            actions.step(musket, input(&[]), 1_800),
            ActionOverlay::default()
        );
    }

    #[test]
    fn unknown_or_invalid_action_falls_back_neutral_and_counts() {
        let sword = action_data(WeaponKind::SwordShield);
        let mut actions = Actions::default();
        assert!(!actions.accept(*sword, ActionId::Reload));
        assert_eq!(actions.invalid_actions(), 1);
        let mut invalid = false;
        assert_eq!(actions.clip(ActionClip::new(99, 1), &mut invalid), None);
        assert!(invalid);
        assert_eq!(actions.invalid_actions(), 2);
        assert!(actions.clip(ActionClip::new(35, 0), &mut invalid).is_none());
        assert_eq!(actions.invalid_actions(), 3);
    }
}
