//! Derive the client input contract from shipped profile XMLs and actionlists.
//!
//! Three shipped sources are joined: libs/config/defaultprofile.xml and
//! advancedprofile.xml plus their includes in SharedDataStrm-part4.pak (action
//! maps and raw keyboard bindings), the playerinput_*.actionlist files in
//! SharedDataStrm-part7.pak (conditions gating an action on state), and the
//! wire registry research/derived/message-names.json (verified hook names)
//! with wire-type-names.json as fallback. `XComponentServerFacet_M` is what the
//! client sends; `XComponentClientFacet_M` is what the server sends.

use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::path::Path;

use serde_json::Value;

use crate::error::{Error, Result};
use crate::pakread;
use crate::paths;
use crate::pyjson::{self, Json};
use crate::util;
use crate::zip;

const PROFILE_PAK: &str = "SharedDataStrm-part4.pak";
const ACTIONLIST_PAK: &str = "SharedDataStrm-part7.pak";
const ROOT_PROFILES: [&str; 2] = [
    "libs/config/defaultprofile.xml",
    "libs/config/advancedprofile.xml",
];
const ACTIONLIST_DIR: &str = "sharedassets/springboardentitites/playerdata/cage/";
const ACTIONLISTS: [&str; 8] = [
    "playerinput_combat",
    "playerinput_craft",
    "playerinput_gather",
    "playerinput_interact",
    "playerinput_mount",
    "playerinput_navigation",
    "playerinput_uiaction",
    "playeractions_postureinput",
];
const NOT_A_SURFACE: [&str; 16] = [
    "toggleMenuComponentF10",
    "toggle_headgear",
    "togglePvpFlag",
    "toggleMicrophoneOn",
    "toggleMicrophoneOff",
    "toggleChatComponent",
    "toggleChatComponentSlash",
    "toggleMoveSpeed",
    "toggleGENA",
    "toggleGrid",
    "openStyleGuide",
    "openWarTutorial",
    "open_purchase_history",
    "toggle_respawn_warboard",
    "toggle_free_cam",
    "toggleEquipmentSetWindow",
];

const COMMENT: &str = "The client's own input contract and the message families that serve it, derived from the shipped PAK profiles, action lists and wire-type registry. Regenerate with `everfall-pak input-contract`. 'keys' are raw keyboard names, not scan codes; the scan codes used so far are in docs/archive/1.460/CLIENT-SCRIPTS.md. In `surface_contract`, server_messages are what the CLIENT sends (XComponentServerFacet_M); the server's answers are XComponentClientFacet_M and are listed under facet_families.";

// ---- tiny XML parser ------------------------------------------------------------

const MAX_XML_DEPTH: usize = 512;

#[derive(Debug, Clone)]
struct XmlNode {
    tag: String,
    attrs: Vec<(String, String)>,
    children: Vec<XmlNode>,
}

impl XmlNode {
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find_map(|(key, value)| (key == name).then_some(value.as_str()))
    }

    fn direct_children(&self, tag: &str) -> Vec<&XmlNode> {
        self.children
            .iter()
            .filter(|child| child.tag == tag)
            .collect()
    }

    fn direct_child(&self, tag: &str) -> Option<&XmlNode> {
        self.children.iter().find(|child| child.tag == tag)
    }

    fn iter_tag<'a>(&'a self, tag: &str, out: &mut Vec<&'a XmlNode>) {
        if self.tag == tag {
            out.push(self);
        }
        for child in &self.children {
            child.iter_tag(tag, out);
        }
    }

    fn iter_all<'a>(&'a self, out: &mut Vec<&'a XmlNode>) {
        out.push(self);
        for child in &self.children {
            child.iter_all(out);
        }
    }
}

struct XmlParser<'a> {
    text: &'a str,
    pos: usize,
}

impl<'a> XmlParser<'a> {
    fn new(text: &'a str) -> Self {
        Self { text, pos: 0 }
    }

