//! Which system an entry belongs to, guessed from its name.
//!
//! The rule table is the whole guess: an explicit, readable list of substrings
//! checked case-insensitively against the entry's name, first match wins. A
//! name that matches nothing is 'unsorted'. The table is a heuristic, not a
//! fact, and the systems it points at are the files in
//! research/progress/systems/.

/// Every system id research/progress/systems/ defines, kept here so a typo in
/// the rule table below is caught by a test instead of by a reader. Test-only:
/// nothing outside a test needs the full list, only `classify`'s own table.
#[cfg(test)]
pub(crate) const AREAS: [&str; 35] = [
    "abilities-attributes",
    "achievements",
    "admin",
    "character-select",
    "combat",
    "crafting",
    "cutscenes",
    "economy",
    "expeditions-raids",
    "factions-companies-groups",
    "gateway-login",
    "gathering",
    "housing",
    "interface",
    "inventory-equipment",
    "loot",
    "mounts",
    "movement",
    "music",
    "npc-ai",
    "objectives",
    "own-player-state",
    "persistence",
    "remote-players",
    "scale-soak",
    "seasons-store",
    "social-chat-voice",
    "spectator",
    "status-effects",
    "territory-war-pvp",
    "time-weather",
    "transport",
    "tutorial",
    "world-entry",
    "world-objects",
];

/// An entry with no area rule match.
pub(crate) const UNSORTED: &str = "unsorted";

