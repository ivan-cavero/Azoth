//! The equipment catalogue under `.azoth/items`: everything a player can equip, read
//! only by `items.rs`. This is the one place the site reads inside `.azoth/`, and only
//! these two files and the icons they name (README.md, "What it never shows").

use crate::library::Stamp;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

/// A number or a string in the source data, read as text either way.
fn flexible_text<'de, D>(de: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(
        Option::<Value>::deserialize(de)?.and_then(|value| match value {
            Value::String(text) => Some(text),
            // The game's tables store a whole tier as a float ("5.0"); show it as "5".
            Value::Number(number) => {
                let text = number.to_string();
                Some(
                    text.strip_suffix(".0")
                        .map_or_else(|| text.clone(), str::to_owned),
                )
            }
            Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => None,
        }),
    )
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct GearScore {
    #[serde(default)]
    pub(crate) min: Option<f64>,
    #[serde(default)]
    pub(crate) max: Option<f64>,
    #[serde(default)]
    pub(crate) fixed: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Appearance {
    #[serde(default)]
    pub(crate) male: Option<String>,
    #[serde(default)]
    pub(crate) female: Option<String>,
    #[serde(default)]
    pub(crate) weapon: Option<String>,
}

/// One entry of `item.perk_details`: a perk's own wire number and both names, next to
/// the bare id that `perks` already carries.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PerkDetail {
    pub(crate) number: i64,
    pub(crate) id: String,
    #[serde(default)]
    pub(crate) name_es: Option<String>,
    #[serde(default)]
    pub(crate) name_en: Option<String>,
}

impl Appearance {
    pub(crate) fn is_empty(&self) -> bool {
        self.male.is_none() && self.female.is_none() && self.weapon.is_none()
    }
}

/// One line of `equipment.jsonl`. Any field can be missing or null in the source data.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Item {
    pub(crate) id: String,
    #[serde(default)]
    pub(crate) name_es: Option<String>,
    #[serde(default)]
    pub(crate) name_en: Option<String>,
    #[serde(default)]
    pub(crate) name_key: Option<String>,
    #[serde(default)]
    pub(crate) category: Option<String>,
    #[serde(default, rename = "type")]
    pub(crate) kind: Option<String>,
    #[serde(default)]
    pub(crate) slots: Vec<String>,
    #[serde(default, deserialize_with = "flexible_text")]
    pub(crate) tier: Option<String>,
    #[serde(default, deserialize_with = "flexible_text")]
    pub(crate) rarity: Option<String>,
    #[serde(default)]
    pub(crate) gear_score: GearScore,
    /// What the game shows. The raw `weight` of the item tables is another number.
    #[serde(default, rename = "shown_weight")]
    pub(crate) weight: Option<f64>,
    #[serde(default)]
    pub(crate) durability: Option<f64>,
    #[serde(default)]
    pub(crate) weight_class: Option<String>,
    #[serde(default)]
    pub(crate) appearance: Appearance,
    #[serde(default)]
    pub(crate) numeric_ids: Map<String, Value>,
    #[serde(default)]
    pub(crate) stats: Map<String, Value>,
    #[serde(default)]
    pub(crate) perks: Vec<Value>,
    #[serde(default)]
    pub(crate) perk_details: Vec<PerkDetail>,
    #[serde(default)]
    pub(crate) icon: Option<String>,
    #[serde(default)]
    pub(crate) flags: Vec<String>,
    /// How the client and server name this item on the wire. Not in every row yet.
    #[serde(default)]
    pub(crate) number: Option<i64>,
    #[serde(default)]
    pub(crate) number_certain: Option<bool>,
    #[serde(default)]
    pub(crate) table: Option<String>,
    #[serde(default)]
    pub(crate) source: Map<String, Value>,
}

