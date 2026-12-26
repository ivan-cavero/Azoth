//! The local characters: the id and name each game instance plays with.
//!
//! The gateway hands a character to the client, and the client brings back only
//! its id to the world server. Both processes use this crate, so the name others
//! see is the one the player picked in the character list.
//!
//! shortcut: names are computed, not stored. A character database replaces this
//! crate the day players can create characters.

use std::fmt::Write as _;

use sha2::{Digest, Sha256};

/// The character of instance 1, and of a client that names no instance.
pub const FIRST_CHARACTER_ID: &str = "11111111-1111-1111-1111-111111111111";

/// The name of the first character; the others add their instance number.
pub const DEFAULT_CHARACTER_NAME: &str = "Azoth_Dev";

/// How many instances [`character_name`] looks through. The world takes 16 actors.
const KNOWN_INSTANCES: i64 = 16;

/// The character id of one game instance.
///
/// The ids are computed on purpose: a restart must return the same character, or
/// the client's saved data and the world's session disagree.
#[must_use]
pub fn character_for_instance(instance: Option<i64>) -> String {
    let n = instance.unwrap_or(0);
    if n <= 1 {
        return FIRST_CHARACTER_ID.to_owned();
    }
    let digest = Sha256::digest(format!("azoth-character-{n}").as_bytes())
        .iter()
        .fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        });
    // Keep the RFC-4122 v4 shape the client already accepts.
    format!(
        "{}-{}-4{}-8{}-{}",
        &digest[0..8],
        &digest[8..12],
        &digest[13..16],
        &digest[17..20],
        &digest[20..32]
    )
}

/// The character name of one game instance.
///
/// The names must differ: the client would not start a login from a second
/// character that had the first one's name.
#[must_use]
pub fn character_name_for_instance(instance: Option<i64>, default: &str) -> String {
    let n = instance.unwrap_or(0);
    if n <= 1 {
        return default.to_owned();
    }
    format!("{default}_{n}")
}

/// The id, in RFC byte order, and the name of every local character.
pub fn local_characters() -> impl Iterator<Item = ([u8; 16], String)> {
    (1..=KNOWN_INSTANCES).filter_map(|n| {
        let id = character_for_instance(Some(n)).replace('-', "");
        let id = u128::from_str_radix(&id, 16).ok()?.to_be_bytes();
        Some((
            id,
            character_name_for_instance(Some(n), DEFAULT_CHARACTER_NAME),
        ))
    })
}

/// The name of the character with this id (RFC byte order), if it is a local one.
#[must_use]
pub fn character_name(id: [u8; 16]) -> Option<String> {
    local_characters().find_map(|(known, name)| (known == id).then_some(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(id: &str) -> [u8; 16] {
        u128::from_str_radix(&id.replace('-', ""), 16)
            .expect("a UUID")
            .to_be_bytes()
    }

    #[test]
    fn every_instance_finds_its_own_name_from_its_id() {
        assert_eq!(
            character_name(bytes(FIRST_CHARACTER_ID)).as_deref(),
            Some("Azoth_Dev")
        );
        let second = character_for_instance(Some(2));
        assert_eq!(
            character_name(bytes(&second)).as_deref(),
            Some("Azoth_Dev_2")
        );
        assert_eq!(character_name([0x42; 16]), None);
    }
}
