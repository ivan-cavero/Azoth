//! Per-weapon animation sequence numbers for the server's Animator, resolved from
//! the client's own `.adb` Mannequin fragment tables and, when present, a live
//! dump of the client's sequence-number table.
//!
//! `FragmentID` (e.g. `Idle`, `Nav_Stop`) plus a `Tags` attribute (e.g.
//! `1H_Melee+Axe+Exhausted`) name one Mannequin clip variant; the number the wire
//! carries for it is the index of `crc32(lowercase(fragment_id + "_" + tags))` (or
//! just `fragment_id` when `Tags` is empty) inside the client's own sequence table.
//! See `research/findings/2026-12-25-slayer-sequence-id-is-a-table-index.md` for the
//! formula and `research/findings/2026-12-25-weapon-mannequin-fragments-and-tags.md`
//! for the cell vocabulary this mirrors ([`crate::animation::sequences::Cell`] on the
//! server side).
//!
//! The client picks the most specific Fragment whose required tags are all present
//! for the current weapon and motion (longest tag list wins); this resolver does the
//! same, with a weapon's `From_<tag>` candidates added for `Sheathe_UpperBody` and
//! `Unsheathe_UpperBody`'s own irregular tag scheme. It is not exact: see
//! [`self_test`]'s report for the cells it cannot reproduce, and why.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::crc32;
use crate::error::Result;
use crate::pakread;
use crate::paths;
use crate::zip;

/// Where the 30 `player*.adb` files and the three tag/action XMLs live.
const ADB_PLAYER_DIR: &str = "animations/mannequin/adb/player/";
/// Where the six weapon-class attach `.adb` files live (no `player/` subfolder).
const ADB_ATTACH_DIR: &str = "animations/mannequin/adb/";

const USAGE: &str = r"Write the server's per-weapon animation sequence table.

Usage:
    everfall-pak weapon-anims [OUT]
        write .azoth/animations/server-sequences.tsv from the installed client's
        .adb files, filling numbers from .azoth/animations/client-sequences.json
        when that live dump is present. OUT may name another output directory.";

/// One weapon kind the server animates: its `server-sequences.tsv` word (matching
/// [`crate::WeaponKind::name`][kind] in spelling) and the Mannequin tags and `.adb`
/// files that name its fragments.
///
/// [kind]: ../../../server/crates/everfall-world/src/weapon.rs
struct Weapon {
    /// The weapon's word in `server-sequences.tsv`.
    name: &'static str,
    /// Mannequin tags active while this weapon is drawn.
    tags: &'static [&'static str],
    /// `.adb` file names to search, most specific first.
    files: &'static [&'static str],
}

/// `unarmed` plus the fifteen weapon kinds the server knows, in
/// [`crate::WeaponKind`]'s own tag spelling.
const WEAPONS: &[Weapon] = &[
    Weapon {
        name: "unarmed",
        tags: &[],
        files: &["player.adb"],
    },
    Weapon {
        name: "sword",
        tags: &["1H_Melee", "Sword"],
        files: &[
            "player_sword.adb",
            "player_1h_melee.adb",
            "playermaleanims_1h_meleeattach.adb",
            "player.adb",
        ],
    },
    Weapon {
        name: "rapier",
        tags: &["1H_Melee", "Rapier"],
        files: &[
            "player_rapier.adb",
            "player_1h_melee.adb",
            "playermaleanims_1h_meleeattach.adb",
            "player.adb",
        ],
    },
    Weapon {
        name: "flail",
        tags: &["1H_Melee", "Flail"],
        files: &[
            "player_flail.adb",
            "player_1h_melee.adb",
            "playermaleanims_1h_meleeattach.adb",
            "player.adb",
        ],
    },
    Weapon {
        name: "sword_shield",
        tags: &["1H_Melee", "Sword", "Offhand", "Shield_OH"],
        files: &[
            "player_sword.adb",
            "player_1h_melee.adb",
            "playermaleanims_1h_meleeattach.adb",
            "player.adb",
        ],
    },
    Weapon {
        name: "flail_shield",
        tags: &["1H_Melee", "Flail", "Offhand", "Shield_OH"],
        files: &[
            "player_flail.adb",
            "player_1h_melee.adb",
            "playermaleanims_1h_meleeattach.adb",
            "player.adb",
        ],
    },
    Weapon {
        name: "hatchet",
        tags: &["1H_Melee", "Axe", "Throwable"],
        files: &[
            "player_axe.adb",
            "player_1h_melee.adb",
            "playermaleanims_1h_meleeattach.adb",
            "player.adb",
        ],
    },
    Weapon {
        name: "greatsword",
        tags: &["2H_Melee", "Greatsword"],
        files: &[
            "player_greatsword.adb",
            "player_2h_melee.adb",
            "playermaleanims_2h_meleeattach.adb",
            "player.adb",
        ],
    },
    Weapon {
        name: "great_axe",
        tags: &["2H_Melee", "GreatAxe"],
        files: &[
            "player_greataxe.adb",
            "player_2h_melee.adb",
            "playermaleanims_2h_meleeattach.adb",
            "player.adb",
        ],
    },
    Weapon {
        name: "war_hammer",
        tags: &["2H_Melee", "Warhammer"],
        files: &[
            "player_warhammer.adb",
            "player_2h_melee.adb",
            "playermaleanims_2h_meleeattach.adb",
            "player.adb",
        ],
    },
    Weapon {
        name: "spear",
        tags: &["2H_Melee", "Spear", "Throwable"],
        files: &[
            "player_spear.adb",
            "player_2h_melee.adb",
            "playermaleanims_2h_meleeattach.adb",
            "player.adb",
        ],
    },
    Weapon {
        name: "bow",
        tags: &["Bow", "LongBow"],
        files: &[
            "player_bow.adb",
            "playermaleanims_bowattach.adb",
            "player.adb",
        ],
    },
    Weapon {
        name: "musket",
        tags: &["2H_Ranged", "Rifle"],
        files: &[
            "player_rifle.adb",
            "player_2h_ranged.adb",
            "playermaleanims_2h_rangedattach.adb",
            "player.adb",
        ],
    },
    Weapon {
        name: "blunderbuss",
        tags: &["2H_Ranged", "Blunderbuss"],
        files: &[
            "player_blunderbuss.adb",
            "player_2h_ranged.adb",
            "playermaleanims_2h_rangedattach.adb",
            "player.adb",
        ],
    },
    Weapon {
        name: "fire_staff",
        tags: &["MagicStaff", "Fire"],
        files: &[
            "player_magicstaff_fire.adb",
            "player_magicstaff.adb",
            "player.adb",
        ],
    },
    Weapon {
        name: "life_staff",
        tags: &["MagicStaff", "Heal"],
        files: &[
            "player_magicstaff_heal.adb",
            "player_magicstaff.adb",
            "player.adb",
        ],
    },
    Weapon {
        name: "ice_gauntlet",
        tags: &["MagicGauntlet", "Ice"],
        files: &[
            "player_magicgauntlet_ice.adb",
            "player_magicgauntlet.adb",
            "player.adb",
        ],
    },
    Weapon {
        name: "void_gauntlet",
        tags: &["MagicGauntlet", "VoidGauntlet"],
        files: &[
            "player_magicgauntlet_void.adb",
            "player_magicgauntlet.adb",
            "player.adb",
        ],
    },
];