impl Item {
    /// The Spanish name, falling back to the English one and then the id, so a card always
    /// has something to show.
    pub(crate) fn display_name(&self) -> &str {
        [self.name_es.as_deref(), self.name_en.as_deref()]
            .into_iter()
            .flatten()
            .find(|text| !text.is_empty())
            .unwrap_or(&self.id)
    }

    /// True when a flag marks the row as not a real, obtainable item.
    pub(crate) fn is_test_or_deprecated(&self) -> bool {
        self.flags.iter().any(|flag| {
            let flag = flag.to_ascii_lowercase();
            flag.contains("deprecated") || flag.contains("test")
        })
    }

    /// The icon file name, only when it is a plain, safe file name.
    fn icon_file_name(&self) -> Option<&str> {
        self.icon.as_deref().filter(|icon| is_safe_icon_name(icon))
    }

    pub(crate) fn matches_words(&self, words: &[String]) -> bool {
        if words.is_empty() {
            return true;
        }
        let haystack = [
            self.id.as_str(),
            self.name_es.as_deref().unwrap_or_default(),
            self.name_en.as_deref().unwrap_or_default(),
            self.name_key.as_deref().unwrap_or_default(),
        ]
        .join(" ")
        .to_ascii_lowercase();
        words.iter().all(|word| {
            haystack.contains(word.as_str())
                || word
                    .parse::<i64>()
                    .is_ok_and(|number| self.number == Some(number))
        })
    }
}

/// True for a plain file name: no separator, no `..`, and a `.png` extension, because that
/// is the only shape `everfall-pak equipment` writes under `.azoth/items/icons/`.
fn is_safe_icon_name(name: &str) -> bool {
    !name.is_empty()
        && !name.contains(['/', '\\'])
        && !name.contains("..")
        && name.to_ascii_lowercase().ends_with(".png")
}

/// Reads one item per line. A line that is not valid JSON, or not a readable item, is
/// skipped and counted, so one broken line never takes the whole catalogue down.
fn parse_jsonl(text: &str) -> (Vec<Item>, usize) {
    let mut items = Vec::new();
    let mut broken = 0;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        match serde_json::from_str(line) {
            Ok(item) => items.push(item),
            Err(_) => broken += 1,
        }
    }
    (items, broken)
}

/// What `.azoth/items/summary.json` says: client build, extraction date and totals, shown
/// as whatever keys it has rather than a fixed shape nobody has promised yet.
pub(crate) type Summary = Map<String, Value>;

fn data_path(root: &Path) -> PathBuf {
    root.join(".azoth/items/equipment.jsonl")
}

fn summary_path(root: &Path) -> PathBuf {
    root.join(".azoth/items/summary.json")
}

fn icons_dir(root: &Path) -> PathBuf {
    root.join(".azoth/items/icons")
}

/// The two files' stamps, so a caller can tell when `Catalog::load` would read something new.
pub(crate) fn stamps(root: &Path) -> (Option<Stamp>, Option<Stamp>) {
    (
        Stamp::read(&data_path(root)),
        Stamp::read(&summary_path(root)),
    )
}

/// A snapshot of the equipment catalogue. Empty, with no error, when `equipment.jsonl` is
/// not there yet.
#[derive(Debug)]
pub(crate) struct Catalog {
    pub(crate) items: Vec<Item>,
    pub(crate) summary: Option<Summary>,
    pub(crate) broken_lines: usize,
    file_present: bool,
    icons_dir: PathBuf,
    /// Icon file names a loaded item actually carries. A requested name is compared against
    /// this set and the path is built from our own copy of it, never from the request.
    icon_names: HashSet<String>,
}