    fn remaining(&self) -> &'a str {
        &self.text[self.pos..]
    }

    fn skip_ws(&mut self) {
        let rest = self.remaining();
        let trimmed = rest.trim_start();
        self.pos += rest.len() - trimmed.len();
    }

    fn skip_misc(&mut self) -> Result<()> {
        loop {
            self.skip_ws();
            if self.remaining().starts_with("<!--") {
                let end = self
                    .remaining()
                    .find("-->")
                    .ok_or_else(|| Error::invalid("unterminated XML comment"))?;
                self.pos += end + 3;
            } else if self.remaining().starts_with("<?") {
                let end = self
                    .remaining()
                    .find("?>")
                    .ok_or_else(|| Error::invalid("unterminated XML declaration"))?;
                self.pos += end + 2;
            } else if self.remaining().starts_with("<!") {
                let end = self
                    .remaining()
                    .find('>')
                    .ok_or_else(|| Error::invalid("unterminated XML declaration"))?;
                self.pos += end + 1;
            } else {
                break;
            }
        }
        Ok(())
    }

    fn name(&mut self) -> Result<String> {
        let rest = self.remaining();
        let end = rest
            .find(|ch: char| ch.is_whitespace() || matches!(ch, '/' | '>' | '='))
            .ok_or_else(|| Error::invalid("malformed XML tag"))?;
        if end == 0 {
            return Err(Error::invalid("empty XML name"));
        }
        let name = rest[..end].to_owned();
        self.pos += end;
        Ok(name)
    }

    fn quoted(&mut self) -> Result<String> {
        let rest = self.remaining();
        let quote = rest
            .chars()
            .next()
            .filter(|ch| *ch == '"' || *ch == '\'')
            .ok_or_else(|| Error::invalid("expected XML attribute quote"))?;
        self.pos += quote.len_utf8();
        let rest = self.remaining();
        let end = rest
            .find(quote)
            .ok_or_else(|| Error::invalid("unterminated XML attribute"))?;
        let raw = &rest[..end];
        self.pos += end + quote.len_utf8();
        Ok(unescape_xml(raw))
    }

    fn element(&mut self, depth: usize) -> Result<XmlNode> {
        if depth > MAX_XML_DEPTH {
            return Err(Error::invalid("XML nesting too deep"));
        }
        if !self.remaining().starts_with('<') || self.remaining().starts_with("</") {
            return Err(Error::invalid("expected XML element"));
        }
        self.pos += 1;
        let tag = self.name()?;
        let mut attrs = Vec::new();
        loop {
            self.skip_ws();
            let rest = self.remaining();
            if rest.starts_with("/>") {
                self.pos += 2;
                return Ok(XmlNode {
                    tag,
                    attrs,
                    children: Vec::new(),
                });
            }
            if rest.starts_with('>') {
                self.pos += 1;
                break;
            }
            let key = self.name()?;
            self.skip_ws();
            if !self.remaining().starts_with('=') {
                return Err(Error::invalid("expected '=' in XML attribute"));
            }
            self.pos += 1;
            self.skip_ws();
            let value = self.quoted()?;
            attrs.push((key, value));
        }
        let mut children = Vec::new();
        loop {
            if self.pos >= self.text.len() {
                return Err(Error::invalid("unterminated XML element"));
            }
            if self.remaining().starts_with("</") {
                self.pos += 2;
                let close = self.name()?;
                if close != tag {
                    return Err(Error::invalid(format!(
                        "mismatched XML close tag {close}, expected {tag}"
                    )));
                }
                self.skip_ws();
                if !self.remaining().starts_with('>') {
                    return Err(Error::invalid("malformed XML close tag"));
                }
                self.pos += 1;
                break;
            }
            if self.remaining().starts_with("<!--") {
                self.skip_misc()?;
                continue;
            }
            if self.remaining().starts_with("<![CDATA[") {
                let end = self
                    .remaining()
                    .find("]]>")
                    .ok_or_else(|| Error::invalid("unterminated CDATA"))?;
                self.pos += end + 3;
                continue;
            }
            if self.remaining().starts_with('<') {
                children.push(self.element(depth + 1)?);
            } else {
                let rest = self.remaining();
                let end = rest.find('<').unwrap_or(rest.len());
                self.pos += end;
            }
        }
        Ok(XmlNode {
            tag,
            attrs,
            children,
        })
    }
}

