//! Server rules for timed actions, cooldown and mana, from the client's own tables.
//!
//! Tables are `javelindata_cooldowns_player`, `javelindata_manacosts_player` and
//! `javelindata_weaponmastery`, parsed from the small committed TSV fixtures
//! (`research/fixtures/abilities/`, source: findings 2026-12-26-cooldown-timers-state-and-tables
//! and 2026-12-26-mastery-ranks-and-categorical-progression-state). No wire bytes are
//! emitted here until the CooldownTimers/AblityComponent fields and clock are carded.

use std::collections::HashMap;

/// Why an ability could not start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The ability table has no row for this id.
    UnknownAbility,
    /// The ability belongs to another weapon than the one held.
    WrongWeapon,
    /// It is still cooling down for this long.
    CoolingDown {
        /// Milliseconds until the cooldown reaches its table time.
        remaining_ms: u32,
    },
    /// The player lacks the mana cost.
    NotEnoughMana,
}

/// One `javelindata_cooldowns_player` row.
#[derive(Debug, Clone, PartialEq)]
pub struct CooldownRow {
    /// Cooldown in seconds, as the table states.
    pub seconds: f32,
    /// Minimum cooldown in seconds.
    pub min_seconds: f32,
    /// Weapon tag (`Sword`, `Bow`, ...) that can use it.
    pub weapon: String,
}

impl CooldownRow {
    /// The table cooldown in whole milliseconds (rounded up so a cooldown never ends early).
    #[must_use]
    pub fn cooldown_ms(&self) -> u32 {
        ((self.seconds.max(0.0) * 1000.0).ceil()) as u32
    }
}

/// Abilities, their cooldowns and mana cost rows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AbilityTable {
    cooldowns: HashMap<String, CooldownRow>,
    mana: HashMap<String, f32>,
}

impl AbilityTable {
    /// Parse the cooldown and mana TSV fixtures (headers optional).
    #[must_use]
    pub fn parse(cooldowns: &str, manacosts: &str) -> Self {
        let mut table = Self::default();
        for line in cooldowns.lines().skip(1) {
            let mut cols = line.split('\t');
            let (Some(id), Some(time)) = (cols.next(), cols.next()) else {
                continue;
            };
            let (Ok(seconds), Ok(min_seconds)) = (time.parse(), cols.next().unwrap_or("0").parse())
            else {
                continue;
            };
            let weapon = cols.next().unwrap_or("").to_owned();
            if !id.is_empty() {
                table.cooldowns.insert(
                    id.to_owned(),
                    CooldownRow {
                        seconds,
                        min_seconds,
                        weapon,
                    },
                );
            }
        }
        for line in manacosts.lines().skip(1) {
            let Some((id, cost)) = line.split_once('\t') else {
                continue;
            };
            if let Ok(cost) = cost.trim().parse::<f32>()
                && !id.is_empty()
            {
                table.mana.insert(id.to_owned(), cost);
            }
        }
        table
    }

    /// Number of cooldown rows loaded.
    #[must_use]
    pub fn len(&self) -> usize {
        self.cooldowns.len()
    }

    /// Whether no cooldown row was loaded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.cooldowns.is_empty()
    }

    /// The cooldown row of an ability id.
    #[must_use]
    pub fn cooldown(&self, ability_id: &str) -> Option<&CooldownRow> {
        self.cooldowns.get(ability_id)
    }

    /// The mana cost of a `CostID`.
    #[must_use]
    pub fn mana_cost(&self, cost_id: &str) -> Option<f32> {
        self.mana.get(cost_id).copied()
    }

    /// Number of mana cost rows loaded.
    #[must_use]
    pub fn mana_rows(&self) -> usize {
        self.mana.len()
    }
}

/// One timed action currently running.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveAction {
    /// Ability id that started it.
    pub ability: String,
    /// Server time it started.
    pub started_ms: u32,
    /// Server time its duration ends.
    pub end_ms: u32,
}

/// One player's cooldowns, mana and running timed action, stepped by the server tick.
#[derive(Debug, Clone, PartialEq)]
pub struct AbilityState {
    mana: f32,
    max_mana: f32,
    cooldowns: HashMap<String, u32>,
    active: Option<ActiveAction>,
}