/// Files no weapon of the server is searched in, read only to name more sequences.
const NAME_ONLY: &[&str] = &[
    "player_offhand.adb",
    "player_1h_ranged.adb",
    "playermaleanims_1h_rangedattach.adb",
    "player_dagger.adb",
    "player_club.adb",
    "player_knife.adb",
    "player_pick.adb",
    "player_fishingpole.adb",
    "player_mount.adb",
    "player_demohammer.adb",
];

/// One cell the server's `Cell` enum names: its `FragmentID` and the extra tags
/// (beyond the weapon's own) that pick one of that fragment's variants.
struct Cell {
    /// The cell's word in `server-sequences.tsv`, matching
    /// `crate::animation::sequences::Cell`'s spelling on the server.
    name: &'static str,
    /// The client's `FragmentID`.
    fragment: &'static str,
    /// Tags a motion needs beyond the weapon's own (a direction, a posture, a speed).
    extra: &'static [&'static str],
}

/// Every cell `stance.rs`/`arms.rs` plays, with the `FragmentID` and extra tags
/// that answer it. Rows are derived from measuring greatsword and hatchet (see the
/// findings above); every other weapon trusts the same `FragmentID`/extra choice.
const CELLS: &[Cell] = &[
    Cell {
        name: "idle_prone",
        fragment: "Idle",
        extra: &["Prone"],
    },
    Cell {
        name: "run_prone",
        fragment: "Sprint",
        extra: &["Prone"],
    },
    Cell {
        name: "strafe_prone",
        fragment: "Strafe",
        extra: &["Prone"],
    },
    Cell {
        name: "stop_prone",
        fragment: "Nav_Stop",
        extra: &["Prone"],
    },
    Cell {
        name: "idle_low",
        fragment: "Idle",
        extra: &["Crouch"],
    },
    Cell {
        name: "run_low",
        fragment: "Sprint",
        extra: &["Crouch"],
    },
    Cell {
        name: "strafe_low",
        fragment: "Strafe",
        extra: &["Crouch"],
    },
    Cell {
        name: "stop_low",
        fragment: "Nav_Stop",
        extra: &["Crouch"],
    },
    Cell {
        name: "idle_tired",
        fragment: "Idle",
        extra: &["Exhausted"],
    },
    Cell {
        name: "idle",
        fragment: "Idle",
        extra: &[],
    },
    Cell {
        name: "run_start",
        fragment: "Sprint_Start",
        extra: &[],
    },
    Cell {
        name: "run",
        fragment: "Sprint",
        extra: &[],
    },
    Cell {
        name: "run_stop",
        fragment: "Nav_Stop",
        extra: &["Stand", "Sprint"],
    },
    Cell {
        name: "step_stop",
        fragment: "Nav_Stop",
        extra: &["Stand", "Run"],
    },
    Cell {
        name: "strafe",
        fragment: "Strafe",
        extra: &[],
    },
    Cell {
        name: "strafe_stop",
        fragment: "Nav_Stop",
        extra: &["Stand", "Walk"],
    },
    Cell {
        name: "shift_to_stand_prone",
        fragment: "Idle_PostureTransition",
        extra: &["Prone", "FromStand"],
    },
    Cell {
        name: "shift_to_stand",
        fragment: "Idle_PostureTransition",
        extra: &["Crouch", "FromStand"],
    },
    Cell {
        name: "shift_to_crouch_prone",
        fragment: "Idle_PostureTransition",
        extra: &["Prone", "FromCrouch"],
    },
    Cell {
        name: "shift_to_crouch",
        fragment: "Idle_PostureTransition",
        extra: &["Stand", "FromCrouch"],
    },
    Cell {
        name: "shift_to_prone_low",
        fragment: "Idle_PostureTransition",
        extra: &["Crouch", "FromProne"],
    },
    Cell {
        name: "shift_to_prone",
        fragment: "Idle_PostureTransition",
        extra: &["Stand", "FromProne"],
    },
    Cell {
        name: "guard",
        fragment: "Idle",
        extra: &["Blocking"],
    },
    Cell {
        name: "guard_walk",
        fragment: "Strafe",
        extra: &["Blocking"],
    },
    Cell {
        name: "dodge_ahead",
        fragment: "Dodge_Roll",
        extra: &[],
    },
    Cell {
        name: "dodge_back",
        fragment: "Dodge_Roll",
        extra: &["BackNav"],
    },
    Cell {
        name: "dodge_left",
        fragment: "Dodge_Roll",
        extra: &["LeftNav"],
    },
    Cell {
        name: "dodge_right",
        fragment: "Dodge_Roll",
        extra: &["RightNav"],
    },
    Cell {
        name: "dodge_fast_ahead",
        fragment: "Dodge_Roll_Fast",
        extra: &[],
    },
    Cell {
        name: "dodge_fast_back",
        fragment: "Dodge_Roll_Fast",
        extra: &["BackNav"],
    },
    Cell {
        name: "dodge_fast_left",
        fragment: "Dodge_Roll_Fast",
        extra: &["LeftNav"],
    },
    Cell {
        name: "dodge_fast_right",
        fragment: "Dodge_Roll_Fast",
        extra: &["RightNav"],
    },
    Cell {
        name: "dodge_slow_ahead",
        fragment: "Dodge_Roll_Slow",
        extra: &[],
    },
    Cell {
        name: "dodge_slow_back",
        fragment: "Dodge_Roll_Slow",
        extra: &["BackNav"],
    },
    Cell {
        name: "dodge_slow_left",
        fragment: "Dodge_Roll_Slow",
        extra: &["LeftNav"],
    },
    Cell {
        name: "dodge_slow_right",
        fragment: "Dodge_Roll_Slow",
        extra: &["RightNav"],
    },
    Cell {
        name: "jump_none",
        fragment: "Jump_Standing",
        extra: &[],
    },
    Cell {
        name: "jump_ahead",
        fragment: "JumpV2",
        extra: &["ForwardNav"],
    },
    Cell {
        name: "jump_back",
        fragment: "JumpV2",
        extra: &["BackNav"],
    },
    Cell {
        name: "jump_left",
        fragment: "JumpV2",
        extra: &["LeftNav"],
    },
    Cell {
        name: "jump_right",
        fragment: "JumpV2",
        extra: &["RightNav"],
    },
    Cell {
        name: "jump_aheadleft",
        fragment: "JumpV2",
        extra: &["ForwardLeftNav"],
    },
    Cell {
        name: "jump_aheadright",
        fragment: "JumpV2",
        extra: &["ForwardRightNav"],
    },
    Cell {
        name: "jump_backleft",
        fragment: "JumpV2",
        extra: &["BackLeftNav"],
    },
    Cell {
        name: "jump_backright",
        fragment: "JumpV2",
        extra: &["BackRightNav"],
    },
    Cell {
        name: "land_none",
        fragment: "Land",
        extra: &["Normal"],
    },
    Cell {
        name: "land_ahead",
        fragment: "Land_SprintV2",
        extra: &["ForwardNav"],
    },
    Cell {
        name: "land_aheadleft",
        fragment: "Land_SprintV2",
        extra: &["ForwardLeftNav"],
    },
    Cell {
        name: "land_aheadright",
        fragment: "Land_SprintV2",
        extra: &["ForwardRightNav"],
    },
    Cell {
        name: "land_back",
        fragment: "Land_SprintV2",
        extra: &["BackNav"],
    },
    Cell {
        name: "land_backleft",
        fragment: "Land_SprintV2",
        extra: &["BackLeftNav"],
    },
    Cell {
        name: "land_backright",
        fragment: "Land_SprintV2",
        extra: &["BackRightNav"],
    },
    Cell {
        name: "land_left",
        fragment: "Land_SprintV2",
        extra: &["LeftNav"],
    },
    Cell {
        name: "land_right",
        fragment: "Land_SprintV2",
        extra: &["RightNav"],
    },
    Cell {
        name: "climb",
        fragment: "Mantle_Low",
        extra: &[],
    },
    Cell {
        name: "fall_notback",
        fragment: "Fall",
        extra: &["ForwardNav"],
    },
    Cell {
        name: "fall_back",
        fragment: "Fall",
        extra: &[],
    },
    Cell {
        name: "fallend_back",
        fragment: "Land_Sprint",
        extra: &["BackNav"],
    },
    Cell {
        name: "fallend_notback",
        fragment: "Land_Sprint_Diagonal",
        extra: &["ForwardNav"],
    },
    Cell {
        name: "windup_0",
        fragment: "Attack_Start_Charge",
        extra: &[],
    },
    Cell {
        name: "windup_1",
        fragment: "Attack_Start_Charge_C2",
        extra: &[],
    },
    Cell {
        name: "windup_2",
        fragment: "Attack_Start_Charge_C3",
        extra: &[],
    },
    Cell {
        name: "strike_0",
        fragment: "Attack_Primary",
        extra: &[],
    },
    Cell {
        name: "strike_1",
        fragment: "Attack_Primary_Strike2",
        extra: &[],
    },
    Cell {
        name: "strike_2",
        fragment: "Attack_Primary_Strike3",
        extra: &[],
    },
    Cell {
        name: "strike_3",
        fragment: "Attack_Primary_Strike4",
        extra: &[],
    },
    Cell {
        name: "heavy_0",
        fragment: "Attack_Heavy_Charged",
        extra: &[],
    },
    Cell {
        name: "heavy_1",
        fragment: "Attack_Heavy_Charged_C2",
        extra: &[],
    },
    Cell {
        name: "draw",
        fragment: "Unsheathe_UpperBody",
        extra: &["Stand"],
    },
    Cell {
        name: "draw_low",
        fragment: "Unsheathe_UpperBody",
        extra: &["Crouch", "Idle"],
    },
    Cell {
        name: "draw_rising",
        fragment: "Unsheathe_UpperBody",
        extra: &["Crouch"],
    },
    Cell {
        name: "sheathe",
        fragment: "Sheathe_UpperBody",
        extra: &[],
    },
    Cell {
        name: "arms_guard_up",
        fragment: "Block_UpperBody_Raise",
        extra: &["Idle"],
    },
    Cell {
        name: "arms_guard",
        fragment: "Block_UpperBody",
        extra: &["Idle"],
    },
    Cell {
        name: "arms_guard_walk",
        fragment: "Block_UpperBody",
        extra: &[],
    },
    Cell {
        name: "arms_guard_down",
        fragment: "Block_UpperBody_Lower",
        extra: &["Idle"],
    },
];