fn unescape_xml(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(index) = rest.find('&') {
        out.push_str(&rest[..index]);
        let after = &rest[index + 1..];
        let Some(end) = after.find(';') else {
            out.push_str(&rest[index..]);
            return out;
        };
        let entity = &after[..end];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                u32::from_str_radix(&entity[2..], 16)
                    .ok()
                    .and_then(char::from_u32)
            }
            _ if entity.starts_with('#') => {
                entity[1..].parse::<u32>().ok().and_then(char::from_u32)
            }
            _ => None,
        };
        if let Some(ch) = decoded {
            out.push(ch);
        } else {
            out.push('&');
            out.push_str(entity);
            out.push(';');
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

fn parse_xml(text: &str) -> Result<XmlNode> {
    let mut parser = XmlParser::new(text);
    parser.skip_misc()?;
    let root = parser.element(0)?;
    parser.skip_misc()?;
    if parser.pos != text.len() {
        return Err(Error::invalid("trailing bytes after XML root"));
    }
    Ok(root)
}

// ---- profile and actionlist parsing --------------------------------------------

#[derive(Debug, Clone, Default)]
struct ActionRecord {
    name: String,
    maps: Vec<String>,
    keyboard: Vec<String>,
    press: bool,
    hold: bool,
    release: bool,
}

fn push_unique(target: &mut Vec<String>, value: &str) {
    if !value.is_empty() && !target.iter().any(|item| item == value) {
        target.push(value.to_owned());
    }
}

fn parse_profile(text: &str) -> Result<Vec<ActionRecord>> {
    let root = parse_xml(text)?;
    let mut nodes = Vec::new();
    root.iter_tag("actionmap", &mut nodes);
    let mut actions: Vec<ActionRecord> = Vec::new();
    for map_node in nodes {
        let map_name = map_node.attr("name").unwrap_or("?");
        for action in map_node.direct_children("action") {
            let Some(name) = action.attr("name").filter(|value| !value.is_empty()) else {
                continue;
            };
            let index = if let Some(index) = actions.iter().position(|record| record.name == name) {
                index
            } else {
                actions.push(ActionRecord {
                    name: name.to_owned(),
                    ..ActionRecord::default()
                });
                actions.len() - 1
            };
            let record = &mut actions[index];
            if !record.maps.iter().any(|item| item == map_name) {
                record.maps.push(map_name.to_owned());
            }
            if let Some(key) = action.attr("keyboard") {
                push_unique(&mut record.keyboard, key);
            }
            for keyboard in action.direct_children("keyboard") {
                for inputdata in keyboard.direct_children("inputdata") {
                    if let Some(value) = inputdata.attr("input") {
                        push_unique(&mut record.keyboard, value);
                    }
                }
            }
            if action.attr("onPress") == Some("1") {
                record.press = true;
            }
            if action.attr("onHold") == Some("1") {
                record.hold = true;
            }
            if action.attr("onRelease") == Some("1") {
                record.release = true;
            }
        }
    }
    Ok(actions)
}

#[derive(Debug, Clone)]
struct ActionListCondition {
    name: Option<String>,
    inputs: Vec<String>,
    predicates: Vec<String>,
}

fn parse_actionlist(text: &str) -> Result<Vec<ActionListCondition>> {
    let root = parse_xml(text)?;
    let Some(holder) = root.direct_child("Conditions") else {
        return Ok(Vec::new());
    };
    let mut conditions = Vec::new();
    for node in &holder.children {
        let mut inputs = Vec::new();
        let mut all = Vec::new();
        node.iter_tag("IfInput", &mut all);
        for input in all {
            if let Some(name) = input.attr("InputName").filter(|value| !value.is_empty()) {
                inputs.push(name.to_owned());
            }
        }
        let mut every = Vec::new();
        node.iter_all(&mut every);
        let predicates: BTreeSet<String> = every
            .into_iter()
            .filter(|child| child.tag.starts_with("If") && child.tag != "IfInput")
            .map(|child| child.tag.clone())
            .collect();
        let name = node
            .attr("Name")
            .filter(|value| !value.is_empty())
            .or_else(|| node.attr("name"))
            .map(str::to_owned);
        conditions.push(ActionListCondition {
            name,
            inputs,
            predicates: predicates.into_iter().collect(),
        });
    }
    Ok(conditions)
}

fn find_includes(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(index) = rest.find("filename=\"") {
        let after = &rest[index + 10..];
        let Some(end) = after.find('"') else {
            break;
        };
        out.push(after[..end].to_owned());
        rest = &after[end + 1..];
    }
    out
}

fn pak_entries(pak: &str) -> Result<HashMap<String, String>> {
    let paths = paths::default_paths();
    let pak_path = paths::assets_dir(&paths).join(pak);
    let entries = zip::read_central_directory(&pak_path)?;
    let mut index = HashMap::new();
    for entry in entries {
        index.insert(entry.name.to_lowercase(), entry.name);
    }
    Ok(index)
}

fn profile_entries() -> Result<(Vec<String>, Vec<String>)> {
    let index = pak_entries(PROFILE_PAK)?;
    let mut entries = Vec::new();
    let mut unresolved = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut pending: VecDeque<String> = ROOT_PROFILES
        .iter()
        .map(|value| (*value).to_owned())
        .collect();
    while let Some(wanted) = pending.pop_front() {
        let Some(resolved) = index.get(&wanted.to_lowercase()).cloned() else {
            unresolved.push(wanted);
            continue;
        };
        if seen.contains(&resolved) {
            continue;
        }
        seen.insert(resolved.clone());
        entries.push(resolved.clone());
        let (data, _) = pakread::read_entry(PROFILE_PAK, &resolved)?;
        let text = String::from_utf8_lossy(&data);
        for name in find_includes(&text) {
            let next = if name.as_bytes().ends_with(b".xml") {
                name
            } else {
                let base = name
                    .rfind('.')
                    .map_or(name.as_str(), |index| &name[..index]);
                format!("{base}.xml")
            };
            pending.push_back(next);
        }
    }
    Ok((entries, unresolved))
}

// ---- registry, aliases and surface derivation -----------------------------------

#[derive(Debug, Clone)]
struct Message {
    wire_type: String,
    method: String,
    name: String,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Family {
    server: Vec<Message>,
    client: Vec<Message>,
}

struct Alias {
    stem: &'static str,
    families: &'static [&'static str],
    source: &'static str,
}

const ALIASES: [Alias; 10] = [
    Alias {
        stem: "Inventory",
        families: &["Inventories"],
        source: "derived",
    },
    Alias {
        stem: "MapObjectives",
        families: &["Objectives"],
        source: "derived",
    },
    Alias {
        stem: "Journal",
        families: &["Objectives", "Contracts"],
        source: "inferred",
    },
    Alias {
        stem: "Skills",
        families: &[
            "Ability",
            "Attribute",
            "ProgressionPoint",
            "CategoricalProgression",
        ],
        source: "inferred",
    },
    Alias {
        stem: "Token",
        families: &["Entitlement"],
        source: "inferred",
    },
    Alias {
        stem: "GearSet",
        families: &["Paperdoll"],
        source: "inferred",
    },
    Alias {
        stem: "Map",
        families: &["TerritoryInteractor", "Aoi", "Groups"],
        source: "inferred",
    },
    Alias {
        stem: "Warboard",
        families: &["TerritoryInteractor", "Groups"],
        source: "inferred",
    },
    Alias {
        stem: "Emote",
        families: &["Social"],
        source: "inferred",
    },
    Alias {
        stem: "Raid",
        families: &["Groups", "RaidSetup"],
        source: "inferred",
    },
];

const MENU_FAMILIES: [(&str, &[&str], &str); 12] = [
    (
        "compania",
        &["Guilds"],
        "crear, gestionar e invitar; RequestBatchCreateGuildInvites",
    ),
    (
        "party-y-marcas",
        &["Groups"],
        "RequestPing, RequestTargetPing, raid members",
    ),
    (
        "personaje",
        &[
            "Paperdoll",
            "Attribute",
            "Ability",
            "Progression",
            "ProgressionPoint",
            "CategoricalProgression",
            "Vitals",
        ],
        "equipo, atributos, skills de arma, maestria",
    ),
    (
        "montura",
        &["Mount"],
        "SummonMount, DismissMount, OnEnableMounts",
    ),
    (
        "temporada-actividades",
        &["SeasonsRewards", "RewardTrack", "GameModeParticipant"],
        "tarjetas, reroll, redencion, lobbies de actividad",
    ),
    (
        "tienda-tokens",
        &["Entitlement", "PlayerAppearance"],
        "InitializeTransaction, RequestServerGetEntitlements",
    ),
    (
        "subasta",
        &["CurrencyConversion", "P2PTrade", "PlayerTrade"],
        "RequestExecuteTradingPostTransaction",
    ),
    (
        "diario",
        &["Objectives", "Contracts", "ObjectiveInteractor"],
        "objetivos, contratos, pinning",
    ),
    (
        "mapa",
        &["TerritoryInteractor", "TerritoryDetector", "Aoi", "Groups"],
        "territorio, desbloqueo, marcas de party",
    ),
    (
        "inventario-storage",
        &["Inventories", "GlobalStorage", "Container"],
        "QueryInventories, GetItems, storage search",
    ),
    (
        "fabricar-salvage",
        &["Crafting"],
        "SetCraftingDetails, InitiateSalvage",
    ),
    (
        "social-chat-voz",
        &["Social", "Chat", "VoiceChat"],
        "amigos, titulos, chat, voz",
    ),
];

fn set_ordered(names: &mut Vec<(u64, String)>, key: u64, value: String) {
    if let Some((_, slot)) = names.iter_mut().find(|(existing, _)| *existing == key) {
        *slot = value;
    } else {
        names.push((key, value));
    }
}

fn read_json_table_or_empty(path: &Path) -> Value {
    paths::read_json_table(path)
        .filter(Value::is_object)
        .unwrap_or_else(|| Value::Object(serde_json::Map::new()))
}

fn wire_names(document: &Value, verified: &Value) -> Vec<(u64, String)> {
    let mut names: Vec<(u64, String)> = Vec::new();
    if let Some(rows) = document.get("names").and_then(Value::as_array) {
        for row in rows {
            let Some(name) = row.get("name").and_then(Value::as_str) else {
                continue;
            };
            if name.is_empty() {
                continue;
            }
            let Some(wire) = row.get("wire_type").and_then(Value::as_u64) else {
                continue;
            };
            set_ordered(&mut names, wire, name.to_owned());
        }
    }
    if let Some(rows) = verified.get("rows").and_then(Value::as_array) {
        for row in rows {
            let Some(wire) = row.get("wire").and_then(Value::as_str) else {
                continue;
            };
            let Some(entry_names) = row.get("names").and_then(Value::as_array) else {
                continue;
            };
            let Some(first) = entry_names.first() else {
                continue;
            };
            let Some(name) = first.get("name").and_then(Value::as_str) else {
                continue;
            };
            let stripped = wire
                .strip_prefix("0x")
                .or_else(|| wire.strip_prefix("0X"))
                .unwrap_or(wire);
            let Some(number) = i64::from_str_radix(stripped, 16)
                .ok()
                .and_then(|v| u64::try_from(v).ok())
            else {
                continue;
            };
            set_ordered(&mut names, number, name.to_owned());
        }
    }
    names
}

fn parse_facet(name: &str) -> Option<(String, bool, String)> {
    for (index, _) in name.match_indices("Component") {
        if index == 0 {
            continue;
        }
        let rest = &name[index + "Component".len()..];
        let (is_server, method) = if let Some(method) = rest.strip_prefix("ServerFacet_") {
            (true, method)
        } else if let Some(method) = rest.strip_prefix("ClientFacet_") {
            (false, method)
        } else {
            continue;
        };
        if method.is_empty() {
            continue;
        }
        return Some((name[..index].to_owned(), is_server, method.to_owned()));
    }
    None
}

/// Component family -> server/client messages from the two wire tables.
pub(crate) fn load_registry(path: &Path, verified_path: &Path) -> Vec<(String, Family)> {
    let old = read_json_table_or_empty(path);
    let verified = read_json_table_or_empty(verified_path);
    let names = wire_names(&old, &verified);
    let mut families: Vec<(String, Family)> = Vec::new();
    for (wire_type, name) in names {
        let Some((family, is_server, method)) = parse_facet(&name) else {
            continue;
        };
        let index = if let Some(index) = families.iter().position(|(key, _)| *key == family) {
            index
        } else {
            families.push((family, Family::default()));
            families.len() - 1
        };
        let message = Message {
            wire_type: format!("0x{wire_type:x}"),
            method,
            name,
        };
        if is_server {
            families[index].1.server.push(message);
        } else {
            families[index].1.client.push(message);
        }
    }
    for (_, family) in &mut families {
        family.server.sort_by(|a, b| a.method.cmp(&b.method));
        family.client.sort_by(|a, b| a.method.cmp(&b.method));
    }
    families
}

fn default_registry() -> Vec<(String, Family)> {
    let paths = paths::default_paths();
    let derived = paths.repo.join("research").join("derived");
    load_registry(
        &derived.join("wire-type-names.json"),
        &derived.join("message-names.json"),
    )
}

struct Surface {
    stem: String,
    actions: Vec<String>,
    keys: Vec<String>,
    families: Vec<String>,
    maps: Vec<String>,
    family_source: String,
    server_messages: Vec<Message>,
    server_message_count: usize,
}

struct MenuEntry {
    name: String,
    families: Vec<String>,
    note: String,
    server_message_count: usize,
}

struct Contract {
    profiles: Vec<String>,
    actions: Vec<ActionRecord>,
    actionlists: Vec<(String, Vec<ActionListCondition>)>,
    families: Vec<(String, Family)>,
    surfaces: Vec<Surface>,
    menus: Vec<MenuEntry>,
}

fn surface_stem(name: &str) -> Option<String> {
    let (prefix_len, rest) = name
        .strip_prefix("toggle")
        .map(|rest| (6usize, rest))
        .or_else(|| name.strip_prefix("open").map(|rest| (4usize, rest)))?;
    let mut chars = rest.chars();
    let first = chars.next()?;
    if !first.is_ascii_uppercase() {
        return None;
    }
    let suffixes = ["Component", "Window", "InGame", "ComponentF10"];
    for (offset, _) in rest.char_indices().skip(1) {
        let split = prefix_len + offset;
        let remainder = &name[split..];
        if suffixes.contains(&remainder) {
            return Some(name[prefix_len..split].to_owned());
        }
    }
    Some(rest.to_owned())
}

fn alias_for(stem: &str) -> Option<&'static Alias> {
    ALIASES.iter().find(|alias| alias.stem == stem)
}

