//! What sort of thing a map entry names.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::Error;

/// The kind of thing an entry names. Each variant's kebab-case tag is both its
/// serialized value and the prefix of the entry's id (for example 'wire:3183').
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Kind {
    /// A Javelin wire type: a message the client sends or receives by number.
    Wire,
    /// An AZ reflected type with no wire number of its own.
    Type,
    /// A client facet factory, when its name matches no wire or type entry.
    Facet,
    /// An AOI trait, named by its '`Namespace::Trait`' registration string.
    Trait,
    /// A message an AOI trait dispatches that has no GUID and is not a wire type.
    TraitMessage,
    /// A gateway REST route.
    Route,
    /// A named gateway or SDK operation string.
    Operation,
    /// A reflected data model from the derived model scan.
    Model,
    /// A reflected enum from the derived enum scan.
    Enum,
    /// A candidate field-name table keyed by the function that registers it.
    FieldTable,
    /// A function already confirmed in the client-functions registry.
    Function,
    /// A game data file listed by the pak inventory.
    DataTable,
}

impl Kind {
    /// Every variant, in a fixed order, for '--kind' validation and listings.
    pub(crate) const ALL: [Kind; 12] = [
        Kind::Wire,
        Kind::Type,
        Kind::Facet,
        Kind::Trait,
        Kind::TraitMessage,
        Kind::Route,
        Kind::Operation,
        Kind::Model,
        Kind::Enum,
        Kind::FieldTable,
        Kind::Function,
        Kind::DataTable,
    ];

    /// The kebab-case tag used in ids and on the command line.
    pub(crate) const fn tag(self) -> &'static str {
        match self {
            Kind::Wire => "wire",
            Kind::Type => "type",
            Kind::Facet => "facet",
            Kind::Trait => "trait",
            Kind::TraitMessage => "trait-message",
            Kind::Route => "route",
            Kind::Operation => "operation",
            Kind::Model => "model",
            Kind::Enum => "enum",
            Kind::FieldTable => "field-table",
            Kind::Function => "function",
            Kind::DataTable => "data-table",
        }
    }

    /// The id 'kind:key', the entry's identity in entries.jsonl and notes.jsonl.
    pub(crate) fn id(self, key: &str) -> String {
        format!("{self}:{key}")
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.tag())
    }
}

impl FromStr for Kind {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Kind::ALL
            .into_iter()
            .find(|kind| kind.tag() == text)
            .ok_or_else(|| Error::new(format!("not a kind: {text}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tag_round_trips_through_display_and_from_str() {
        for kind in Kind::ALL {
            assert_eq!(kind.tag().parse::<Kind>().expect("known tag"), kind);
            assert_eq!(kind.to_string(), kind.tag());
        }
        assert!("made-up".parse::<Kind>().is_err());
        assert_eq!(Kind::Wire.id("3183"), "wire:3183");
    }

    #[test]
    fn serializes_as_its_tag() {
        let text = serde_json::to_string(&Kind::FieldTable).expect("serializes");
        assert_eq!(text, "\"field-table\"");
    }
}