impl Catalog {
    /// Reads `.azoth/items` under `root` once. Call again (through a fresh value) when
    /// `stamps` says a file moved.
    pub(crate) fn load(root: &Path) -> Self {
        if stamps(root).0.is_none() {
            return Self {
                items: Vec::new(),
                summary: None,
                broken_lines: 0,
                file_present: false,
                icons_dir: icons_dir(root),
                icon_names: HashSet::new(),
            };
        }
        let text = fs::read_to_string(data_path(root)).unwrap_or_default();
        let (items, broken_lines) = parse_jsonl(&text);
        let summary = fs::read_to_string(summary_path(root))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok());
        let icon_names = items
            .iter()
            .filter_map(Item::icon_file_name)
            .map(str::to_owned)
            .collect();
        Self {
            items,
            summary,
            broken_lines,
            file_present: true,
            icons_dir: icons_dir(root),
            icon_names,
        }
    }

    pub(crate) fn has_data(&self) -> bool {
        self.file_present
    }

    /// The disk path of an icon, only for a name a loaded item carries and that is really
    /// there. The path is built from our own stored copy of the name, never from `name`.
    pub(crate) fn icon_path(&self, name: &str) -> Option<PathBuf> {
        let name = self.icon_names.get(name)?;
        let path = self.icons_dir.join(name);
        path.is_file().then_some(path)
    }

    /// Whether some loaded item declares this icon name, without touching the disk. For a
    /// check done once per item on every page, such as ordering a list; `icon_path` is still
    /// what decides whether a single icon is actually served.
    pub(crate) fn has_icon_name(&self, name: &str) -> bool {
        self.icon_names.contains(name)
    }

    pub(crate) fn item(&self, id: &str) -> Option<&Item> {
        self.items.iter().find(|item| item.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_line_is_skipped_and_counted() {
        let text = "{\"id\":\"a\"}\nnot json\n{\"id\":\"b\",\"tier\":3}\n\n{\"missing_id\":1}\n";
        let (items, broken) = parse_jsonl(text);
        assert_eq!(items.len(), 2);
        assert_eq!(broken, 2);
        assert_eq!(items[1].tier.as_deref(), Some("3"));
    }

    #[test]
    fn a_tier_can_arrive_as_a_number_or_a_string() {
        let a: Item = serde_json::from_str("{\"id\":\"a\",\"tier\":3}").unwrap();
        let b: Item = serde_json::from_str("{\"id\":\"b\",\"tier\":\"3\"}").unwrap();
        assert_eq!(a.tier.as_deref(), Some("3"));
        assert_eq!(b.tier.as_deref(), Some("3"));
    }

    #[test]
    fn an_icon_name_with_a_path_trick_is_never_safe() {
        for unsafe_name in [
            "../../.env",
            "..\\..\\.env",
            "/etc/passwd",
            "icons/a.png",
            "a.png/../b",
            "noext",
            "",
        ] {
            assert!(!is_safe_icon_name(unsafe_name), "{unsafe_name}");
        }
        assert!(is_safe_icon_name("abc123.png"));
        assert!(is_safe_icon_name("Weapon_Sword.PNG"));
    }

    #[test]
    fn only_a_safe_icon_a_real_item_carries_can_be_found() {
        let mut item: Item = serde_json::from_str("{\"id\":\"a\",\"icon\":\"../x.png\"}").unwrap();
        assert_eq!(item.icon_file_name(), None);
        item.icon = Some("ok.png".to_owned());
        assert_eq!(item.icon_file_name(), Some("ok.png"));
    }

    #[test]
    fn a_word_that_is_the_items_number_matches_it() {
        let item: Item = serde_json::from_str("{\"id\":\"a\",\"number\":17893}").unwrap();
        assert!(item.matches_words(&["17893".to_owned()]));
        assert!(!item.matches_words(&["17894".to_owned()]));
        let no_number: Item = serde_json::from_str("{\"id\":\"b\"}").unwrap();
        assert!(!no_number.matches_words(&["17893".to_owned()]));
    }

    #[test]
    fn loading_a_folder_with_no_catalogue_is_empty_and_not_an_error() {
        let catalog =
            Catalog::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("no-such-folder"));
        assert!(!catalog.has_data());
        assert!(catalog.items.is_empty());
        assert!(catalog.icon_path("anything.png").is_none());
    }
}
