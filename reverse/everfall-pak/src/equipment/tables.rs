//! Locate and read the installed client's data tables and localisation files.
//!
//! One pass over every PAK central directory records the datasheet entries,
//! the item localisation XML files and the icon DDS entries. Nothing is
//! written to the game folder.

use std::collections::HashMap;
use std::path::Path;

use crate::datasheet::{Datasheet, Row, read_datasheet};
use crate::error::{Error, Result};
use crate::pakread;
use crate::paths;
use crate::zip::{self, ZipEntry};

/// One PAK relative name and absolute path.
#[derive(Debug, Clone)]
pub(crate) struct PakFile {
    /// Path relative to the assets folder, using forward slashes.
    pub(crate) rel: String,
    /// Absolute PAK path.
    pub(crate) path: std::path::PathBuf,
}

/// One located archive entry.
#[derive(Debug, Clone)]
pub(crate) struct Located {
    /// Index into `Scan::paks`.
    pub(crate) pak: usize,
    /// Central-directory entry.
    pub(crate) entry: ZipEntry,
}

/// One datasheet file under `springboardentitites/datatables/`.
#[derive(Debug, Clone)]
pub(crate) struct TableFile {
    /// Index into `Scan::paks`.
    pub(crate) pak: usize,
    /// Central-directory entry.
    pub(crate) entry: ZipEntry,
    /// File name without the directory.
    pub(crate) base: String,
    /// File name without `.datasheet`.
    pub(crate) stem: String,
}

/// One localisation XML file.
#[derive(Debug, Clone)]
pub(crate) struct LocFile {
    /// Index into `Scan::paks`.
    pub(crate) pak: usize,
    /// Central-directory entry.
    pub(crate) entry: ZipEntry,
}

/// Everything the catalogue needs from the client PAK files.
#[derive(Debug)]
pub(crate) struct Scan {
    /// PAK files in sorted order.
    pub(crate) paks: Vec<PakFile>,
    /// Datasheet entries found anywhere under `datatables/`.
    pub(crate) tables: Vec<TableFile>,
    /// English item localisation files.
    pub(crate) loc_english: Vec<LocFile>,
    /// Spanish item localisation files.
    pub(crate) loc_spanish: Vec<LocFile>,
    /// English perk localisation files.
    pub(crate) loc_perks_english: Vec<LocFile>,
    /// Spanish perk localisation files.
    pub(crate) loc_perks_spanish: Vec<LocFile>,
    /// Icon DDS entries keyed by lowercase PAK path.
    pub(crate) icons: HashMap<String, Located>,
}

impl Scan {
    /// Decode one located entry.
    pub(crate) fn read_located(&self, pak: usize, entry: &ZipEntry) -> Result<Vec<u8>> {
        let pak_file = self
            .paks
            .get(pak)
            .ok_or_else(|| Error::invalid("pak index out of range"))?;
        let payload = zip::read_payload(&pak_file.path, entry)?;
        pakread::decode(
            &payload,
            entry.method,
            entry.usize,
            entry.crc,
            &format!("{}::{}", pak_file.rel, entry.name),
        )
    }

    /// Decode and parse one datasheet.
    pub(crate) fn read_table(&self, file: &TableFile) -> Result<Datasheet> {
        let data = self.read_located(file.pak, &file.entry)?;
        read_datasheet(&data)
    }

    /// Decode one localisation XML file into a key/value map.
    pub(crate) fn read_loc(&self, file: &LocFile) -> Result<HashMap<String, String>> {
        let data = self.read_located(file.pak, &file.entry)?;
        let text = String::from_utf8_lossy(&data);
        Ok(parse_loc_xml(&text))
    }

    /// Merge localisation files with lowercase keys.
    pub(crate) fn read_locs(&self, files: &[LocFile]) -> Result<HashMap<String, String>> {
        let mut map = HashMap::new();
        for file in files {
            for (key, value) in self.read_loc(file)? {
                map.insert(key.to_lowercase(), value);
            }
        }
        Ok(map)
    }

    /// First table with an exact file name.
    pub(crate) fn table(&self, base: &str) -> Option<&TableFile> {
        self.tables.iter().find(|table| table.base == base)
    }

    /// First table with this file name; missing is an error.
    pub(crate) fn required_table(&self, base: &str) -> Result<&TableFile> {
        self.table(base)
            .ok_or_else(|| Error::not_found(format!("datasheet not found: {base}")))
    }
}

/// Scan every PAK central directory once.
pub(crate) fn scan(assets: &Path) -> Result<Scan> {
    let mut paks = Vec::new();
    for path in paths::list_paks(assets)? {
        let rel = paths::pak_relative(assets, &path);
        paks.push(PakFile { rel, path });
    }
    let mut tables = Vec::new();
    let mut loc_english = Vec::new();
    let mut loc_spanish = Vec::new();
    let mut loc_perks_english = Vec::new();
    let mut loc_perks_spanish = Vec::new();
    let mut icons = HashMap::new();
    for (pak, file) in paks.iter().enumerate() {
        let entries = zip::read_central_directory(&file.path)?;
        for entry in entries {
            let name = entry.name.as_str();
            if name.contains("springboardentitites/datatables/") && name.ends_with(".datasheet") {
                let base = name.rsplit('/').next().unwrap_or(name).to_owned();
                let stem = base.strip_suffix(".datasheet").unwrap_or(&base).to_owned();
                tables.push(TableFile {
                    pak,
                    entry,
                    base,
                    stem,
                });
            } else if name.starts_with("localization/en-us/") && name.ends_with(".loc.xml") {
                if name.contains("javelindata_itemdefinitions_") {
                    loc_english.push(LocFile { pak, entry });
                } else if name.contains("javelindata_perks") {
                    loc_perks_english.push(LocFile { pak, entry });
                }
            } else if name.starts_with("localization/es-es/") && name.ends_with(".loc.xml") {
                if name.contains("javelindata_itemdefinitions_") {
                    loc_spanish.push(LocFile { pak, entry });
                } else if name.contains("javelindata_perks") {
                    loc_perks_spanish.push(LocFile { pak, entry });
                }
            } else if (name.starts_with("lyshineui/images/icons/")
                || name.starts_with("lyshineui/images/items/"))
                && std::path::Path::new(name)
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("dds"))
            {
                let key = name.to_lowercase();
                icons.entry(key).or_insert_with(|| Located { pak, entry });
            }
        }
    }
    Ok(Scan {
        paks,
        tables,
        loc_english,
        loc_spanish,
        loc_perks_english,
        loc_perks_spanish,
        icons,
    })
}