/// Cells whose `FragmentID` has no weapon-specific variant: the prone locomotion set
/// and the climb cell play the same clip for every weapon, so the weapon's own tags
/// must not be asked for (only one, bare variant exists).
const WEAPON_INDEPENDENT: &[&str] = &[
    "idle_prone",
    "run_prone",
    "strafe_prone",
    "stop_prone",
    "shift_to_stand_prone",
    "shift_to_crouch_prone",
    "shift_to_prone_low",
    "shift_to_prone",
    "climb",
];

/// One `<Fragment Tags="...">` entry resolved for one `FragmentID`.
#[derive(Debug, Clone)]
struct FragmentVariant {
    /// `Tags` attribute, split on `+`.
    tags: Vec<String>,
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let needle = format!("{name}=\"");
    let start = tag.find(&needle)? + needle.len();
    let rest = &tag[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_owned())
}

/// Every `<Fragment ...>...</Fragment>` inside one `FragmentID` container's XML
/// (Fragments do not nest, so a linear scan is exact).
fn fragments_in(container: &str) -> Vec<FragmentVariant> {
    let mut out = Vec::new();
    let mut rest = container;
    while let Some(start) = rest.find("<Fragment ") {
        let Some(tag_end) = rest[start..].find('>') else {
            break;
        };
        let open_tag = &rest[start..start + tag_end];
        let Some(close) = rest[start..].find("</Fragment>") else {
            break;
        };
        let tags = attr(open_tag, "Tags").map_or_else(Vec::new, |value| {
            if value.is_empty() {
                Vec::new()
            } else {
                value.split('+').map(str::to_owned).collect()
            }
        });
        out.push(FragmentVariant { tags });
        rest = &rest[start + close + "</Fragment>".len()..];
    }
    out
}

