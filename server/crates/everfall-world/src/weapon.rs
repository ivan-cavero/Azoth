//! The kind of weapon a worn item is, from its `MannequinTag` columns.

/// The kind of weapon a worn item is. Decides which numbers [`crate::animation`] plays
/// for it, through [`crate::animation::sequences::SequenceTable`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum WeaponKind {
    /// No weapon, or one this server does not yet animate on its own.
    #[default]
    Unarmed,
    /// One-handed, main hand only.
    Sword,
    /// One-handed, main hand only.
    Rapier,
    /// One-handed, main hand only.
    Flail,
    /// A sword together with a shield, which has animations of its own.
    SwordShield,
    /// A flail together with a shield.
    FlailShield,
    /// One-handed, main hand only. Also a throwable.
    Hatchet,
    /// Two-handed melee.
    Greatsword,
    /// Two-handed melee.
    GreatAxe,
    /// Two-handed melee.
    Warhammer,
    /// Two-handed melee. Also a throwable.
    Spear,
    /// Ranged, aimed and fired rather than swung.
    Bow,
    /// Ranged, aimed and fired rather than swung. The client's `Rifle`.
    Musket,
    /// Ranged, aimed and fired rather than swung.
    Blunderbuss,
    /// Magic, aimed and cast rather than swung.
    FireStaff,
    /// Magic, aimed and cast rather than swung.
    LifeStaff,
    /// Magic, aimed and cast rather than swung.
    IceGauntlet,
    /// Magic, aimed and cast rather than swung.
    VoidGauntlet,
}

/// Every kind, for the name round trip below.
const ALL: [WeaponKind; 18] = [
    WeaponKind::Unarmed,
    WeaponKind::Sword,
    WeaponKind::Rapier,
    WeaponKind::Flail,
    WeaponKind::SwordShield,
    WeaponKind::FlailShield,
    WeaponKind::Hatchet,
    WeaponKind::Greatsword,
    WeaponKind::GreatAxe,
    WeaponKind::Warhammer,
    WeaponKind::Spear,
    WeaponKind::Bow,
    WeaponKind::Musket,
    WeaponKind::Blunderbuss,
    WeaponKind::FireStaff,
    WeaponKind::LifeStaff,
    WeaponKind::IceGauntlet,
    WeaponKind::VoidGauntlet,
];