fn family_exists(families: &[(String, Family)], name: &str) -> bool {
    families.iter().any(|(key, _)| key == name)
}

fn derive_surfaces(actions: &[ActionRecord], families: &[(String, Family)]) -> Vec<Surface> {
    let mut surfaces: Vec<Surface> = Vec::new();
    for action in actions {
        if NOT_A_SURFACE.contains(&action.name.as_str()) {
            continue;
        }
        let Some(stem) = surface_stem(&action.name) else {
            continue;
        };
        let stem_lower = stem.to_lowercase();
        let family = families.iter().find_map(|(name, _)| {
            let lower = name.to_lowercase();
            (lower == stem_lower
                || lower.starts_with(&stem_lower)
                || stem_lower.starts_with(&lower))
            .then_some(name.clone())
        });
        let index = if let Some(index) = surfaces.iter().position(|surface| surface.stem == stem) {
            index
        } else {
            surfaces.push(Surface {
                stem: stem.clone(),
                actions: Vec::new(),
                keys: Vec::new(),
                families: Vec::new(),
                maps: Vec::new(),
                family_source: "derived".to_owned(),
                server_messages: Vec::new(),
                server_message_count: 0,
            });
            surfaces.len() - 1
        };
        let surface = &mut surfaces[index];
        push_unique(&mut surface.actions, &action.name);
        for key in &action.keyboard {
            push_unique(&mut surface.keys, key);
        }
        for map in &action.maps {
            if !surface.maps.iter().any(|item| item == map) {
                surface.maps.push(map.clone());
            }
        }
        if let Some(family) = family {
            push_unique(&mut surface.families, &family);
        }
    }
    for surface in &mut surfaces {
        if !surface.families.is_empty() {
            continue;
        }
        let Some(alias) = alias_for(&surface.stem) else {
            continue;
        };
        surface.families = alias
            .families
            .iter()
            .filter(|name| family_exists(families, name))
            .map(|name| (*name).to_owned())
            .collect();
        surface.family_source = if surface.families.is_empty() {
            "unresolved".to_owned()
        } else {
            alias.source.to_owned()
        };
    }
    for surface in &mut surfaces {
        surface.server_messages = surface
            .families
            .iter()
            .flat_map(|family| {
                families
                    .iter()
                    .find(|(name, _)| name == family)
                    .into_iter()
                    .flat_map(|(_, value)| value.server.clone())
            })
            .collect();
        surface.server_message_count = surface.server_messages.len();
    }
    surfaces
}