/// Every `<Fragment>` of one `FragmentID` inside one `.adb` file's text.
fn container(xml: &str, fragment_id: &str) -> Option<Vec<FragmentVariant>> {
    let open = format!("<{fragment_id}>");
    let close = format!("</{fragment_id}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    Some(fragments_in(&xml[start..end]))
}

/// The name of every `<Fragment>` in one `.adb` file. The first fragment of a container
/// comes right after the container's own opening element.
fn names_in(xml: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut container = "";
    let mut before = "";
    for element in xml.split('<').skip(1) {
        let Some(element) = element.split('>').next() else {
            continue;
        };
        if element.starts_with("Fragment ") || element == "Fragment" {
            if !before.contains(['/', ' ', '=']) {
                container = before;
            }
            let tags: Vec<String> = attr(element, "Tags")
                .filter(|tags| !tags.is_empty())
                .map_or_else(Vec::new, |tags| {
                    tags.split('+').map(str::to_owned).collect()
                });
            names.push(fragment_name(container, &tags));
        }
        before = element;
    }
    names
}

/// A loaded set of `.adb` files' raw text, by file name.
struct AdbSet {
    by_name: HashMap<&'static str, String>,
}

impl AdbSet {
    /// Load every named file, each from `SharedDataStrm.pak` (the 30 `player*.adb`
    /// files) or `SharedDataStrm-part11.pak` (the six `*attach.adb` files, by name).
    fn load(assets: &Path, names: &[&'static str]) -> Result<Self> {
        let mut by_name = HashMap::new();
        let main_pak = assets.join("SharedDataStrm.pak");
        let attach_pak = assets.join("SharedDataStrm-part11.pak");
        let main_entries = zip::read_central_directory(&main_pak)?;
        let attach_entries = zip::read_central_directory(&attach_pak)?;
        for &name in names {
            if by_name.contains_key(name) {
                continue;
            }
            let (pak, entries, dir) = if name.contains("attach") {
                (&attach_pak, &attach_entries, ADB_ATTACH_DIR)
            } else {
                (&main_pak, &main_entries, ADB_PLAYER_DIR)
            };
            let path = format!("{dir}{}", name.to_ascii_lowercase());
            let Some(entry) = entries.iter().find(|entry| entry.name == path) else {
                continue;
            };
            let payload = zip::read_payload(pak, entry)?;
            let data = pakread::decode(&payload, entry.method, entry.usize, entry.crc, &path)?;
            by_name.insert(name, String::from_utf8_lossy(&data).into_owned());
        }
        Ok(Self { by_name })
    }

    /// Every variant of one `FragmentID` found in any of a weapon's files, in
    /// file-priority order (a weapon-specific file's variants come first).
    fn resolve(&self, files: &[&'static str], fragment_id: &str) -> Vec<FragmentVariant> {
        let mut out = Vec::new();
        for &file in files {
            if let Some(xml) = self.by_name.get(file)
                && let Some(variants) = container(xml, fragment_id)
            {
                out.extend(variants);
            }
        }
        out
    }
}

/// `From_<tag>` and `From_<tag0>_<tag1>` candidates for a weapon's own two most
/// specific tags: `Sheathe_UpperBody`/`Unsheathe_UpperBody` name their variants this
/// way instead of by the weapon's plain tags (e.g. `From_1H_Melee_Axe`, not
/// `1H_Melee+Axe`).
fn from_tokens_specific(tags: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    if tags.len() >= 2 {
        out.push(format!("From_{}", tags[1]));
        out.push(format!("From_{}_{}", tags[0], tags[1]));
    }
    out
}

/// The generic `From_<stance>` fallback, for weapons whose `Sheathe_UpperBody`
/// variant is named only by stance (e.g. `From_MagicStaff`, not a per-element one).
fn from_token_generic(tags: &[&str]) -> Vec<String> {
    tags.first()
        .map_or_else(Vec::new, |tag| vec![format!("From_{tag}")])
}

/// The most specific variant whose tags are all satisfied by `context`; ties (equal
/// tag count) favour the variant that covers more of the motion's own `extra` tags
/// over the weapon's own, since `extra` is what actually distinguishes this cell. Not so
/// for `Idle`: the greatsword's and the shield's own block win over it (measured).
fn best_match<'a>(
    variants: &'a [FragmentVariant],
    context: &[&str],
    extra: &[&str],
) -> Option<&'a FragmentVariant> {
    // `max_by_key` keeps the last of equals, and the weapon's own file comes first.
    variants
        .iter()
        .rev()
        .filter(|variant| {
            variant
                .tags
                .iter()
                .all(|tag| context.contains(&tag.as_str()))
        })
        .max_by_key(|variant| {
            let extra_hits = variant
                .tags
                .iter()
                .filter(|tag| *tag != "Idle" && extra.contains(&tag.as_str()))
                .count();
            // Between equals the shield wins over the weapon: a flail with a shield jumps as
            // `1h_melee_shield_oh`, not as `1h_melee_flail` (measured 2026-12-25).
            let shield = variant.tags.iter().any(|tag| tag == "Shield_OH");
            (variant.tags.len(), extra_hits, shield)
        })
}

/// The canonical name `crc32` is taken over: `fragment_id` alone when the matched
/// variant has no tags, else `fragment_id_tag1_tag2...`, all lowercase.
fn fragment_name(fragment_id: &str, tags: &[String]) -> String {
    if tags.is_empty() {
        fragment_id.to_ascii_lowercase()
    } else {
        let joined = tags.join("_");
        format!(
            "{}_{}",
            fragment_id.to_ascii_lowercase(),
            joined.to_ascii_lowercase()
        )
    }
}

/// Resolve one weapon's one cell to its canonical name, by the client's own rule:
/// every required tag present, longest list wins. Tries the `Sheathe`/`Draw`
/// `From_<tag>` candidates first, then falls back to the generic one, then gives up.
fn resolve_cell(set: &AdbSet, weapon: &Weapon, cell: &Cell) -> Option<String> {
    let variants = set.resolve(weapon.files, cell.fragment);
    if variants.is_empty() {
        return None;
    }
    let weapon_tags: &[&str] = if WEAPON_INDEPENDENT.contains(&cell.name) {
        &[]
    } else {
        weapon.tags
    };
    let specific = from_tokens_specific(weapon_tags);
    let mut context: Vec<&str> = weapon_tags
        .iter()
        .copied()
        .chain(cell.extra.iter().copied())
        .collect();
    context.extend(specific.iter().map(String::as_str));
    if let Some(best) = best_match(&variants, &context, cell.extra) {
        return Some(fragment_name(cell.fragment, &best.tags));
    }
    let generic = from_token_generic(weapon_tags);
    context.extend(generic.iter().map(String::as_str));
    best_match(&variants, &context, cell.extra).map(|best| fragment_name(cell.fragment, &best.tags))
}

/// Numbers read from the owner's own client on 2026-12-25 where the files lead to another.
const CORRECTIONS: &[(&str, &str, u16)] = &[
    ("flail_shield", "idle", 3121),
    ("flail_shield", "idle_low", 1251),
    ("flail_shield", "arms_guard_up", 4452),
    ("flail_shield", "arms_guard", 47),
];

fn correction(weapon: &str, cell: &str) -> Option<u16> {
    CORRECTIONS
        .iter()
        .find(|row| (row.0, row.1) == (weapon, cell))
        .map(|row| row.2)
}

/// Parse `.azoth/animations/client-sequences.json`'s `{"sequences": ["<crc>:<tagbits>", ...]}`
/// shape into a crc -> index map (the array index is the sequence number); every crc in
/// the live 5059-entry dump is globally unique, so the first index wins ties.
/// The string value of a top-level `"name": "..."` field, or `"?"` when absent.
fn field_value<'a>(text: &'a str, name: &str) -> &'a str {
    let needle = format!("\"{name}\":\"");
    let Some(start) = text.find(&needle).map(|at| at + needle.len()) else {
        return "?";
    };
    let rest = &text[start..];
    rest.find('"').map_or("?", |end| &rest[..end])
}

