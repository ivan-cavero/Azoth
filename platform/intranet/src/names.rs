//! The names that come from the client: its type table, its components, and the places in
//! its code that we wrote something about.

use crate::{
    Failure,
    record::{Mark, State, read_json},
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

/// The side of a component that receives a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    Server,
    Client,
}

/// One row of the client's type table. Its position is the wire id.
#[derive(Debug, Clone)]
pub(crate) struct Wire {
    pub(crate) id: u32,
    pub(crate) guid: String,
    /// What the client's own registration code calls it.
    pub(crate) registration: Option<Registration>,
    /// The name the type registry gives it, when that is another one.
    pub(crate) registry_name: Option<String>,
}

impl Wire {
    /// `0x8a`
    pub(crate) fn key(&self) -> String {
        format!("{:#x}", self.id)
    }

    pub(crate) fn name(&self) -> Option<&str> {
        self.registration
            .as_ref()
            .map(|found| found.name.as_str())
            .or(self.registry_name.as_deref())
    }

    /// Its name for people. A hundred types are called `State`, so a short name goes with
    /// its owner: `ActorMover::State`.
    pub(crate) fn title(&self) -> String {
        match (&self.registration, self.name()) {
            (Some(found), Some(name)) if name.len() < 10 && !found.owner.is_empty() => {
                format!("{}::{name}", found.owner)
            }
            (_, Some(name)) => name.to_owned(),
            (_, None) => "No name yet".to_owned(),
        }
    }
}

/// The code in the client that ties a name to a wire id.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Registration {
    pub(crate) name: String,
    #[serde(rename = "trait")]
    pub(crate) owner: String,
    pub(crate) record_fn: Option<String>,
    pub(crate) thunk: Option<String>,
    pub(crate) type_descriptor: Option<String>,
}

/// One type of the client's registry.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct RegisteredType {
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) guid: String,
    pub(crate) wire_type: Option<u32>,
}

/// One component of the client.
#[derive(Debug, Clone, Default)]
pub(crate) struct Component {
    /// A system id, `engine` or `test`; absent when nobody placed it.
    pub(crate) place: Option<String>,
    /// False when only the name of a message mentions it.
    pub(crate) is_registered: bool,
    pub(crate) wires: Vec<u32>,
}

/// Something we wrote down about the client's code.
#[derive(Debug, Clone)]
pub(crate) struct Landmark {
    /// Where it is, as it was written. Half of the entries describe it with words.
    pub(crate) place: String,
    /// The addresses from the first to the last, when `place` starts with one.
    pub(crate) range: Option<(u64, u64)>,
    pub(crate) build: Option<String>,
    pub(crate) what: String,
    pub(crate) found_by: String,
    pub(crate) replaced_by: Option<String>,
    /// What later entries added under names of their own.
    pub(crate) notes: Vec<(String, String)>,
}

impl Landmark {
    /// Says first whether the entry can be used with the client of the type table.
    pub(crate) fn state(&self, build: &str) -> State {
        let (mark, label) = if self.replaced_by.is_some() {
            (Mark::Cross, "Superseded")
        } else if self
            .notes
            .iter()
            .any(|(name, _)| name.to_ascii_lowercase().starts_with("corrected"))
        {
            (Mark::Bar, "Corrected")
        } else if self.build.as_deref() == Some(build) {
            (Mark::Full, "Current client")
        } else if self.build.is_some() {
            (Mark::Bar, "Older client")
        } else {
            (Mark::Empty, "Client not recorded")
        };
        State { mark, label }
    }
}

/// Everything the client's own files name.
#[derive(Debug, Clone, Default)]
pub(crate) struct Names {
    /// The client the type table was read from.
    pub(crate) build: String,
    pub(crate) wires: Vec<Wire>,
    pub(crate) types: Vec<RegisteredType>,
    pub(crate) components: BTreeMap<String, Component>,
    /// How many components `components.json` places, as the records tool counts them.
    pub(crate) placed: usize,
    pub(crate) landmarks: BTreeMap<String, Landmark>,
}

