//! What the whole body does, and which keys lead to it.

use core::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_4};

use everfall_wire::{InputAction, InputActions};

/// Where a dodge or a jump goes, seen from the camera.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// Away from the camera.
    Ahead,
    /// Towards the camera.
    Back,
    /// To the left.
    Left,
    /// To the right.
    Right,
    /// Between ahead and left.
    AheadLeft,
    /// Between ahead and right.
    AheadRight,
    /// Between back and left.
    BackLeft,
    /// Between back and right.
    BackRight,
}

impl Way {
    pub(super) fn of(actions: &InputActions) -> Option<Self> {
        Some(match direction(actions)? {
            (side, ahead) if ahead > 0.0 && side < 0.0 => Self::AheadLeft,
            (side, ahead) if ahead > 0.0 && side > 0.0 => Self::AheadRight,
            (side, ahead) if ahead < 0.0 && side < 0.0 => Self::BackLeft,
            (side, ahead) if ahead < 0.0 && side > 0.0 => Self::BackRight,
            (_, ahead) if ahead > 0.0 => Self::Ahead,
            (_, ahead) if ahead < 0.0 => Self::Back,
            (side, _) if side < 0.0 => Self::Left,
            _ => Self::Right,
        })
    }

    pub(crate) const fn ahead(self) -> f32 {
        match self {
            Self::Ahead => 1.0,
            Self::Back => -1.0,
            Self::Left | Self::Right => 0.0,
            Self::AheadLeft | Self::AheadRight => FRAC_1_SQRT_2,
            Self::BackLeft | Self::BackRight => -FRAC_1_SQRT_2,
        }
    }

    pub(crate) const fn aside(self) -> f32 {
        match self {
            Self::Ahead | Self::Back => 0.0,
            Self::Left => -1.0,
            Self::Right => 1.0,
            Self::AheadLeft | Self::BackLeft => -FRAC_1_SQRT_2,
            Self::AheadRight | Self::BackRight => FRAC_1_SQRT_2,
        }
    }

    /// How far the body turns from the camera's heading to roll this way. To roll back it
    /// faces the other way.
    pub(super) const fn turn(self) -> f32 {
        match self {
            Self::AheadLeft | Self::BackRight => FRAC_PI_4,
            Self::AheadRight | Self::BackLeft => -FRAC_PI_4,
            _ => 0.0,
        }
    }

    pub(crate) const fn is_back(self) -> bool {
        matches!(self, Self::Back | Self::BackLeft | Self::BackRight)
    }
}

/// How high a player holds their body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Posture {
    /// Upright.
    Stand,
    /// Bent down.
    Crouch,
    /// Lying on the ground.
    Prone,
}

/// What the feet have under them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Support {
    Ground,
    Air,
    /// Something the player pulls themselves up on.
    Ledge,
}

/// What the whole body does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    /// Standing or crouching.
    Idle,
    /// The first strides of a run.
    RunStart,
    /// Running, or any movement while crouched that is not backwards.
    Run,
    /// Coming to a halt after a run.
    RunStop,
    /// Coming to a halt after a single step.
    StepStop,
    /// Moving backwards, or any way with the walk key.
    Strafe,
    /// Coming to a halt after a strafe.
    StrafeStop,
    /// Going from this posture to another.
    Shift(Posture),
    /// Standing with the guard up.
    Guard,
    /// Walking with the guard up.
    GuardWalk,
    /// Rolling out of the way.
    Dodge(Way),
    /// In the air. `None` is a jump from standing.
    Jump(Option<Way>),
    /// Touching the ground after a jump, `None` to stand still.
    Land(Option<Way>),
    /// Pulling themselves up on something.
    Climb,
    /// In the air without a jump. `None` is a fall without a movement key.
    Fall(Option<Way>),
    /// Touching the ground after a fall, `None` to stand still.
    FallEnd(Option<Way>),
    /// Drawing back for this attack of the chain.
    WindUp(u8),
    /// The light attack with this place in the chain.
    Strike(u8),
    /// The heavy attack in this place in the chain.
    Heavy(u8),
}

impl Motion {
    /// Whether the keys move the player in this motion.
    #[must_use]
    pub(crate) const fn is_moving(self) -> bool {
        matches!(
            self,
            Self::RunStart
                | Self::Run
                | Self::Strafe
                | Self::GuardWalk
                | Self::Dodge(_)
                | Self::Jump(_)
                | Self::Land(Some(_))
                | Self::Climb
                | Self::Fall(_)
                | Self::FallEnd(Some(_))
        )
    }