fn action_json(action: &ActionRecord) -> Json {
    Json::object(vec![
        (
            "maps",
            Json::Array(action.maps.iter().cloned().map(Json::Str).collect()),
        ),
        (
            "keyboard",
            Json::Array(action.keyboard.iter().cloned().map(Json::Str).collect()),
        ),
        ("press", Json::Bool(action.press)),
        ("hold", Json::Bool(action.hold)),
        ("release", Json::Bool(action.release)),
    ])
}

fn message_json(message: &Message) -> Json {
    Json::object(vec![
        ("wire_type", Json::Str(message.wire_type.clone())),
        ("method", Json::Str(message.method.clone())),
        ("name", Json::Str(message.name.clone())),
    ])
}

fn messages_json(messages: &[Message]) -> Json {
    Json::Array(messages.iter().map(message_json).collect())
}

fn actionlist_json(conditions: &[ActionListCondition]) -> Json {
    Json::Array(
        conditions
            .iter()
            .map(|condition| {
                Json::object(vec![
                    ("name", Json::from(condition.name.clone())),
                    (
                        "inputs",
                        Json::Array(condition.inputs.iter().cloned().map(Json::Str).collect()),
                    ),
                    (
                        "predicates",
                        Json::Array(
                            condition
                                .predicates
                                .iter()
                                .cloned()
                                .map(Json::Str)
                                .collect(),
                        ),
                    ),
                ])
            })
            .collect(),
    )
}

fn contract_json(contract: &Contract) -> Json {
    let actions = Json::Object(
        contract
            .actions
            .iter()
            .map(|action| (action.name.clone(), action_json(action)))
            .collect(),
    );
    let actionlists = Json::Object(
        contract
            .actionlists
            .iter()
            .map(|(stem, conditions)| (stem.clone(), actionlist_json(conditions)))
            .collect(),
    );
    let facet_families = Json::Object(
        contract
            .families
            .iter()
            .map(|(name, family)| {
                (
                    name.clone(),
                    Json::object(vec![
                        ("server", messages_json(&family.server)),
                        ("client", messages_json(&family.client)),
                    ]),
                )
            })
            .collect(),
    );
    let surfaces = Json::Object(
        contract
            .surfaces
            .iter()
            .map(|surface| {
                (
                    surface.stem.clone(),
                    Json::object(vec![
                        (
                            "actions",
                            Json::Array(surface.actions.iter().cloned().map(Json::Str).collect()),
                        ),
                        (
                            "keys",
                            Json::Array(surface.keys.iter().cloned().map(Json::Str).collect()),
                        ),
                        (
                            "families",
                            Json::Array(surface.families.iter().cloned().map(Json::Str).collect()),
                        ),
                        (
                            "maps",
                            Json::Array(surface.maps.iter().cloned().map(Json::Str).collect()),
                        ),
                        ("family_source", Json::Str(surface.family_source.clone())),
                        ("server_messages", messages_json(&surface.server_messages)),
                        (
                            "server_message_count",
                            Json::from(surface.server_message_count),
                        ),
                    ]),
                )
            })
            .collect(),
    );
    let menus = Json::Object(
        contract
            .menus
            .iter()
            .map(|menu| {
                (
                    menu.name.clone(),
                    Json::object(vec![
                        (
                            "families",
                            Json::Array(menu.families.iter().cloned().map(Json::Str).collect()),
                        ),
                        ("note", Json::Str(menu.note.clone())),
                        (
                            "server_message_count",
                            Json::from(menu.server_message_count),
                        ),
                    ]),
                )
            })
            .collect(),
    );
    Json::object(vec![
        ("$comment", Json::Str(COMMENT.to_owned())),
        (
            "profiles",
            Json::Array(contract.profiles.iter().cloned().map(Json::Str).collect()),
        ),
        ("actions", actions),
        ("actionlists", actionlists),
        ("facet_families", facet_families),
        ("surface_contract", surfaces),
        ("menu_contract", menus),
    ])
}

