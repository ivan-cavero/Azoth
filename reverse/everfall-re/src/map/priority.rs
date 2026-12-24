//! The owner's priority table for client work: which systems matter first.
//! Edit the tier lists here, not the code that reads them, when the order
//! should change. `map next` (one entry at a time) and `map functions next`
//! (one function at a time) both rank by this same table.

/// Tier 1: the owner's first goal (login through the first zone) plus the
/// systems already in progress.
const TIER_1: [&str; 10] = [
    "gateway-login",
    "character-select",
    "persistence",
    "world-entry",
    "tutorial",
    "objectives",
    "cutscenes",
    "movement",
    "remote-players",
    "inventory-equipment",
];

/// Tier 2: builds on tier 1, not yet started.
const TIER_2: [&str; 10] = [
    "own-player-state",
    "combat",
    "status-effects",
    "npc-ai",
    "loot",
    "interface",
    "gathering",
    "crafting",
    "abilities-attributes",
    "world-objects",
];

/// Tier 4: an honest "do not know yet", never guessed into a system.
const TIER_4: &str = "unsorted";

/// Tier 5: not gameplay at all, so last regardless of how well understood.
const TIER_5: [&str; 3] = ["engine", "library", "shared-helper"];

/// 1 (first) to 5 (last). Every system id not listed in tier 1, 2 or 5, and
/// not `unsorted`, is tier 3.
pub(crate) fn tier(area: &str) -> u8 {
    if TIER_1.contains(&area) {
        1
    } else if TIER_2.contains(&area) {
        2
    } else if area == TIER_4 {
        4
    } else if TIER_5.contains(&area) {
        5
    } else {
        3
    }
}

/// Sortable rank: lower sorts first. Inside a tier, a named area keeps the
/// owner's own order (tier 1 and 2) or the table's order (tier 5); tier 3
/// has no stated order, so it falls back to alphabetical.
pub(crate) fn rank(area: &str) -> (u8, usize, &str) {
    let t = tier(area);
    let position = match t {
        1 => TIER_1
            .iter()
            .position(|a| *a == area)
            .unwrap_or(TIER_1.len()),
        2 => TIER_2
            .iter()
            .position(|a| *a == area)
            .unwrap_or(TIER_2.len()),
        5 => TIER_5
            .iter()
            .position(|a| *a == area)
            .unwrap_or(TIER_5.len()),
        _ => 0,
    };
    (t, position, area)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::area::AREAS;

    #[test]
    fn every_tier_1_and_2_area_is_a_real_system() {
        for area in TIER_1.iter().chain(TIER_2.iter()) {
            assert!(AREAS.contains(area), "{area} is not a system id");
        }
    }

    #[test]
    fn tier_1_sorts_before_2_before_3_before_unsorted_before_engine() {
        assert!(rank("movement") < rank("combat"));
        assert!(rank("combat") < rank("housing"));
        assert!(rank("housing") < rank("unsorted"));
        assert!(rank("unsorted") < rank("engine"));
        assert!(rank("engine") < rank("library"));
        assert!(rank("library") < rank("shared-helper"));
    }

    #[test]
    fn tier_3_areas_sort_alphabetically() {
        assert!(rank("achievements") < rank("admin"));
    }
}