fn parse_sequence_index(text: &str) -> HashMap<u32, usize> {
    let mut map = HashMap::new();
    let Some(key) = text.find("\"sequences\"") else {
        return map;
    };
    let Some(open) = text[key..].find('[') else {
        return map;
    };
    let start = key + open + 1;
    let Some(close) = text[start..].find(']') else {
        return map;
    };
    let body = &text[start..start + close];
    let mut index = 0_usize;
    let mut rest = body;
    while let Some(first_quote) = rest.find('"') {
        let after = &rest[first_quote + 1..];
        let Some(second_quote) = after.find('"') else {
            break;
        };
        let entry = &after[..second_quote];
        if let Some(colon) = entry.find(':')
            && let Ok(crc) = entry[..colon].parse::<u32>()
        {
            map.entry(crc).or_insert(index);
        }
        index += 1;
        rest = &after[second_quote + 1..];
    }
    map
}

/// The sequence number for a resolved name, or `None` when no fragment in the client's
/// own files produces that crc: a real absence, not a bug to paper over.
fn number_for(name: &str, index: &HashMap<u32, usize>) -> Option<u16> {
    let crc = crc32::checksum(name.as_bytes());
    index
        .get(&crc)
        .copied()
        .and_then(|value| u16::try_from(value).ok())
}