/// Whether a datasheet is one of the master item definition tables.
pub(crate) fn is_master_table(stem: &str) -> bool {
    stem.starts_with("javelindata_itemdefinitions_master")
        || stem.starts_with("javelindata_itemdefinitions_mtx_")
}

/// Index one datasheet by a string column, keeping the first row per key.
#[derive(Debug, Clone)]
pub(crate) struct RowTable {
    /// Rows in file order.
    pub(crate) rows: Vec<Row>,
    /// Key to row index.
    by_key: HashMap<String, usize>,
    /// Lowercase key to row index.
    by_key_lower: HashMap<String, usize>,
}

impl RowTable {
    /// Move a datasheet's rows into a keyed table.
    pub(crate) fn from_datasheet(datasheet: Datasheet, key: &str) -> Self {
        Self::from_rows(datasheet.rows, key)
    }

    /// Index a list of rows by a string column, keeping the first row per key.
    pub(crate) fn from_rows(rows: Vec<Row>, key: &str) -> Self {
        let mut by_key = HashMap::new();
        let mut by_key_lower = HashMap::new();
        for (index, row) in rows.iter().enumerate() {
            if let Some(value) = crate::equipment::model::str_cell(row, key) {
                by_key_lower.entry(value.to_lowercase()).or_insert(index);
                by_key.entry(value).or_insert(index);
            }
        }
        Self {
            rows,
            by_key,
            by_key_lower,
        }
    }

    /// Look up one row by key.
    pub(crate) fn get(&self, key: &str) -> Option<&Row> {
        self.by_key.get(key).map(|&index| &self.rows[index])
    }

    /// Look up one row by key, ignoring ASCII case.
    pub(crate) fn get_ignore_case(&self, key: &str) -> Option<&Row> {
        self.by_key_lower
            .get(&key.to_lowercase())
            .map(|&index| &self.rows[index])
    }
}

/// Decode the small subset of XML used by the localisation files.
pub(crate) fn parse_loc_xml(text: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut rest = text;
    while let Some(start) = rest.find("<string ") {
        rest = &rest[start + "<string ".len()..];
        let Some(tag_end) = rest.find('>') else {
            break;
        };
        let tag = &rest[..tag_end];
        let Some(key) = attribute(tag, "key") else {
            rest = &rest[tag_end + 1..];
            continue;
        };
        let body_rest = &rest[tag_end + 1..];
        let Some(end) = body_rest.find("</string>") else {
            break;
        };
        out.insert(key.to_owned(), decode_xml(&body_rest[..end]));
        rest = &body_rest[end + "</string>".len()..];
    }
    out
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!("{name}=\"");
    let start = tag.find(&needle)? + needle.len();
    let rest = &tag[start..];
    let end = rest.find('"')?;
    Some(&rest[..end])
}

fn decode_xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        rest = &rest[pos..];
        let Some(end) = rest.find(';') else {
            out.push_str(rest);
            return out;
        };
        let entity = &rest[1..end];
        let replacement = match entity {
            "amp" => Some("&".to_owned()),
            "lt" => Some("<".to_owned()),
            "gt" => Some(">".to_owned()),
            "quot" => Some("\"".to_owned()),
            "apos" => Some("'".to_owned()),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                u32::from_str_radix(&entity[2..], 16)
                    .ok()
                    .and_then(char::from_u32)
                    .map(String::from)
            }
            _ if entity.starts_with('#') => entity[1..]
                .parse::<u32>()
                .ok()
                .and_then(char::from_u32)
                .map(String::from),
            _ => None,
        };
        if let Some(value) = replacement {
            out.push_str(&value);
        } else {
            out.push_str(&rest[..=end]);
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loc_xml_reads_keys_entities_and_utf8() {
        let xml = r#"<resources>
            <string key="A_Name" comment="DO NOT TRANSLATE">Sword &amp; shield &lt;3</string>
            <string key="B_Name">Espada &#225;gil</string>
        </resources>"#;
        let map = parse_loc_xml(xml);
        assert_eq!(
            map.get("A_Name").map(String::as_str),
            Some("Sword & shield <3")
        );
        assert_eq!(map.get("B_Name").map(String::as_str), Some("Espada ágil"));
    }

    #[test]
    fn master_table_predicate_matches_master_and_mtx_only() {
        assert!(is_master_table("javelindata_itemdefinitions_master_common"));
        assert!(is_master_table("javelindata_itemdefinitions_mtx_2023-01"));
        assert!(!is_master_table("javelindata_itemdefinitions_armor"));
        assert!(!is_master_table("javelindata_itemdefinitions_runes"));
    }
}