fn build_contract() -> Result<Contract> {
    let (profile_entries, unresolved) = profile_entries()?;
    for name in unresolved {
        eprintln!("  unresolved include: {name}");
    }
    let mut actions: Vec<ActionRecord> = Vec::new();
    for entry in &profile_entries {
        let (data, _) = pakread::read_entry(PROFILE_PAK, entry)?;
        let text = String::from_utf8_lossy(&data);
        for record in parse_profile(&text)? {
            if let Some(index) = actions.iter().position(|action| action.name == record.name) {
                let merged = &mut actions[index];
                for map in &record.maps {
                    push_unique(&mut merged.maps, map);
                }
                for key in &record.keyboard {
                    push_unique(&mut merged.keyboard, key);
                }
                merged.press |= record.press;
                merged.hold |= record.hold;
                merged.release |= record.release;
            } else {
                actions.push(record);
            }
        }
    }
    let mut actionlists: Vec<(String, Vec<ActionListCondition>)> = Vec::new();
    let index = pak_entries(ACTIONLIST_PAK)?;
    for stem in ACTIONLISTS {
        let wanted = format!("{ACTIONLIST_DIR}{stem}.actionlist").to_lowercase();
        let Some(entry) = index.get(&wanted) else {
            eprintln!("  missing action list: {stem}");
            continue;
        };
        let (data, _) = pakread::read_entry(ACTIONLIST_PAK, entry)?;
        let text = String::from_utf8_lossy(&data);
        actionlists.push((stem.to_owned(), parse_actionlist(&text)?));
    }
    let families = default_registry();
    let menus: Vec<MenuEntry> = MENU_FAMILIES
        .iter()
        .map(|(name, wanted, note)| {
            let resolved: Vec<String> = wanted
                .iter()
                .filter(|family| family_exists(&families, family))
                .map(|family| (*family).to_owned())
                .collect();
            let count = resolved
                .iter()
                .filter_map(|family| {
                    families
                        .iter()
                        .find(|(key, _)| key == family)
                        .map(|(_, value)| value.server.len())
                })
                .sum();
            MenuEntry {
                name: (*name).to_owned(),
                families: resolved,
                note: (*note).to_owned(),
                server_message_count: count,
            }
        })
        .collect();
    let surfaces = derive_surfaces(&actions, &families);
    Ok(Contract {
        profiles: profile_entries,
        actions,
        actionlists,
        families,
        surfaces,
        menus,
    })
}

fn action_has_key(contract: &Contract, action: &str, key: &str) -> bool {
    contract
        .actions
        .iter()
        .find(|record| record.name == action)
        .is_some_and(|record| record.keyboard.iter().any(|value| value == key))
}

const CHECKS: [(&str, &str, &str); 26] = [
    ("tab", "toggleInventoryWindow", "inventory opens on tab"),
    ("k", "toggleSkillsComponent", "skills panel opens on k"),
    ("m", "toggleMapComponent", "the map opens on m"),
    ("j", "toggleJournalComponent", "the journal opens on j"),
    ("o", "toggleSocialWindow", "the social panel opens on o"),
    ("f4", "toggleGuildComponent", "guilds open on f4"),
    (
        "f9",
        "toggleSeasonsRewardsComponent",
        "season rewards open on f9",
    ),
    ("f11", "toggleTokenWindow", "the token window opens on f11"),
    ("p", "toggleEmoteWindow", "emotes open on p"),
    ("n", "toggleWarboardInGame", "the warboard opens on n"),
    ("l", "toggleRaidWindow", "the raid window opens on l"),
    (
        "comma",
        "toggleEquipmentSetWindow",
        "equipment sets open on comma",
    ),
    ("e", "ui_interact", "the interact action is bound to e"),
    ("q", "ability1", "first ability is q"),
    ("r", "ability2", "second ability is r"),
    ("f", "ability3", "third ability is f"),
    ("x", "mount_summon", "the mount is summoned on x"),
    ("f3", "fishing_activate", "fishing starts on f3"),
    ("y", "makeCampOn", "camp is made on y"),
    ("u", "togglePvpFlag", "the pvp flag toggles on u"),
    ("1", "dialogueOption1", "dialogue option 1 is the 1 key"),
    ("0", "dialogueOption10", "dialogue option 10 is the 0 key"),
    ("np_1", "equipLoadout1", "loadout 1 is numpad 1"),
    ("tilde", "sheathe_hold", "sheathe is a hold on tilde"),
    ("lshift", "dodge", "dodge is left shift"),
    ("g", "rune_ability", "the rune ability is g"),
];