/// The number the client plays for a resolved name. Its live table also holds variants that
/// name the weapon where the files name only its stance (`sprint_offhand_1h_melee_shield_oh`
/// has a `sprint_offhand_1h_melee_sword_shield_oh`), and the client prefers them (measured
/// 2026-12-25 with a sword and a shield). Only a name the table really holds is taken.
fn played_number(name: &str, weapon: &Weapon, index: &HashMap<u32, usize>) -> Option<u16> {
    more_specific(name, weapon)
        .iter()
        .find_map(|name| number_for(name, index))
        .or_else(|| number_for(name, index))
}

fn more_specific(name: &str, weapon: &Weapon) -> Vec<String> {
    const SHIELD: &str = "_shield_oh";
    let [stance, own, ..] = weapon.tags else {
        return Vec::new();
    };
    let stance = format!("_{}", stance.to_ascii_lowercase());
    let own = format!("_{}", own.to_ascii_lowercase());
    let Some((fragment, rest)) = name.split_once(&stance) else {
        return Vec::new();
    };
    let rest = rest.strip_prefix(&own).unwrap_or(rest);
    if !weapon.tags.contains(&"Shield_OH") {
        return vec![format!("{fragment}{stance}{own}{rest}")];
    }
    // The shield's tag stands between the others, in no fixed place.
    let fragment = fragment.strip_suffix("_offhand").unwrap_or(fragment);
    let rest = rest.replace(SHIELD, "");
    let places = rest.match_indices('_').map(|(at, _)| at);
    places
        .chain([rest.len()])
        .map(|at| {
            let (before, after) = rest.split_at(at);
            format!("{fragment}_offhand{stance}{own}{before}{SHIELD}{after}")
        })
        .collect()
}