/// '(substring, area)', most specific first. The first match wins, so a
/// narrower word (e.g. "paperdoll") is listed above the broader one it
/// belongs to ("inventory") only when they would otherwise disagree.
const RULES: &[(&str, &str)] = &[
    // movement
    ("charactercontroller", "movement"),
    ("movement", "movement"),
    ("locomotion", "movement"),
    ("gait", "movement"),
    ("dodgeroll", "movement"),
    ("dash", "movement"),
    ("jump", "movement"),
    ("mantle", "movement"),
    ("swim", "movement"),
    ("climb", "movement"),
    ("rigidbody", "movement"),
    ("physics", "movement"),
    ("actionlist", "movement"),
    // remote players
    ("remoteplayer", "remote-players"),
    ("remote_player", "remote-players"),
    ("interestagent", "remote-players"),
    ("aoi", "remote-players"),
    ("grid_tracking", "remote-players"),
    ("gridtracking", "remote-players"),
    ("phasing", "remote-players"),
    ("cull", "remote-players"),
    // inventory / equipment
    ("paperdoll", "inventory-equipment"),
    ("transmog", "inventory-equipment"),
    ("appearance", "inventory-equipment"),
    ("inventory", "inventory-equipment"),
    ("equip", "inventory-equipment"),
    ("storage", "inventory-equipment"),
    ("bag_", "inventory-equipment"),
    ("itemdefinition", "inventory-equipment"),
    ("itemdata", "inventory-equipment"),
    ("durability", "inventory-equipment"),
    // combat
    ("combat", "combat"),
    ("damage", "combat"),
    ("weapon", "combat"),
    ("projectile", "combat"),
    ("hitreact", "combat"),
    ("aggro", "combat"),
    ("stagger", "combat"),
    // own player state
    ("attribute", "own-player-state"),
    ("ability", "own-player-state"),
    ("playermanager", "own-player-state"),
    ("playercomponent", "own-player-state"),
    ("selfidentification", "own-player-state"),
    ("levelinfo", "own-player-state"),
    ("experience", "own-player-state"),
    // status effects
    ("statuseffect", "status-effects"),
    ("buff", "status-effects"),
    ("debuff", "status-effects"),
    // npc / ai
    ("npc", "npc-ai"),
    ("aispawn", "npc-ai"),
    ("aiorder", "npc-ai"),
    ("aiassignorder", "npc-ai"),
    ("behaviortree", "npc-ai"),
    ("monster", "npc-ai"),
    // loot
    ("loot", "loot"),
    ("lootable", "loot"),
    // world entry
    ("worldentry", "world-entry"),
    ("registration", "world-entry"),
    ("coatlicue", "world-entry"),
    ("greeting", "world-entry"),
    ("spawnactor", "world-entry"),
    ("spawnfragment", "world-entry"),
    // other systems, no strict priority among them
    ("objective", "objectives"),
    ("mission", "objectives"),
    ("recipe", "crafting"),
    ("tradeskill", "crafting"),
    ("craft", "crafting"),
    ("gathering", "gathering"),
    ("harvest", "gathering"),
    ("resourcenode", "gathering"),
    ("housing", "housing"),
    ("furniture", "housing"),
    ("plot", "housing"),
    ("faction", "factions-companies-groups"),
    ("company", "factions-companies-groups"),
    ("companies", "factions-companies-groups"),
    ("group", "factions-companies-groups"),
    ("party", "factions-companies-groups"),
    ("social", "social-chat-voice"),
    ("chat", "social-chat-voice"),
    ("voice", "social-chat-voice"),
    ("friend", "social-chat-voice"),
    ("economy", "economy"),
    ("auctionhouse", "economy"),
    ("market", "economy"),
    ("currency", "economy"),
    ("entitlement", "economy"),
    ("cashshop", "seasons-store"),
    ("season", "seasons-store"),
    ("reward", "seasons-store"),
    ("battlepass", "seasons-store"),
    ("mount", "mounts"),
    ("transport", "transport"),
    ("vehicle", "transport"),
    ("boat", "transport"),
    ("ship_", "transport"),
    ("territory", "territory-war-pvp"),
    ("war", "territory-war-pvp"),
    ("pvp", "territory-war-pvp"),
    ("siege", "territory-war-pvp"),
    ("expedition", "expeditions-raids"),
    ("raid", "expeditions-raids"),
    ("dungeon", "expeditions-raids"),
    ("scaletest", "scale-soak"),
    ("soak", "scale-soak"),
    ("time_weather", "time-weather"),
    ("timeweather", "time-weather"),
    ("weather", "time-weather"),
    ("daynight", "time-weather"),
    ("cutscene", "cutscenes"),
    ("cinematic", "cutscenes"),
    ("tutorial", "tutorial"),
    ("achievement", "achievements"),
    ("characterselect", "character-select"),
    ("charactercreation", "character-select"),
    ("gateway", "gateway-login"),
    ("login", "gateway-login"),
    ("queuelogin", "gateway-login"),
    ("auth", "gateway-login"),
    ("admin", "admin"),
    ("ban", "admin"),
    ("kick", "admin"),
    ("grant", "admin"),
    ("persistence", "persistence"),
    ("spectator", "spectator"),
    ("music", "music"),
    ("wwise", "music"),
    ("audio", "music"),
    ("worldobject", "world-objects"),
    ("ui_", "interface"),
    ("hud", "interface"),
    ("panel", "interface"),
    ("screen", "interface"),
    ("lyshine", "interface"),
];

/// The area a name's first matching rule names, or 'unsorted'.
pub(crate) fn classify(name: Option<&str>) -> &'static str {
    let Some(name) = name else {
        return UNSORTED;
    };
    let lower = name.to_ascii_lowercase();
    RULES
        .iter()
        .find(|(needle, _)| lower.contains(needle))
        .map_or(UNSORTED, |(_, area)| *area)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rule_names_a_real_area() {
        for (needle, area) in RULES {
            assert!(!needle.is_empty());
            assert!(
                AREAS.contains(area),
                "{area} (from {needle}) is not a system id"
            );
        }
    }

    #[test]
    fn classifies_by_the_first_matching_rule() {
        assert_eq!(
            classify(Some("PaperdollComponentReplicatedState")),
            "inventory-equipment"
        );
        assert_eq!(classify(Some("CharacterControllerComponent")), "movement");
        assert_eq!(classify(Some("DeleteBucketReplication")), "unsorted");
        assert_eq!(classify(None), "unsorted");
    }
}
