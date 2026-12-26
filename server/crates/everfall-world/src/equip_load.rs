//! Equip load: the weight worn picks one of four classes, and the class picks a dodge.

/// The client's equip load classes, in the byte order of the paperdoll category.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquipLoad {
    /// Under 26% of the base.
    Fast,
    /// 26% up to 46%.
    Normal,
    /// 46% up to 100%.
    Slow,
    /// Over 100%.
    Overburdened,
}

impl EquipLoad {
    /// `Player` row of `javelindata_encumbrancelimits`, in tenths of shown weight.
    pub const BASE_MAX: i32 = 500;
    /// `EquipLoadRatioNormal` of that row, in percent.
    pub const NORMAL_PERCENT: i32 = 26;
    /// `EquipLoadRatioSlow`.
    pub const SLOW_PERCENT: i32 = 46;
    /// `EquipLoadRatioOverburdened`.
    pub const OVERBURDENED_PERCENT: i32 = 100;

    /// The class for a weight in tenths and a signed `bonusEquipLoad`.
    ///
    /// The selector compares the float percentage exactly like the client: > 100 is
    /// Overburdened, >= 46 Slow, >= 26 Normal, else Fast. A base of zero or less is Fast.
    #[must_use]
    pub fn from_weight(weight_tenths: i32, bonus_equip_load: i16) -> Self {
        let base = Self::BASE_MAX + i32::from(bonus_equip_load);
        if base <= 0 {
            return Self::Fast;
        }
        let weight = i64::from(weight_tenths) * 100;
        let base = i64::from(base);
        if weight > base * i64::from(Self::OVERBURDENED_PERCENT) {
            Self::Overburdened
        } else if weight >= base * i64::from(Self::SLOW_PERCENT) {
            Self::Slow
        } else if weight >= base * i64::from(Self::NORMAL_PERCENT) {
            Self::Normal
        } else {
            Self::Fast
        }
    }

    /// The stamina a dodge of this class costs.
    #[must_use]
    pub const fn dodge_stamina(self) -> f32 {
        match self {
            Self::Slow => 50.0,
            _ => 45.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::EquipLoad;

    #[test]
    fn the_26_46_100_boundaries_land_on_the_right_class() {
        // Shown weights in tenths; 13.0 is 130, 23.0 is 230, 50.0 is 500.
        let cases = [
            (0, EquipLoad::Fast),
            (129, EquipLoad::Fast),
            (130, EquipLoad::Normal),
            (229, EquipLoad::Normal),
            (230, EquipLoad::Slow),
            (500, EquipLoad::Slow),
            (501, EquipLoad::Overburdened),
        ];
        for (weight, want) in cases {
            assert_eq!(EquipLoad::from_weight(weight, 0), want, "weight {weight}");
        }
    }

    #[test]
    fn bonus_equip_load_is_signed_and_shifts_the_base() {
        assert_eq!(EquipLoad::from_weight(130, 0), EquipLoad::Normal);
        assert_eq!(EquipLoad::from_weight(130, 50), EquipLoad::Fast);
        assert_eq!(
            EquipLoad::from_weight(130, -1),
            EquipLoad::Normal,
            "129 base"
        );
        assert_eq!(EquipLoad::from_weight(130, -5), EquipLoad::Normal);
        assert_eq!(EquipLoad::from_weight(125, -1), EquipLoad::Fast, "125/499");
        assert_eq!(EquipLoad::from_weight(500, -1), EquipLoad::Overburdened);
        assert_eq!(
            EquipLoad::from_weight(100, -500),
            EquipLoad::Fast,
            "a base of zero is Fast"
        );
        assert_eq!(EquipLoad::from_weight(100, i16::MIN), EquipLoad::Fast);
    }

    #[test]
    fn slow_dodges_cost_fifty_and_the_others_forty_five() {
        assert_eq!(EquipLoad::Fast.dodge_stamina(), 45.0);
        assert_eq!(EquipLoad::Normal.dodge_stamina(), 45.0);
        assert_eq!(EquipLoad::Slow.dodge_stamina(), 50.0);
    }
}
