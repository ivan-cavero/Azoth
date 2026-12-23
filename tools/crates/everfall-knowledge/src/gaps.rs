//! What we have seen in the client and not placed in the dictionary yet.

use std::collections::BTreeSet;
use std::fmt;

use crate::base::KnowledgeBase;
use crate::record::EvidenceRef;

/// The entries that still need a place.
#[derive(Debug, Clone)]
pub struct Gaps<'base> {
    /// Client components that belong to no system.
    pub components: Vec<&'base str>,
    /// Systems that no client component points at.
    pub systems: Vec<&'base str>,
    /// Cards that no capability uses as evidence.
    pub cards: Vec<&'base str>,
    /// Capabilities nobody has checked, as `system/capability`.
    pub drafts: Vec<String>,
}

impl KnowledgeBase {
    /// Lists what is not classified, not used or not checked.
    pub fn gaps(&self) -> Gaps<'_> {
        let mut used = BTreeSet::new();
        let mut drafts = Vec::new();
        for system in self.systems.values() {
            for capability in &system.capabilities {
                used.extend(capability.evidence.iter().filter_map(|link| match link {
                    EvidenceRef::Card(uid) => Some(uid),
                    _ => None,
                }));
                if !capability.reviewed {
                    drafts.push(format!("{}/{}", system.id, capability.id));
                }
            }
        }
        let places: BTreeSet<_> = self.classified.values().collect();
        Gaps {
            components: self
                .components
                .iter()
                .filter(|name| !self.classified.contains_key(*name))
                .map(String::as_str)
                .collect(),
            systems: self
                .systems
                .keys()
                .filter(|id| !places.contains(id))
                .map(String::as_str)
                .collect(),
            cards: self
                .cards
                .iter()
                .filter(|uid| !used.contains(uid))
                .map(String::as_str)
                .collect(),
            drafts,
        }
    }
}

impl fmt::Display for Gaps<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let drafts: Vec<&str> = self.drafts.iter().map(String::as_str).collect();
        write_list(f, "client components without a system", &self.components)?;
        write_list(f, "systems without a client component", &self.systems)?;
        write_list(f, "cards that no capability cites", &self.cards)?;
        write_list(f, "capabilities nobody has checked", &drafts)
    }
}

fn write_list(f: &mut fmt::Formatter<'_>, title: &str, names: &[&str]) -> fmt::Result {
    writeln!(f, "{title}: {}", names.len())?;
    for name in names {
        writeln!(f, "  {name}")?;
    }
    Ok(())
}