fn write_tsv(path: &Path, rows: &[(&str, &str, u16)]) -> Result<()> {
    use std::fmt::Write as _;
    let mut out = String::from("weapon\tcell\tnumber\n");
    for &(weapon, cell, number) in rows {
        let _ = writeln!(out, "{weapon}\t{cell}\t{number}");
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, out)?;
    Ok(())
}

/// Measured `(cell, sheathed, greatsword, hatchet)` numbers from
/// `research/findings/2026-12-25-weapon-mannequin-fragments-and-tags.md`, to check
/// this resolver's output against the two weapons it was derived from.
type MeasuredRow = (&'static str, Option<u16>, Option<u16>, Option<u16>);

const MEASURED: &[MeasuredRow] = &[
    ("idle_prone", Some(3835), Some(3835), Some(3835)),
    ("run_prone", Some(1814), Some(1814), Some(1814)),
    ("strafe_prone", Some(2304), Some(2304), Some(2304)),
    ("stop_prone", Some(1355), Some(1355), Some(1355)),
    ("idle_low", Some(3997), Some(1398), Some(4073)),
    ("run_low", Some(1845), Some(1581), Some(2255)),
    ("strafe_low", Some(1092), Some(1431), Some(1721)),
    ("stop_low", Some(3115), Some(1901), Some(3466)),
    ("idle_tired", Some(1296), Some(1135), Some(4075)),
    ("idle", Some(1080), Some(1135), Some(4077)),
    ("run_start", Some(2793), Some(2204), Some(2553)),
    ("run", Some(3049), Some(1843), Some(1566)),
    ("run_stop", Some(1404), Some(2253), Some(2505)),
    ("step_stop", Some(1369), Some(1199), Some(1139)),
    ("strafe", Some(2421), Some(1064), Some(1393)),
    ("strafe_stop", Some(1373), Some(3050), Some(1141)),
    ("shift_to_stand_prone", Some(3518), Some(3518), Some(3518)),
    ("shift_to_stand", Some(1224), Some(3927), Some(3009)),
    ("shift_to_crouch_prone", Some(3024), Some(3024), Some(3024)),
    ("shift_to_crouch", Some(3925), Some(3925), Some(2914)),
    ("shift_to_prone_low", Some(3896), Some(3896), Some(3896)),
    ("shift_to_prone", Some(3871), Some(3871), Some(3871)),
    ("guard", Some(1672), Some(1672), Some(1248)),
    ("guard_walk", Some(1250), Some(1250), Some(1037)),
    ("dodge_ahead", Some(4840), Some(1789), Some(2654)),
    ("dodge_back", Some(4876), Some(4886), Some(1396)),
    ("dodge_left", Some(4037), Some(1309), Some(3262)),
    ("dodge_right", Some(1549), Some(1549), Some(4895)),
    ("jump_none", Some(685), Some(1586), Some(1842)),
    ("jump_ahead", Some(1207), Some(1560), Some(3674)),
    ("jump_back", Some(1040), Some(813), Some(776)),
    ("jump_left", Some(862), Some(829), Some(792)),
    ("jump_right", Some(963), Some(2715), Some(793)),
    ("jump_aheadleft", Some(935), Some(819), Some(789)),
    ("jump_aheadright", Some(1134), Some(1809), Some(3251)),
    ("jump_backleft", Some(3427), Some(809), Some(775)),
    ("jump_backright", Some(3427), Some(3130), Some(3601)),
    ("land_none", Some(2375), Some(4541), Some(1769)),
    ("land_ahead", Some(788), Some(2487), Some(4068)),
    ("land_aheadleft", Some(4349), Some(4380), Some(2657)),
    ("land_aheadright", Some(4349), Some(4372), Some(4390)),
    ("land_back", Some(4359), Some(2487), Some(2962)),
    ("land_backleft", Some(4360), Some(2398), Some(2962)),
    ("land_backright", Some(4360), Some(1212), Some(1027)),
    ("land_left", Some(4348), Some(2487), Some(4389)),
    ("land_right", Some(4338), Some(910), Some(4389)),
    ("climb", Some(2901), Some(2901), Some(2901)),
    ("fall_notback", Some(2582), Some(4585), Some(3868)),
    ("fall_back", Some(2582), Some(4586), Some(3868)),
    ("fallend_back", Some(2668), Some(3789), Some(4463)),
    ("fallend_notback", Some(2668), Some(4422), Some(4463)),
    ("windup_0", Some(4119), Some(4119), Some(598)),
    ("windup_1", Some(1658), Some(1658), Some(598)),
    ("windup_2", Some(3046), Some(3046), Some(598)),
    ("strike_0", Some(4509), Some(4509), Some(457)),
    ("strike_1", Some(485), Some(485), Some(478)),
    ("strike_2", Some(493), Some(493), Some(800)),
    ("strike_3", Some(493), Some(493), Some(496)),
    ("heavy_0", Some(56), Some(56), Some(580)),
    ("heavy_1", Some(3994), Some(3994), Some(580)),
    ("draw", None, Some(2466), Some(3249)),
    ("draw_low", None, Some(3187), Some(3233)),
    ("draw_rising", None, Some(3187), Some(1610)),
    ("sheathe", None, Some(2010), Some(2698)),
    ("arms_guard_up", None, Some(2868), Some(4098)),
    ("arms_guard", None, Some(2350), Some(1048)),
    ("arms_guard_walk", None, None, Some(4449)),
    ("arms_guard_down", None, Some(3052), Some(5014)),
];

/// Compare `greatsword` and `hatchet`'s resolved numbers against [`MEASURED`] and
/// report the match count and every mismatch, with what was expected and got.
fn self_test(set: &AdbSet, index: &HashMap<u32, usize>) -> String {
    let greatsword = WEAPONS
        .iter()
        .find(|weapon| weapon.name == "greatsword")
        .expect("greatsword is in WEAPONS");
    let hatchet = WEAPONS
        .iter()
        .find(|weapon| weapon.name == "hatchet")
        .expect("hatchet is in WEAPONS");

    let mut match_g = 0_u32;
    let mut match_h = 0_u32;
    let mut total_g = 0_u32;
    let mut total_h = 0_u32;
    let mut mismatches = String::new();
    for &(cell_name, _sheathed, expect_g, expect_h) in MEASURED {
        let Some(cell) = CELLS.iter().find(|cell| cell.name == cell_name) else {
            continue;
        };
        let got_g = resolve_cell(set, greatsword, cell)
            .and_then(|name| played_number(&name, greatsword, index));
        let got_h =
            resolve_cell(set, hatchet, cell).and_then(|name| played_number(&name, hatchet, index));
        if let Some(expect) = expect_g {
            total_g += 1;
            if got_g == Some(expect) {
                match_g += 1;
            } else {
                use std::fmt::Write as _;
                let _ = writeln!(
                    mismatches,
                    "  greatsword {cell_name}: expected {expect}, got {got_g:?}"
                );
            }
        }
        if let Some(expect) = expect_h {
            total_h += 1;
            if got_h == Some(expect) {
                match_h += 1;
            } else {
                use std::fmt::Write as _;
                let _ = writeln!(
                    mismatches,
                    "  hatchet {cell_name}: expected {expect}, got {got_h:?}"
                );
            }
        }
    }
    format!(
        "greatsword: {match_g}/{total_g} matched\nhatchet: {match_h}/{total_h} matched\n{mismatches}"
    )
}

fn run_build(args: &[String]) -> Result<i32> {
    let resolved_paths = paths::default_paths();
    let out_dir = match args.first() {
        Some(text) => PathBuf::from(text),
        None => resolved_paths.state.join("animations"),
    };
    let assets = paths::assets_dir(&resolved_paths);

    let mut files: Vec<&'static str> = Vec::new();
    for weapon in WEAPONS {
        for &file in weapon.files {
            if !files.contains(&file) {
                files.push(file);
            }
        }
    }
    files.extend(
        NAME_ONLY
            .iter()
            .filter(|file| !files.contains(file))
            .copied()
            .collect::<Vec<_>>(),
    );
    let set = AdbSet::load(&assets, &files)?;

    let sequences_path = resolved_paths
        .state
        .join("animations")
        .join("client-sequences.json");
    let sequences_text = fs::read_to_string(&sequences_path).ok();
    let index = sequences_text
        .as_deref()
        .map_or_else(HashMap::new, parse_sequence_index);
    if index.is_empty() {
        println!(
            "warning: no live sequence table at {} -- every row stays unresolved",
            sequences_path.display()
        );
    } else if let Some(text) = &sequences_text {
        println!(
            "live sequence table: build {}, read {}",
            field_value(text, "build"),
            field_value(text, "read")
        );
    }

    let mut rows: Vec<(&'static str, &'static str, u16)> = Vec::new();
    for weapon in WEAPONS {
        for cell in CELLS {
            let number = correction(weapon.name, cell.name).or_else(|| {
                let name = resolve_cell(&set, weapon, cell)?;
                played_number(&name, weapon, &index)
            });
            if let Some(number) = number {
                rows.push((weapon.name, cell.name, number));
            }
        }
    }

    let mut names: Vec<(u16, String)> = set
        .by_name
        .values()
        .flat_map(|xml| names_in(xml))
        .filter_map(|name| number_for(&name, &index).map(|number| (number, name)))
        .collect();
    names.sort_unstable();
    names.dedup();
    let lines: Vec<String> = names
        .iter()
        .map(|(number, name)| format!("{number}\t{name}\n"))
        .collect();
    fs::create_dir_all(&out_dir)?;
    fs::write(out_dir.join("sequence-names.tsv"), lines.concat())?;
    println!("{} sequences have a name", names.len());

    let tsv_path = out_dir.join("server-sequences.tsv");
    write_tsv(&tsv_path, &rows)?;

    println!(
        "{} of {} weapon*cell rows resolved to a number -> {}",
        rows.len(),
        WEAPONS.len() * CELLS.len(),
        tsv_path.display()
    );
    println!("{}", self_test(&set, &index));
    Ok(0)
}

/// Run the `weapon-anims` command.
pub(crate) fn run(args: &[String]) -> i32 {
    if args.first().map(String::as_str) == Some("--help") {
        println!("{USAGE}");
        return 0;
    }
    match run_build(args) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error}");
            1
        }
    }
}