    /// Whether this is part of an attack.
    #[must_use]
    pub(crate) const fn is_attack(self) -> bool {
        matches!(self, Self::WindUp(_) | Self::Strike(_) | Self::Heavy(_))
    }

    /// How much of a run takes the player away from their camera: 1 straight ahead, 0 to
    /// the side, less than 0 backwards. `None` when the keys do not move the player.
    #[must_use]
    pub(crate) fn ahead(self, posture: Posture, actions: &InputActions) -> Option<f32> {
        /// A jump from standing, a jump backwards, a dodge and a climb go this part of a run.
        const STANDING_JUMP: f32 = 0.46;
        const JUMP_BACK: f32 = 0.75;
        const DODGE: f32 = 1.29;
        const CLIMB: f32 = 0.25;
        match self {
            Self::Dodge(way) => return Some(way.ahead() * DODGE),
            Self::Climb => return Some(CLIMB),
            Self::Jump(None) => {
                let way = Way::of(actions);
                return Some(way.map_or(0.0, Way::ahead) * STANDING_JUMP);
            }
            Self::Jump(Some(way)) | Self::Land(Some(way)) => {
                let pace = if way.is_back() { JUMP_BACK } else { 1.0 };
                return Some(way.ahead() * pace);
            }
            _ => {}
        }
        let ((_, ahead), pace) = self.pace(posture, actions)?;
        Some(ahead * pace)
    }

    /// Where the keys take a player who walks or runs, as (right, ahead), and at which part of a
    /// run. `None` when they do not move the player.
    #[must_use]
    pub(crate) fn pace(
        self,
        posture: Posture,
        actions: &InputActions,
    ) -> Option<((f32, f32), f32)> {
        if !self.is_moving() {
            return None;
        }
        let pace = match (self, posture) {
            (Self::GuardWalk, _) => 0.3,
            (Self::Strafe, Posture::Stand) if actions.contains(InputAction::Walk) => 0.36,
            (Self::Strafe, Posture::Stand) => 0.71,
            (Self::Strafe, Posture::Crouch) => 0.21,
            (Self::Strafe, Posture::Prone) => 0.1,
            (_, Posture::Stand) => 1.0,
            (_, Posture::Crouch) => 0.25,
            (_, Posture::Prone) => 0.22,
        };
        let (side, ahead) = direction(actions)?;
        let length = side.hypot(ahead);
        Some(((side / length, ahead / length), pace))
    }

    /// Which side the keys take a player who walks or runs to: 1 to the right, -1 to the left.
    #[must_use]
    pub(crate) fn aside(self, actions: &InputActions) -> f32 {
        match self {
            Self::RunStart | Self::Run | Self::Strafe => {
                direction(actions).map_or(0.0, |(side, _)| side)
            }
            _ => 0.0,
        }
    }

    /// The state of the client's `player` script this motion belongs to.
    pub(super) const fn state(self) -> u16 {
        const DODGE: u16 = 6;
        const ATTACK: u16 = 9;
        const CLIMB: u16 = 10;
        const LAND: u16 = 11;
        const FALL: u16 = 12;
        const JUMP: u16 = 13;
        const SPRINT: u16 = 25;
        const NAV: u16 = 26;
        const IDLE: u16 = 30;
        match self {
            Self::Idle | Self::Shift(_) | Self::Guard => IDLE,
            Self::RunStart | Self::Run => SPRINT,
            Self::RunStop | Self::StepStop | Self::Strafe | Self::StrafeStop | Self::GuardWalk => {
                NAV
            }
            Self::Dodge(_) => DODGE,
            Self::Jump(_) => JUMP,
            Self::Land(_) | Self::FallEnd(_) => LAND,
            Self::Climb => CLIMB,
            Self::Fall(_) => FALL,
            Self::WindUp(_) | Self::Strike(_) | Self::Heavy(_) => ATTACK,
        }
    }
}

/// Where the keys take the player, as (right, ahead), or `None` when they cancel out.
pub(super) fn direction(actions: &InputActions) -> Option<(f32, f32)> {
    let axis = |plus, minus| {
        f32::from(i8::from(actions.contains(plus)) - i8::from(actions.contains(minus)))
    };
    let side = axis(InputAction::Right, InputAction::Left);
    let ahead = axis(InputAction::Forward, InputAction::Back);
    (side != 0.0 || ahead != 0.0).then_some((side, ahead))
}