#[derive(Deserialize)]
struct TypeTable {
    build_sha256: String,
    rows: Vec<TypeRow>,
}

#[derive(Deserialize)]
struct TypeRow {
    index: u32,
    guid: String,
    #[serde(default)]
    names: Vec<Registration>,
}

#[derive(Deserialize)]
struct TypeRegistry {
    types: Vec<RegisteredType>,
}

impl Names {
    /// Reads the type table and the type registry of one client build.
    pub(crate) fn read_types(&mut self, table: &str, registry: &str) -> Result<(), Failure> {
        let table: TypeTable = read_json(table)?;
        let registry: TypeRegistry = read_json(registry)?;
        let mut registry_names: HashMap<u32, &str> = HashMap::new();
        for registered in &registry.types {
            if let Some(id) = registered.wire_type {
                registry_names.entry(id).or_insert(&registered.name);
            }
            if let Some((component, _)) = component_of(&registered.name) {
                self.components
                    .entry(component.to_owned())
                    .or_default()
                    .is_registered = true;
            }
        }
        for row in table.rows {
            let registration = row.names.into_iter().next();
            if let Some((component, _)) = registration
                .as_ref()
                .and_then(|found| component_of(&found.name))
            {
                self.components
                    .entry(component.to_owned())
                    .or_default()
                    .wires
                    .push(row.index);
            }
            let registry_name = registry_names
                .get(&row.index)
                .filter(|name| {
                    registration
                        .as_ref()
                        .is_none_or(|found| found.name != **name)
                })
                .map(|name| (*name).to_owned());
            self.wires.push(Wire {
                id: row.index,
                guid: row.guid,
                registration,
                registry_name,
            });
        }
        self.build = table.build_sha256;
        self.types = registry.types;
        Ok(())
    }

    /// Reads which system each component belongs to.
    pub(crate) fn read_places(&mut self, text: &str) -> Result<(), Failure> {
        let places: BTreeMap<String, String> = read_json(text)?;
        self.placed = places.len();
        for (name, place) in places {
            if let Some(component) = self.components.get_mut(&name) {
                component.place = Some(place);
            }
        }
        Ok(())
    }

    /// Reads what is written about the client's code.
    pub(crate) fn read_landmarks(&mut self, text: &str) -> Result<(), Failure> {
        let entries: BTreeMap<String, Value> = read_json(text)?;
        self.landmarks = entries
            .into_iter()
            .filter_map(|(key, value)| Some((key, landmark(&value)?)))
            .collect();
        Ok(())
    }

    pub(crate) fn wire(&self, id: u32) -> Option<&Wire> {
        self.wires.iter().find(|wire| wire.id == id)
    }

    /// The components the records tool counts: those of the type registry.
    pub(crate) fn registered_components(&self) -> usize {
        self.components
            .values()
            .filter(|component| component.is_registered)
            .count()
    }
}

/// The component and the side in a name such as `PlayerComponentServerFacet_RequestX`.
pub(crate) fn component_of(name: &str) -> Option<(&str, Side)> {
    let server = name.find("ComponentServerFacet");
    let client = name.find("ComponentClientFacet");
    let (end, side) = match (server, client) {
        (Some(server), Some(client)) if client < server => (client, Side::Client),
        (Some(server), _) => (server, Side::Server),
        (None, Some(client)) => (client, Side::Client),
        (None, None) => return None,
    };
    let component = name[..end].rsplit("::").next()?;
    (!component.is_empty()).then_some((component, side))
}

/// Reads `0x146e65660` or `FUN_146e65660`. Shorter numbers are not addresses.
pub(crate) fn address(text: &str) -> Option<u64> {
    let digits = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("FUN_"))
        .or_else(|| text.strip_prefix("fun_"))?;
    if digits.len() < 7 || digits.len() > 15 {
        return None;
    }
    u64::from_str_radix(digits, 16).ok()
}

