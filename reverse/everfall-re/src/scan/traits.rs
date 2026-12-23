//! AOI trait registry: which messages each area-of-interest trait handles.
//!
//! Read from the mangled template name
//! `?$InstallRegistrationHook@V<Message>@<Trait>@<SubNs>@@@<Ns>@<Root>@@YA_NXZ`,
//! where the compiler wrote both halves, so no adjacency is guessed.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::bytes::{find_all, latin1};
use crate::pe::Pe;

const COMMENT: &str = "Every AOI trait this build registers, with the message types it handles, read from the mangled '?$InstallRegistrationHook@V<Message>@<Trait>@...' template names. Layout-independent (the compiler wrote both halves), so this is [E], unlike the proximity-paired GUID regions. These messages have NO GUID and are NOT Javelin typed messages; they dispatch inside the trait system. 'Hub::Javelin::ClientMessages' is the client-facing set. Regenerate with `everfall-re traits`.";

const HOOK: &[u8] = b"?$InstallRegistrationHook@V";

const PHYSICS: &str = "Aoi::PhysicsTrait";
/// Messages of the physics trait that a right scan must find.
const PINNED: [&str; 10] = [
    "RegisterCharacterMsg",
    "UnregisterCharacterMsg",
    "RequestCharacterSetPositionMsg",
    "RequestCharacterSetPositionWithOrientationMsg",
    "RequestCharacterPositionDeltaMsg",
    "RequestCharacterPositionDeltaWithOrientationMsg",
    "RequestIsCharacterReadyMsg",
    "RegisterRigidBodyMsg",
    "UpdateRigidBodyMsg",
    "UnregisterRigidBodyMsg",
];

#[derive(Serialize)]
pub(crate) struct Registry {
    #[serde(rename = "$comment")]
    comment: &'static str,
    pub(crate) build_sha256: String,
    pub(crate) trait_count: usize,
    pub(crate) pair_count: usize,
    pub(crate) traits: BTreeMap<String, BTreeSet<String>>,
}

/// The identifier at the front of `text` and what follows it.
fn identifier(text: &[u8]) -> Option<(&[u8], &[u8])> {
    let length = text
        .iter()
        .take_while(|&&b| b.is_ascii_alphanumeric() || b == b'_')
        .count();
    (length > 0).then(|| text.split_at(length))
}

/// `(message, trait key)` when a complete hook name starts after the marker.
fn parse(text: &[u8]) -> Option<(String, String)> {
    let (message, text) = identifier(text)?;
    let (trait_name, text) = identifier(text.strip_prefix(b"@")?)?;
    let (sub_namespace, text) = identifier(text.strip_prefix(b"@")?)?;
    let (_, text) = identifier(text.strip_prefix(b"@@@")?)?;
    let (_, text) = identifier(text.strip_prefix(b"@")?)?;
    text.strip_prefix(b"@@YA_NXZ")?;
    let key = format!("{}::{}", latin1(sub_namespace), latin1(trait_name));
    Some((latin1(message), key))
}

pub(crate) fn scan(pe: &Pe) -> Registry {
    let mut traits: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for at in find_all(pe.data(), HOOK) {
        if let Some((message, key)) = parse(&pe.data()[at + HOOK.len()..]) {
            traits.entry(key).or_default().insert(message);
        }
    }
    Registry {
        comment: COMMENT,
        build_sha256: pe.sha256().to_owned(),
        trait_count: traits.len(),
        pair_count: traits.values().map(BTreeSet::len).sum(),
        traits,
    }
}

impl Registry {
    pub(crate) fn problems(&self) -> Vec<String> {
        let found = self.traits.get(PHYSICS);
        PINNED
            .iter()
            .filter(|message| !found.is_some_and(|set| set.contains(**message)))
            .map(|message| format!("{PHYSICS}: missing {message}"))
            .collect()
    }

    pub(crate) fn summary(&self) -> String {
        format!(
            "{} traits, {} trait/message pairs, {PHYSICS} carries {} messages",
            self.trait_count,
            self.pair_count,
            self.traits.get(PHYSICS).map_or(0, BTreeSet::len)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pe::synthetic::pe;

    #[test]
    fn reads_message_and_trait_from_complete_names_only() {
        let text =
            b"\0.?AV?$InstallRegistrationHook@VMoveMsg@PhysicsTrait@Aoi@@@Hub@Amazon@@YA_NXZ@\0\
            ?$InstallRegistrationHook@VCutMsg@PhysicsTrait@Aoi@@@Hub@Amazon@@YA_N";
        let registry = scan(&pe(&[(".data", 0x1000, text.to_vec())]));
        assert_eq!((registry.trait_count, registry.pair_count), (1, 1));
        assert!(registry.traits[PHYSICS].contains("MoveMsg"));
        assert_eq!(registry.problems().len(), PINNED.len());
    }
}