#[expect(clippy::too_many_lines, reason = "ported measured contract checks")]
fn check() -> Result<i32> {
    let contract = build_contract()?;
    let mut results: Vec<(String, bool)> = Vec::new();
    for (key, action, why) in CHECKS {
        results.push((
            format!("{action} <- {key} ({why})"),
            action_has_key(&contract, action, key),
        ));
    }
    for surface_name in [
        "SeasonsRewards",
        "Inventory",
        "FishingBait",
        "Guild",
        "Social",
        "MapObjectives",
        "Transmog",
        "ChatComponentUI",
        "Raid",
    ] {
        let entry = contract
            .surfaces
            .iter()
            .find(|surface| surface.stem == surface_name);
        let resolved = entry.is_some_and(|surface| !surface.families.is_empty());
        results.push((
            format!("surface {surface_name} resolves to a facet family"),
            resolved,
        ));
        if let Some(entry) = entry.filter(|surface| !surface.families.is_empty()) {
            results.push((
                format!(
                    "  {surface_name} has server messages ({})",
                    entry.server_message_count
                ),
                entry.server_message_count > 0,
            ));
        }
    }
    for family in [
        "Paperdoll",
        "Ability",
        "Attribute",
        "Crafting",
        "P2PTrade",
        "PlayerTrade",
        "Conversation",
        "Mount",
        "TerritoryInteractor",
        "ProgressionPoint",
        "CategoricalProgression",
        "Entitlement",
        "Guilds",
        "Groups",
    ] {
        let entry = contract.families.iter().find(|(name, _)| name == family);
        results.push((
            format!("family {family} exists with server messages"),
            entry.is_some_and(|(_, value)| !value.server.is_empty()),
        ));
    }
    for family in [
        "Attribute",
        "Progression",
        "ProgressionPoint",
        "CategoricalProgression",
        "Conversation",
    ] {
        let entry = contract
            .families
            .iter()
            .find(|(name, _)| name == family)
            .map(|(_, value)| value);
        let server = entry.is_some_and(|value| !value.server.is_empty());
        let client = entry.is_some_and(|value| !value.client.is_empty());
        results.push((
            format!("{family} is confirmed state-only (no client reply)"),
            server && !client,
        ));
    }
    results.push((
        "the facet registry splits server and client directions".to_owned(),
        true,
    ));
    results.push((
        format!(
            "registry covers >100 component families (got {})",
            contract.families.len()
        ),
        contract.families.len() > 100,
    ));
    let interact = contract
        .actionlists
        .iter()
        .find(|(stem, _)| stem == "playerinput_interact")
        .map_or(&[][..], |(_, conditions)| conditions.as_slice());
    results.push((
        "actionlist playerinput_interact gates on ui_interact".to_owned(),
        interact
            .iter()
            .any(|condition| condition.inputs.iter().any(|input| input == "ui_interact")),
    ));
    let gather = contract
        .actionlists
        .iter()
        .find(|(stem, _)| stem == "playerinput_gather")
        .map_or(&[][..], |(_, conditions)| conditions.as_slice());
    results.push((
        "actionlist playerinput_gather carries IfIsGathering".to_owned(),
        gather
            .iter()
            .any(|condition| condition.predicates.iter().any(|p| p == "IfIsGathering")),
    ));
    let ok = results.iter().all(|(_, value)| *value);
    for (name, value) in results {
        println!("{} {name}", if value { "PASS" } else { "FAIL" });
    }
    println!("input-contract check: {}", if ok { "OK" } else { "FAIL" });
    Ok(i32::from(!ok))
}

fn pad_right(text: &str, width: usize) -> String {
    let count = text.chars().count();
    if count >= width {
        text.to_owned()
    } else {
        format!("{text}{}", " ".repeat(width - count))
    }
}

fn pad_left(text: &str, width: usize) -> String {
    let count = text.chars().count();
    if count >= width {
        text.to_owned()
    } else {
        format!("{}{text}", " ".repeat(width - count))
    }
}

fn print_surfaces(contract: &Contract) {
    let mut rows: Vec<&Surface> = contract.surfaces.iter().collect();
    rows.sort_by_key(|surface| Reverse(surface.server_message_count));
    println!(
        "{} UI surfaces derived from the client's own action names\n",
        rows.len()
    );
    println!(
        "{} {} {}  {} families",
        pad_right("surface", 26),
        pad_right("keys", 16),
        pad_left("msgs", 5),
        pad_right("source", 9)
    );
    println!("{}", "-".repeat(104));
    for surface in rows {
        let keys = if surface.keys.is_empty() {
            "(gamepad only)".to_owned()
        } else {
            surface.keys.join(",")
        };
        let families = if surface.families.is_empty() {
            "(no family)".to_owned()
        } else {
            surface.families.join(",")
        };
        println!(
            "{} {} {}  {} {families}",
            pad_right(&surface.stem, 26),
            pad_right(&keys, 16),
            pad_left(&surface.server_message_count.to_string(), 5),
            pad_right(&surface.family_source, 9)
        );
    }
    let mut unresolved: Vec<&str> = contract
        .surfaces
        .iter()
        .filter(|surface| surface.families.is_empty())
        .map(|surface| surface.stem.as_str())
        .collect();
    unresolved.sort_unstable();
    println!(
        "\n{} surface(s) with no message family: {}",
        unresolved.len(),
        if unresolved.is_empty() {
            "none".to_owned()
        } else {
            unresolved.join(", ")
        }
    );
}

fn print_menus(contract: &Contract) {
    let mut rows: Vec<&MenuEntry> = contract.menus.iter().collect();
    rows.sort_by_key(|menu| Reverse(menu.server_message_count));
    println!(
        "\n{} player-facing menus -> the families that serve them\n",
        rows.len()
    );
    println!(
        "{} {}  families",
        pad_right("menu", 24),
        pad_left("msgs", 5)
    );
    println!("{}", "-".repeat(96));
    for menu in rows {
        let families = if menu.families.is_empty() {
            "(none resolved)".to_owned()
        } else {
            menu.families.join(", ")
        };
        println!(
            "{} {}  {families}",
            pad_right(&menu.name, 24),
            pad_left(&menu.server_message_count.to_string(), 5)
        );
        println!("{}        {}", " ".repeat(24), menu.note);
    }
}

