//! Character names and ids: what the server registered, and what a client owns.
//!
//! The world log names the character UUID each peer registered; the world server
//! turns that UUID into the public name with the same local-character table as
//! `everfall-identity`. The table is kept here so `efm` needs no dependency on
//! the server workspace.

use crate::client::{SLOTS, Slot};
use serde::Serialize;
use std::fmt::Write as _;

/// A character as the world knows it: public name and UUID.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Character {
    pub name: String,
    pub id: String,
}

impl Character {
    /// Copy of `everfall_identity::local_characters()` in
    /// `server/crates/everfall-identity/src/lib.rs`: instance 1 is `1111...`,
    /// instance n >= 2 is SHA-256("azoth-character-{n}") formatted as RFC-4122
    /// v4; names are `Azoth_Dev` and `Azoth_Dev_n` for n = 1..=16 (the world
    /// takes 16 actors). Keep all 16 here in step when that crate changes.
    pub(crate) const LOCAL: [(&'static str, &'static str); 16] = [
        ("11111111-1111-1111-1111-111111111111", "Azoth_Dev"),
        ("0a3b7422-70d3-439f-838b-90f1e1971e2a", "Azoth_Dev_2"),
        ("e2ce394d-0923-4337-8c1f-5c1345cbc034", "Azoth_Dev_3"),
        ("04a344b8-7cfc-47ec-82aa-a33026c5de61", "Azoth_Dev_4"),
        ("c20356df-08a7-4b64-863b-dcc3ddf1d8b0", "Azoth_Dev_5"),
        ("23061862-b53c-42d9-84ed-23e815cdc6e5", "Azoth_Dev_6"),
        ("20632e2e-e5d7-4da5-8043-3cd9560e1294", "Azoth_Dev_7"),
        ("5a30274b-0a8b-412d-86df-8346bf5ae2be", "Azoth_Dev_8"),
        ("060c6081-d21c-4255-883f-d16c2a6f6ec0", "Azoth_Dev_9"),
        ("d8672cfc-8300-4b46-8cc5-a45c8018f198", "Azoth_Dev_10"),
        ("f6f79379-d9ba-496c-8530-4a39ac924d0d", "Azoth_Dev_11"),
        ("d09f98ef-0f33-4676-86eb-746137c6c732", "Azoth_Dev_12"),
        ("68e63d10-8917-49c2-85ca-cc0e53ab7ad4", "Azoth_Dev_13"),
        ("649979ea-65fc-4866-88a6-85ed6db0dc70", "Azoth_Dev_14"),
        ("f4f5d612-3b33-4ba1-8032-57894bff8b04", "Azoth_Dev_15"),
        ("155a13a0-6541-4da5-8686-c70c4aeb8f97", "Azoth_Dev_16"),
    ];

    /// A character from the server's registered UUID, preferring the name the
    /// server actually showed another player when the log has one.
    pub(crate) fn from_registered(id: &str, server_name: Option<&str>) -> Self {
        let name = server_name
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .or_else(|| {
                Self::LOCAL
                    .iter()
                    .find_map(|(known, name)| (*known == id).then_some((*name).to_owned()))
            })
            .unwrap_or_else(|| "Unknown".to_owned());
        Self {
            name,
            id: id.to_owned(),
        }
    }

    /// The character `efm` expects client `slot` to enter with (A -> 1, B -> 2...).
    pub(crate) fn expected(slot: Slot) -> Self {
        let index = SLOTS
            .iter()
            .position(|candidate| *candidate == slot)
            .unwrap_or(0);
        let (id, name) = Self::LOCAL[index];
        Self {
            name: name.to_owned(),
            id: id.to_owned(),
        }
    }

    /// `Azoth_Dev (11111111-...)` for messages and the success line.
    pub(crate) fn label(&self) -> String {
        format!("{} ({})", self.name, self.id)
    }
}

/// What `slot` entered with, and a warning when it is not the slot's seed.
#[derive(Debug)]
pub(crate) struct Verified {
    pub(crate) character: Character,
    pub(crate) warning: Option<String>,
}