fn landmark(value: &Value) -> Option<Landmark> {
    let entry = value.as_object()?;
    let text = |name: &str| entry.get(name).and_then(Value::as_str);
    let place = text("va").unwrap_or_default().to_owned();
    let known = [
        "va",
        "end",
        "what",
        "found_by",
        "build_sha256",
        "superseded_by",
    ];
    Some(Landmark {
        range: range(&place, text("end")),
        build: text("build_sha256").map(str::to_owned),
        what: text("what")?.to_owned(),
        found_by: text("found_by").unwrap_or_default().to_owned(),
        replaced_by: text("superseded_by").map(str::to_owned),
        notes: entry
            .iter()
            .filter(|(name, _)| !known.contains(&name.as_str()))
            .filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_owned())))
            .collect(),
        place,
    })
}

/// The addresses a place covers: `0x14…`, or `0x14…-0x14…`, or one with its own end.
fn range(place: &str, end: Option<&str>) -> Option<(u64, u64)> {
    let mut parts = place.split(|sign: char| !sign.is_ascii_alphanumeric());
    let first = address(parts.next()?)?;
    let is_span = place.contains('-') && !place.contains(' ');
    let last = end
        .and_then(address)
        .or_else(|| parts.next().filter(|_| is_span).and_then(address))
        .filter(|last| *last > first);
    Some((first, last.unwrap_or(first)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_facet_name_gives_its_component_and_side() {
        assert_eq!(
            component_of("PlayerComponentServerFacet_RequestX"),
            Some(("Player", Side::Server))
        );
        assert_eq!(
            component_of("Javelin::MountComponentClientFacetConfig"),
            Some(("Mount", Side::Client))
        );
        assert_eq!(component_of("PingMsg"), None);
        assert_eq!(component_of("ComponentServerFacet"), None);
    }

    #[test]
    fn only_a_long_number_is_an_address() {
        assert_eq!(address("0x146e65660"), Some(0x1_46e6_5660));
        assert_eq!(address("FUN_146e65660"), Some(0x1_46e6_5660));
        assert_eq!(address("0x8a"), None);
        assert_eq!(address("146e65660"), None);
    }

    #[test]
    fn a_landmark_covers_a_range_only_when_it_says_so() {
        let place = |text, end| range(text, end);
        assert_eq!(
            place("0x141000000", None),
            Some((0x1_4100_0000, 0x1_4100_0000))
        );
        assert_eq!(
            place("0x141000000", Some("0x141000040")),
            Some((0x1_4100_0000, 0x1_4100_0040))
        );
        assert_eq!(
            place("0x141000000-0x141000300", None),
            Some((0x1_4100_0000, 0x1_4100_0300))
        );
        assert_eq!(
            place("0x141000000 (red) / 0x142000000 (amber)", None),
            Some((0x1_4100_0000, 0x1_4100_0000))
        );
        assert_eq!(place("not a VA: a screenshot", None), None);
        assert_eq!(place("research/atlas/javelin-messages.json", None), None);
    }

    #[test]
    fn a_wire_keeps_the_registry_name_only_when_it_differs() {
        let table = r#"{"build_sha256":"b","rows":[
            {"index":0,"guid":"A","names":[{"name":"PingMsg","trait":"Hub"}]},
            {"index":1,"guid":"B","names":[{"name":"TaskComponentClientFacet_OnTask","trait":""}]},
            {"index":2,"guid":"C"}]}"#;
        let registry = r#"{"types":[{"name":"PingMsg","guid":"a","wire_type":0},
            {"name":"min","guid":"b","wire_type":1},{"name":"Other","guid":"c","wire_type":null}]}"#;
        let mut names = Names::default();
        names.read_types(table, registry).unwrap();
        names.read_places(r#"{"Task":"objectives"}"#).unwrap();
        assert_eq!(names.wires[0].registry_name, None);
        assert_eq!(names.wires[1].registry_name.as_deref(), Some("min"));
        assert_eq!(names.wires[2].name(), None);
        assert_eq!(names.components["Task"].wires, [1]);
        assert_eq!(
            names.components["Task"].place,
            Some("objectives".to_owned())
        );
        assert_eq!(names.registered_components(), 0);
    }
}