impl AbilityState {
    /// A fresh player with full mana.
    #[must_use]
    pub fn new(max_mana: f32) -> Self {
        Self {
            mana: max_mana,
            max_mana,
            cooldowns: HashMap::new(),
            active: None,
        }
    }

    /// Current mana.
    #[must_use]
    pub const fn mana(&self) -> f32 {
        self.mana
    }

    /// Remaining cooldown of an ability at `now_ms`, or zero when ready.
    #[must_use]
    pub fn remaining_ms(&self, ability: &str, now_ms: u32) -> u32 {
        self.cooldowns
            .get(ability)
            .map_or(0, |expires| expires.saturating_sub(now_ms))
    }

    /// Start an ability if its weapon, cooldown and mana allow it.
    ///
    /// `duration_ms` is the action's own length; the cooldown is the table's
    /// `Time`, starting now. The cost is `cost_id`'s row when given.
    ///
    /// # Errors
    /// Returns why the client's request does nothing.
    pub fn try_start(
        &mut self,
        table: &AbilityTable,
        ability: &str,
        weapon: &str,
        duration_ms: u32,
        cost_id: Option<&str>,
        now_ms: u32,
    ) -> Result<(), Refusal> {
        let row = table.cooldown(ability).ok_or(Refusal::UnknownAbility)?;
        if !row.weapon.eq_ignore_ascii_case(weapon) {
            return Err(Refusal::WrongWeapon);
        }
        let remaining = self.remaining_ms(ability, now_ms);
        if remaining > 0 {
            return Err(Refusal::CoolingDown {
                remaining_ms: remaining,
            });
        }
        let cost = cost_id.and_then(|id| table.mana_cost(id)).unwrap_or(0.0);
        if self.mana + f32::EPSILON < cost {
            return Err(Refusal::NotEnoughMana);
        }
        self.mana -= cost;
        let cooldown = row.cooldown_ms();
        self.cooldowns.insert(ability.to_owned(), now_ms + cooldown);
        self.active = Some(ActiveAction {
            ability: ability.to_owned(),
            started_ms: now_ms,
            end_ms: now_ms + duration_ms,
        });
        Ok(())
    }

    /// The action still running at `now_ms`, if any.
    #[must_use]
    pub fn active(&self, now_ms: u32) -> Option<&ActiveAction> {
        self.active.as_ref().filter(|active| now_ms < active.end_ms)
    }

    /// Step the tick: clear a finished action and refill mana to full (measure of regen open).
    pub fn tick(&mut self, now_ms: u32) {
        if self.active.as_ref().is_some_and(|a| now_ms >= a.end_ms) {
            self.active = None;
        }
        self.mana = self.mana.clamp(0.0, self.max_mana);
    }
}

/// One `javelindata_weaponmastery` rank row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MasteryRank {
    /// Rank number (0..19).
    pub rank: u32,
    /// Maximum influence of the rank.
    pub maximum_influence: u32,
    /// Required character level.
    pub required_level: u32,
}

/// Weapon mastery rank thresholds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MasteryTable {
    ranks: Vec<MasteryRank>,
}