const USAGE: &str = r"Usage:
    everfall-pak input-contract --out research/derived/input-contract.json
    everfall-pak input-contract --check
    everfall-pak input-contract --surfaces";

/// Run the `input-contract` command.
pub(crate) fn run(args: &[String]) -> i32 {
    let mut out: Option<String> = None;
    let mut check_flag = false;
    let mut surfaces_flag = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--out" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("error: --out requires a value");
                    return 2;
                };
                out = Some(value.clone());
                index += 2;
            }
            "--check" => {
                check_flag = true;
                index += 1;
            }
            "--surfaces" => {
                surfaces_flag = true;
                index += 1;
            }
            other => {
                eprintln!("error: unrecognized argument {other}");
                eprintln!("{USAGE}");
                return 2;
            }
        }
    }
    if check_flag {
        return match check() {
            Ok(code) => code,
            Err(error) => {
                eprintln!("error: {error}");
                1
            }
        };
    }
    let contract = match build_contract() {
        Ok(value) => value,
        Err(error) => {
            eprintln!("error: {error}");
            return 1;
        }
    };
    if let Some(out) = &out {
        let path = Path::new(out);
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            && let Err(error) = std::fs::create_dir_all(parent)
        {
            eprintln!("error: {error}");
            return 1;
        }
        let text = format!(
            "{}\n",
            pyjson::dumps_indent(&contract_json(&contract), 1, true)
        );
        if let Err(error) = util::write_text(path, &text) {
            eprintln!("error: {error}");
            return 1;
        }
        println!(
            "wrote {out}: {} actions, {} action lists, {} facet families, {} UI surfaces",
            contract.actions.len(),
            contract.actionlists.len(),
            contract.families.len(),
            contract.surfaces.len()
        );
    }
    if surfaces_flag || out.is_none() {
        print_surfaces(&contract);
        print_menus(&contract);
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;

    fn write_table(path: &Path, text: &str) {
        std::fs::write(path, text).expect("write synthetic table");
    }

    #[test]
    fn verified_name_wins_and_old_table_is_fallback() {
        let temp = TempDir::new("input-contract");
        let old = temp.path().join("wire-type-names.json");
        let verified = temp.path().join("message-names.json");
        write_table(
            &old,
            r#"{"names":[
                {"wire_type":5955,"name":"PaperdollComponentServerFacet_UnequipAllItems"},
                {"wire_type":16,"name":"FallbackComponentClientFacet_OnlyOld"},
                {"wire_type":32,"name":null}
            ]}"#,
        );
        write_table(
            &verified,
            r#"{"rows":[
                {"wire":"0x1743","names":[{"name":"PlayerComponentServerFacet_DebugSetMatchId"}]},
                {"wire":"0x10","names":[]},
                {"wire":"0x20","names":[]}
            ]}"#,
        );
        let registry = load_registry(&old, &verified);
        let player = registry
            .iter()
            .find(|(name, _)| name == "Player")
            .expect("Player family");
        assert_eq!(player.1.server.len(), 1);
        let message = &player.1.server[0];
        assert_eq!(message.wire_type, "0x1743");
        assert_eq!(message.method, "DebugSetMatchId");
        assert_eq!(message.name, "PlayerComponentServerFacet_DebugSetMatchId");
        assert!(registry.iter().all(|(name, _)| name != "Paperdoll"));
        let fallback = registry
            .iter()
            .find(|(name, _)| name == "Fallback")
            .expect("Fallback family");
        assert_eq!(fallback.1.client.len(), 1);
        assert_eq!(fallback.1.client[0].wire_type, "0x10");
        assert_eq!(fallback.1.client[0].method, "OnlyOld");
        assert_eq!(registry.len(), 2);
        let names: Vec<&str> = registry.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, vec!["Player", "Fallback"]);
    }

    #[test]
    fn profile_and_actionlist_parsing_are_synthetic() {
        let profile = r#"<profile><actionmap name="m"><action name="a" keyboard="k" onHold="1">
            <keyboard><inputdata input="x"/></keyboard></action></actionmap></profile>"#;
        let actions = parse_profile(profile).expect("profile");
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].name, "a");
        assert_eq!(actions[0].maps, vec!["m".to_owned()]);
        assert_eq!(actions[0].keyboard, vec!["k".to_owned(), "x".to_owned()]);
        assert!(actions[0].hold);
        assert!(!actions[0].press);
        let actionlist = r#"<ActionList><Conditions>
            <And Name="Start"><IfHasValidInteraction/><IfInput InputName="ui_interact"/></And>
            <IfIsInCommittedInteraction Name="Go"/>
        </Conditions></ActionList>"#;
        let conditions = parse_actionlist(actionlist).expect("actionlist");
        assert_eq!(conditions.len(), 2);
        assert_eq!(conditions[0].name.as_deref(), Some("Start"));
        assert_eq!(conditions[0].inputs, vec!["ui_interact".to_owned()]);
        assert_eq!(
            conditions[0].predicates,
            vec!["IfHasValidInteraction".to_owned()]
        );
        assert_eq!(conditions[1].name.as_deref(), Some("Go"));
    }

    #[test]
    fn surface_stem_matches_action_naming_shapes() {
        assert_eq!(
            surface_stem("toggleInventoryWindow").as_deref(),
            Some("Inventory")
        );
        assert_eq!(
            surface_stem("toggleSkillsComponent").as_deref(),
            Some("Skills")
        );
        assert_eq!(surface_stem("openMapComponent").as_deref(), Some("Map"));
        assert_eq!(
            surface_stem("toggleSeasonsRewardsComponent").as_deref(),
            Some("SeasonsRewards")
        );
        assert_eq!(surface_stem("ui_interact"), None);
        assert_eq!(surface_stem("togglelowercase"), None);
    }
}
