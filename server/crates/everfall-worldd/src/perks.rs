//! Perk numbers, by their `PerkID_...` name, from `everfall-pak`'s table.
//!
//! Without the table every perk stays 0: a wardrobe line or an item's default perk
//! then names nothing, which is safe (an empty perk slot), rather than inventing a number.

use std::collections::HashMap;
use std::{env, fs};

use crate::log;

const FILE_ENV: &str = "EVERFALL_PERKS_FILE";
const DEFAULT_FILE: &str = ".azoth/items/server-perks.tsv";

/// Every perk's number, by its id in lower case.
#[derive(Debug, Default)]
pub(crate) struct Perks(HashMap<String, u16>);

impl Perks {
    pub(crate) fn from_env() -> Self {
        let file = env::var(FILE_ENV).unwrap_or_else(|_| DEFAULT_FILE.to_owned());
        if let Ok(table) = fs::read_to_string(&file) {
            Self::parse(&table)
        } else {
            log::log(format_args!(
                "perks table {file} is absent: every perk stays 0"
            ));
            Self::default()
        }
    }

    /// Lines that are not a perk are left out: the first one is the header.
    pub(crate) fn parse(table: &str) -> Self {
        Self(table.lines().filter_map(entry).collect())
    }

    /// The perk's number, 0 when its id is not in the table.
    pub(crate) fn get(&self, id: &str) -> u16 {
        self.0.get(&id.to_ascii_lowercase()).copied().unwrap_or(0)
    }
}

fn entry(line: &str) -> Option<(String, u16)> {
    let mut columns = line.split('\t');
    let number = columns.next()?.parse().ok()?;
    let id = columns.next()?.to_ascii_lowercase();
    Some((id, number))
}

#[cfg(test)]
mod tests {
    use super::Perks;

    const TABLE: &str = "number\tid\tname_es\tname_en\n\
        1\tPerkID_Gem_WildernessWard4\tProtección contra las tierras salvajes IV\tWilderness Ward IV\n\
        4\tPerkID_Gem_LightningDMG1\tElectrificado I\tElectrified I\n";

    #[test]
    fn a_known_id_resolves_and_an_unknown_one_stays_zero() {
        let perks = Perks::parse(TABLE);
        assert_eq!(perks.get("PerkID_Gem_LightningDMG1"), 4);
        assert_eq!(perks.get("perkid_gem_lightningdmg1"), 4, "case-insensitive");
        assert_eq!(perks.get("PerkID_Gem_EmptyGemSlot"), 0, "not in the table");
    }
}