impl MasteryTable {
    /// Parse the weapon mastery TSV fixture (header optional).
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let mut ranks: Vec<MasteryRank> = text
            .lines()
            .skip(1)
            .filter_map(|line| {
                let mut cols = line.split('\t');
                Some(MasteryRank {
                    rank: cols.next()?.parse().ok()?,
                    maximum_influence: cols.next()?.parse().ok()?,
                    required_level: cols.next().unwrap_or("0").parse().ok()?,
                })
            })
            .collect();
        ranks.sort_by_key(|row| row.rank);
        Self { ranks }
    }

    /// Number of rank rows.
    #[must_use]
    pub fn len(&self) -> usize {
        self.ranks.len()
    }

    /// Whether no rank row is present.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ranks.is_empty()
    }

    /// Highest rank whose `MaximumInfluence` is at most `influence`.
    ///
    /// Inferred from the monotonic table; the client's exact progress rule is not live-tested.
    #[must_use]
    pub fn rank_for_influence(&self, influence: u32) -> u32 {
        self.ranks
            .iter()
            .take_while(|rank| rank.maximum_influence <= influence)
            .map(|rank| rank.rank)
            .max()
            .unwrap_or(0)
    }

    /// The highest rank number in the table.
    #[must_use]
    pub fn max_rank(&self) -> u32 {
        self.ranks.last().map_or(0, |rank| rank.rank)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> AbilityTable {
        AbilityTable::parse(
            "abilityid\ttime\tmintime\tweapontag\n\
             Ability_Sword_ReverseStab\t20\t0\tSword\n\
             Ability_Firestaff_FlameThrower\t8\t0\tFireStaff\n",
            "costid\tmanacost\n\
             FireStaff_FlameThrower\t2.5\n\
             FireStaff_Storm\t25\n",
        )
    }

    #[test]
    fn a_committed_table_parses_all_98_cooldowns_and_43_mana_costs() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let table = AbilityTable::parse(
            &std::fs::read_to_string(root.join("research/fixtures/abilities/cooldowns.tsv"))
                .expect("cooldowns fixture"),
            &std::fs::read_to_string(root.join("research/fixtures/abilities/manacosts.tsv"))
                .expect("manacosts fixture"),
        );
        assert_eq!(table.len(), 98);
        assert_eq!(table.mana_rows(), 43);
        assert_eq!(
            table
                .cooldown("Ability_Sword_ReverseStab")
                .map(CooldownRow::cooldown_ms),
            Some(20_000)
        );
        assert_eq!(table.mana_cost("FireStaff_PillarOfFire"), Some(15.0));
    }

    #[test]
    fn an_ability_starts_once_and_refuses_until_its_cooldown_ends() {
        let table = sample();
        let mut state = AbilityState::new(100.0);
        state
            .try_start(
                &table,
                "Ability_Sword_ReverseStab",
                "Sword",
                500,
                None,
                1_000,
            )
            .expect("starts");
        assert_eq!(
            state.remaining_ms("Ability_Sword_ReverseStab", 1_000),
            20_000
        );
        assert_eq!(
            state.try_start(
                &table,
                "Ability_Sword_ReverseStab",
                "Sword",
                500,
                None,
                1_500
            ),
            Err(Refusal::CoolingDown {
                remaining_ms: 19_500
            })
        );
        assert!(state.active(1_200).is_some());
        state.tick(2_100);
        assert!(state.active(2_100).is_none(), "duration ended");
        state
            .try_start(
                &table,
                "Ability_Sword_ReverseStab",
                "Sword",
                500,
                None,
                21_000,
            )
            .expect("cooldown ended");
    }

    #[test]
    fn wrong_weapon_unknown_ability_and_mana_cost_refuse() {
        let table = sample();
        let mut state = AbilityState::new(10.0);
        assert_eq!(
            state.try_start(&table, "Ability_Missing", "Sword", 100, None, 0),
            Err(Refusal::UnknownAbility)
        );
        assert_eq!(
            state.try_start(&table, "Ability_Sword_ReverseStab", "Bow", 100, None, 0),
            Err(Refusal::WrongWeapon)
        );
        assert_eq!(
            state.try_start(
                &table,
                "Ability_Firestaff_FlameThrower",
                "FireStaff",
                100,
                Some("FireStaff_Storm"),
                0
            ),
            Err(Refusal::NotEnoughMana)
        );
        state
            .try_start(
                &table,
                "Ability_Firestaff_FlameThrower",
                "FireStaff",
                100,
                Some("FireStaff_FlameThrower"),
                0,
            )
            .expect("2.5 of 10");
        assert!((state.mana() - 7.5).abs() < 0.001);
    }

    #[test]
    fn mastery_ranks_climb_monotonically_and_cap_at_the_last_rank() {
        let table = MasteryTable::parse(
            "rank\tmaximuminfluence\trequiredlevel\n0\t10\t0\n1\t50\t0\n2\t200\t0\n",
        );
        assert_eq!(table.len(), 3);
        assert_eq!(table.rank_for_influence(9), 0);
        assert_eq!(table.rank_for_influence(10), 0);
        assert_eq!(table.rank_for_influence(50), 1);
        assert_eq!(table.rank_for_influence(200), 2);
        assert_eq!(table.rank_for_influence(u32::MAX), 2);
        assert_eq!(table.max_rank(), 2);
    }
}