/// Check the server-registered character of `slot` against the slot's expected
/// character and every other live client. A different character is a warning
/// (the user may have chosen another one); two live clients with the same
/// character is an error.
pub(crate) fn verify(
    slot: Slot,
    actual: Character,
    live: &[(Slot, Character)],
) -> Result<Verified, String> {
    let expected = Character::expected(slot);
    let other_live: Vec<Slot> = live
        .iter()
        .filter(|(other, character)| *other != slot && character.id == actual.id)
        .map(|(other, _)| *other)
        .collect();
    if !other_live.is_empty() {
        let others: Vec<String> = other_live.iter().map(ToString::to_string).collect();
        let mut message = format!(
            "duplicate character: client {slot} entered as {}",
            actual.label()
        );
        if actual.id != expected.id {
            let _ = write!(
                message,
                " but client {slot} was expected to be {}",
                expected.label()
            );
        }
        let _ = write!(
            message,
            " and client {} is already in the world as the same character",
            others.join(", ")
        );
        return Err(message);
    }
    let warning = if actual.id == expected.id {
        None
    } else {
        let mut message = format!(
            "character mismatch: client {slot} entered as {} but client {slot} was expected to be {}",
            actual.label(),
            expected.label()
        );
        if let Some(owner) = SLOTS
            .into_iter()
            .find(|other| *other != slot && Character::expected(*other).id == actual.id)
        {
            let _ = write!(message, "; that is client {owner}'s character");
        }
        Some(message)
    };
    Ok(Verified {
        character: actual,
        warning,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ch(id: &str, name: &str) -> Character {
        Character {
            id: id.to_owned(),
            name: name.to_owned(),
        }
    }

    #[test]
    fn every_slot_has_its_own_expected_character() {
        assert_eq!(Character::LOCAL.len(), 16);
        let ids: std::collections::BTreeSet<_> =
            Character::LOCAL.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids.len(), 16);
        for (index, (id, name)) in Character::LOCAL.iter().enumerate() {
            let n = index + 1;
            let expected_name = if n == 1 {
                "Azoth_Dev".to_owned()
            } else {
                format!("Azoth_Dev_{n}")
            };
            assert_eq!(*name, expected_name);
            assert_eq!(id.len(), 36, "{id}");
        }
        assert_eq!(Character::expected(SLOTS[0]).name, "Azoth_Dev");
        assert_eq!(Character::expected(SLOTS[1]).name, "Azoth_Dev_2");
        assert_eq!(
            Character::expected(SLOTS[1]).id,
            "0a3b7422-70d3-439f-838b-90f1e1971e2a"
        );
        let a = Character::expected(SLOTS[0]);
        let verified =
            verify(SLOTS[0], a.clone(), &[(SLOTS[0], a.clone())]).expect("expected character");
        assert_eq!(verified.character, a);
        assert_eq!(verified.warning, None);
    }

    #[test]
    fn a_mismatch_names_both_clients_and_the_expected_character() {
        let a = ch("11111111-1111-1111-1111-111111111111", "Azoth_Dev");
        let b = ch("0a3b7422-70d3-439f-838b-90f1e1971e2a", "Azoth_Dev_2");
        let live = vec![(SLOTS[0], a.clone()), (SLOTS[1], a.clone())];
        let error = verify(SLOTS[1], a.clone(), &live).expect_err("B got A's character");
        assert!(error.contains("client B entered as Azoth_Dev"), "{error}");
        assert!(error.contains("expected to be Azoth_Dev_2"), "{error}");
        assert!(
            error.contains("client A is already in the world"),
            "{error}"
        );
        assert_eq!(error.matches("client A").count(), 1, "{error}");

        // A chosen character without another live client is only a warning.
        let live = vec![(SLOTS[1], Character::expected(SLOTS[1]))];
        let warning = verify(SLOTS[1], a, &live).expect("mismatch is a warning");
        assert_eq!(warning.character.name, "Azoth_Dev");
        let text = warning.warning.expect("warning text");
        assert!(text.contains("client B entered as Azoth_Dev"), "{text}");
        assert!(text.contains("expected to be Azoth_Dev_2"), "{text}");
        assert!(text.contains("that is client A's character"), "{text}");

        // The expected character is still fine for A.
        let live = vec![(SLOTS[0], Character::expected(SLOTS[0])), (SLOTS[1], b)];
        assert_eq!(
            verify(SLOTS[0], Character::expected(SLOTS[0]), &live)
                .expect("A expected")
                .character,
            Character::expected(SLOTS[0])
        );
        assert_eq!(
            verify(SLOTS[1], Character::expected(SLOTS[1]), &live)
                .expect("B expected")
                .character,
            Character::expected(SLOTS[1])
        );
    }

    #[test]
    fn a_created_character_is_only_a_warning() {
        let created = ch("44444444-4444-4444-8444-444444444444", "Unknown");
        let live = vec![(SLOTS[0], created.clone())];
        let verified = verify(SLOTS[0], created.clone(), &live).expect("chosen character is fine");
        assert_eq!(verified.character, created);
        let warning = verified.warning.expect("warning text");
        assert!(
            warning.contains("client A entered as Unknown (4444"),
            "{warning}"
        );
        assert!(warning.contains("expected to be Azoth_Dev"), "{warning}");
        assert!(!warning.contains("that is client"), "{warning}");
    }

    #[test]
    fn a_duplicate_with_the_right_expected_character_names_both_clients() {
        let b_id = Character::expected(SLOTS[1]).id;
        let duplicate_b = ch(&b_id, "Azoth_Dev_2");
        // A and B both live with B's expected id, B is checked first as the newly entering client.
        let live = vec![
            (SLOTS[0], duplicate_b.clone()),
            (SLOTS[1], duplicate_b.clone()),
        ];
        let error = verify(SLOTS[1], duplicate_b, &live).expect_err("duplicate");
        assert!(
            error.contains("duplicate character: client B entered as Azoth_Dev_2"),
            "{error}"
        );
        assert!(
            error.contains("client A is already in the world"),
            "{error}"
        );
    }
}