impl WeaponKind {
    /// The word this kind is spelled with in `.azoth/animations/server-sequences.tsv`.
    #[must_use]
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Unarmed => "unarmed",
            Self::Sword => "sword",
            Self::Rapier => "rapier",
            Self::Flail => "flail",
            Self::SwordShield => "sword_shield",
            Self::FlailShield => "flail_shield",
            Self::Hatchet => "hatchet",
            Self::Greatsword => "greatsword",
            Self::GreatAxe => "great_axe",
            Self::Warhammer => "war_hammer",
            Self::Spear => "spear",
            Self::Bow => "bow",
            Self::Musket => "musket",
            Self::Blunderbuss => "blunderbuss",
            Self::FireStaff => "fire_staff",
            Self::LifeStaff => "life_staff",
            Self::IceGauntlet => "ice_gauntlet",
            Self::VoidGauntlet => "void_gauntlet",
        }
    }

    /// The same weapon with a shield in the other hand.
    #[must_use]
    pub(crate) const fn with_shield(self) -> Self {
        match self {
            Self::Sword => Self::SwordShield,
            Self::Flail => Self::FlailShield,
            other => other,
        }
    }

    /// The kind spelled `word` in the sequence table, or `None` for an unknown word.
    #[must_use]
    pub(crate) fn parse_name(word: &str) -> Option<Self> {
        ALL.iter().copied().find(|kind| kind.name() == word)
    }

    /// Whether this weapon shares the greatsword's two-handed-melee timings rather than
    /// the hatchet's one-handed ones. shortcut: durations, chains and draw markers are
    /// measured only for those two; every other weapon borrows the closer one's -- the
    /// hatchet's for everything one-handed, ranged or magic.
    #[must_use]
    pub(crate) const fn is_two_handed_melee(self) -> bool {
        matches!(
            self,
            Self::Greatsword | Self::GreatAxe | Self::Warhammer | Self::Spear
        )
    }

    /// Whether this weapon is aimed and fired rather than swung, so a melee strike or
    /// heavy attack must not play for it.
    #[must_use]
    pub(crate) const fn is_ranged_or_magic(self) -> bool {
        matches!(
            self,
            Self::Bow
                | Self::Musket
                | Self::Blunderbuss
                | Self::FireStaff
                | Self::LifeStaff
                | Self::IceGauntlet
                | Self::VoidGauntlet
        )
    }

    /// Parse the item table's `weapon_tag` column: comma-separated Mannequin tags, such
    /// as `1H_Melee,Sword` or `2H_Ranged,Rifle`. Case varies in the table. An item whose
    /// tag names none of the sixteen weapons this server animates (a tool, an instrument,
    /// an off-hand, an item from before this table existed) is [`Self::Unarmed`].
    #[must_use]
    pub fn from_tag(tag: &str) -> Self {
        let tokens: Vec<String> = tag.split(',').map(str::to_ascii_lowercase).collect();
        let has = |word: &str| tokens.iter().any(|token| token == word);
        if has("greatsword") {
            Self::Greatsword
        } else if has("greataxe") {
            Self::GreatAxe
        } else if has("warhammer") {
            Self::Warhammer
        } else if has("rapier") {
            Self::Rapier
        } else if has("flail") {
            Self::Flail
        } else if has("blunderbuss") {
            Self::Blunderbuss
        } else if has("rifle") {
            Self::Musket
        } else if has("longbow") || (has("bow") && tokens.len() == 1) {
            Self::Bow
        } else if has("magicstaff") && has("fire") {
            Self::FireStaff
        } else if has("magicstaff") && has("heal") {
            Self::LifeStaff
        } else if has("magicgauntlet") && has("ice") {
            Self::IceGauntlet
        } else if has("voidgauntlet") {
            Self::VoidGauntlet
        } else if has("spear") && has("2h_melee") {
            Self::Spear
        } else if has("axe") && has("1h_melee") {
            Self::Hatchet
        } else if has("sword") && has("1h_melee") {
            Self::Sword
        } else {
            Self::Unarmed
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_parses_back_to_its_own_kind() {
        for kind in ALL {
            assert_eq!(WeaponKind::parse_name(kind.name()), Some(kind));
        }
    }

    #[test]
    fn tags_from_the_item_table_parse_to_the_right_kind() {
        let cases = [
            ("Unarmed", WeaponKind::Unarmed),
            ("1H_Melee,Sword", WeaponKind::Sword),
            ("1H_Melee,Rapier", WeaponKind::Rapier),
            ("1H_Melee,Flail", WeaponKind::Flail),
            ("1H_Melee,Axe,Throwable", WeaponKind::Hatchet),
            ("2H_Melee,GreatSword", WeaponKind::Greatsword),
            ("2H_Melee,GreatAxe", WeaponKind::GreatAxe),
            ("2H_Melee,Warhammer", WeaponKind::Warhammer),
            ("2H_Melee,Spear", WeaponKind::Spear),
            ("Bow,LongBow", WeaponKind::Bow),
            ("2H_Ranged,Rifle", WeaponKind::Musket),
            ("2H_Ranged,Blunderbuss", WeaponKind::Blunderbuss),
            ("MagicStaff,Fire", WeaponKind::FireStaff),
            ("MagicStaff,Heal", WeaponKind::LifeStaff),
            ("MagicGauntlet,Ice", WeaponKind::IceGauntlet),
            ("MagicGauntlet,VoidGauntlet", WeaponKind::VoidGauntlet),
        ];
        for (tag, want) in cases {
            assert_eq!(WeaponKind::from_tag(tag), want, "tag {tag}");
        }
    }

    #[test]
    fn a_tool_or_an_npc_only_tag_is_unarmed_not_a_false_match() {
        let cases = [
            "2H_Melee,Axe,Tool",
            "1H_Caster,Spear",
            "1H_Ranged,Crossbow",
            "1H_Melee,Knife",
            "Shield_OH",
            "AzothFlute",
        ];
        for tag in cases {
            assert_eq!(WeaponKind::from_tag(tag), WeaponKind::Unarmed, "tag {tag}");
        }
    }

    #[test]
    fn two_handed_and_ranged_classification_matches_the_timing_shortcut() {
        assert!(WeaponKind::Greatsword.is_two_handed_melee());
        assert!(WeaponKind::Spear.is_two_handed_melee());
        assert!(!WeaponKind::Hatchet.is_two_handed_melee());
        assert!(!WeaponKind::Bow.is_two_handed_melee());
        assert!(WeaponKind::Bow.is_ranged_or_magic());
        assert!(WeaponKind::VoidGauntlet.is_ranged_or_magic());
        assert!(!WeaponKind::Greatsword.is_ranged_or_magic());
        assert!(!WeaponKind::Hatchet.is_ranged_or_magic());
    }
}
