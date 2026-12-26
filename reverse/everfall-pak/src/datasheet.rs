//! DataSheet reader for binary .datasheet files.
//!
//! Format measured 2026-10-05 on javelindata_perks, _deprecated and _infix
//! (version 18, 38 columns, 300/14/659 rows). Little-endian layout:
//! offset 0x00 u32 version; 0x04 u32 checksum A; 0x08 u32 unknown (7); 0x0C u32
//! checksum B; 0x10 u32 unknown (28/23/17); 0x14 u32 1; 0x18 u32 string table
//! size; 0x1C zeros; 0x5C column directory (12 bytes per column: u32
//! CRC32(lowercase(name)), u32 name offset into string table, u32 type:
//! 1=string, 2=float, 3=bool). Rows are nrows*ncols 8-byte cells: type 1 u32
//! string offset (0 empty; points at first char, NUL-terminated) + u32 0;
//! type 2 u32 0 + f32 LE; type 3 u32 0 + u32 bool. The string table is the last
//! string_table_size bytes; column directory ends where CRC check fails.

#![expect(
    clippy::doc_markdown,
    reason = "binary format names in module documentation"
)]

use std::fs;
use std::path::Path;

use crate::crc32;
use crate::error::{Error, Result};
use crate::pakread;
use crate::pyjson::{Json, repr_float};

/// One column definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Column {
    /// Column name.
    pub(crate) name: String,
    /// Value type (1 string, 2 float, 3 bool).
    pub(crate) kind: u32,
}

/// One typed cell value.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Cell {
    /// String value.
    Str(String),
    /// f32 value represented as f64.
    Float(f64),
    /// Boolean value.
    Bool(bool),
}

/// One row as ordered column cells.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Row {
    cells: Vec<(String, Cell)>,
}

impl Row {
    /// Build a row from named cells in column order (tests only).
    #[cfg(test)]
    pub(crate) fn from_cells(cells: Vec<(String, Cell)>) -> Self {
        Self { cells }
    }

    /// Every cell with its column name, in column order.
    pub(crate) fn cells(&self) -> &[(String, Cell)] {
        &self.cells
    }

    fn set(&mut self, name: String, value: Cell) {
        if let Some((_, slot)) = self.cells.iter_mut().find(|(key, _)| *key == name) {
            *slot = value;
        } else {
            self.cells.push((name, value));
        }
    }

    /// Look up a column value.
    pub(crate) fn get(&self, name: &str) -> Option<&Cell> {
        self.cells
            .iter()
            .find_map(|(key, value)| (key == name).then_some(value))
    }
}

/// A parsed datasheet.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Datasheet {
    /// Version field.
    pub(crate) version: u32,
    /// Columns in directory order.
    pub(crate) columns: Vec<Column>,
    /// Rows in file order.
    pub(crate) rows: Vec<Row>,
}

fn u32_at(data: &[u8], offset: usize) -> Result<u32> {
    let bytes = data
        .get(offset..offset + 4)
        .ok_or_else(|| Error::invalid("truncated datasheet header"))?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&byte| char::from(byte)).collect()
}

fn string_at(data: &[u8], start: usize) -> Result<String> {
    let slice = data
        .get(start..)
        .ok_or_else(|| Error::invalid("string offset past datasheet end"))?;
    let end = slice
        .iter()
        .position(|&byte| byte == 0)
        .ok_or_else(|| Error::invalid("unterminated datasheet string"))?;
    Ok(latin1(&slice[..end]))
}

fn sval(data: &[u8], string_start: usize, string_size: usize, offset: u32) -> Result<String> {
    if offset == 0 || offset as usize >= string_size {
        return Ok(String::new());
    }
    let start = string_start
        .checked_add(offset as usize)
        .ok_or_else(|| Error::invalid("datasheet string offset overflow"))?;
    string_at(data, start)
}

/// Parse a datasheet blob.
pub(crate) fn read_datasheet(data: &[u8]) -> Result<Datasheet> {
    if data.len() < 28 {
        return Err(Error::invalid("truncated datasheet header"));
    }
    let version = u32_at(data, 0)?;
    let string_size = u32_at(data, 24)? as usize;
    if string_size > data.len() {
        return Err(Error::invalid("datasheet string table larger than file"));
    }
    let string_start = data.len() - string_size;
    let name = |offset: u32| -> Result<String> {
        let start = string_start
            .checked_add(offset as usize)
            .ok_or_else(|| Error::invalid("datasheet name offset overflow"))?;
        string_at(data, start)
    };
    let mut offset = 0x5cusize;
    let mut columns = Vec::new();
    while offset + 12 <= data.len() {
        let hash = u32_at(data, offset)?;
        let name_offset = u32_at(data, offset + 4)?;
        let kind = u32_at(data, offset + 8)?;
        let Ok(column_name) = name(name_offset) else {
            break;
        };
        let lower = column_name.to_lowercase();
        if crc32::checksum(lower.as_bytes()) != hash {
            break;
        }
        columns.push(Column {
            name: column_name,
            kind,
        });
        offset += 12;
    }
    if columns.is_empty() {
        return Err(Error::invalid(
            "no columns matched CRC32(lowercase(name)) - not a datasheet?",
        ));
    }
    let ncols = columns.len();
    if string_start < offset {
        return Err(Error::invalid("datasheet grid overlaps string table"));
    }
    let grid = string_start - offset;
    if !grid.is_multiple_of(8) || !(grid / 8).is_multiple_of(ncols) {
        return Err(Error::invalid(format!(
            "grid {grid}B does not divide into {ncols}-col rows"
        )));
    }
    let nrows = grid / 8 / ncols;
    let mut rows = Vec::with_capacity(nrows);
    for row_index in 0..nrows {
        let mut row = Row::default();
        for (column_index, column) in columns.iter().enumerate() {
            let cell_offset = offset + (row_index * ncols + column_index) * 8;
            let a = u32_at(data, cell_offset)?;
            let b = u32_at(data, cell_offset + 4)?;
            let value = match column.kind {
                2 => Cell::Float(f64::from(f32::from_bits(b))),
                3 => Cell::Bool(b != 0),
                _ => Cell::Str(sval(data, string_start, string_size, a)?),
            };
            row.set(column.name.clone(), value);
        }
        rows.push(row);
    }
    Ok(Datasheet {
        version,
        columns,
        rows,
    })
}

fn load(path: &str) -> Result<Vec<u8>> {
    let path_obj = Path::new(path);
    if path_obj.exists() {
        return Ok(fs::read(path_obj)?);
    }
    if let Some((pak, entry)) = path.split_once('|') {
        let (data, _meta) = pakread::read_entry(pak, entry)?;
        return Ok(data);
    }
    Err(Error::not_found(format!("{path}: file not found")))
}

fn cell_to_json(cell: &Cell) -> Json {
    match cell {
        Cell::Str(value) => Json::Str(value.clone()),
        Cell::Float(value) => Json::Float(*value),
        Cell::Bool(value) => Json::Bool(*value),
    }
}

fn datasheet_to_json(datasheet: &Datasheet) -> Json {
    Json::object(vec![
        ("version", Json::from(datasheet.version)),
        (
            "columns",
            Json::Array(
                datasheet
                    .columns
                    .iter()
                    .map(|column| {
                        Json::object(vec![
                            ("name", Json::Str(column.name.clone())),
                            ("type", Json::from(column.kind)),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "rows",
            Json::Array(
                datasheet
                    .rows
                    .iter()
                    .map(|row| {
                        Json::Object(
                            row.cells
                                .iter()
                                .map(|(name, cell)| (name.clone(), cell_to_json(cell)))
                                .collect(),
                        )
                    })
                    .collect(),
            ),
        ),
    ])
}

fn py_repr_str(value: &str) -> String {
    let escaped = value
        .replace('\\', "\\\\")
        .replace('\'', "\\'")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t");
    format!("'{escaped}'")
}

fn rounded(value: f64) -> f64 {
    (value * 10_000.0).round_ties_even() / 10_000.0
}

fn cell_repr(cell: &Cell) -> String {
    match cell {
        Cell::Str(value) => py_repr_str(value),
        Cell::Bool(value) => if *value { "True" } else { "False" }.to_owned(),
        Cell::Float(value) => repr_float(rounded(*value)),
    }
}

fn print_datasheet(path: &str, datasheet: &Datasheet, max_rows: usize) {
    println!(
        "{path}: version {}, {} columns, {} rows",
        datasheet.version,
        datasheet.columns.len(),
        datasheet.rows.len()
    );
    println!(
        "columns: {}",
        datasheet
            .columns
            .iter()
            .map(|column| column.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );
    for row in datasheet.rows.iter().take(max_rows) {
        let kept: Vec<String> = row
            .cells
            .iter()
            .filter(|(_, cell)| match cell {
                Cell::Str(value) => !value.is_empty(),
                Cell::Float(value) => *value != 0.0,
                Cell::Bool(value) => *value,
            })
            .map(|(name, cell)| format!("{}: {}", py_repr_str(name), cell_repr(cell)))
            .collect();
        println!("  {{{}}}", kept.join(", "));
    }
}

#[derive(Clone, Copy)]
enum ShowFormat {
    Human,
    Json,
}

fn cmd_show(path: &str, max_rows: usize, format: ShowFormat) -> Result<i32> {
    let data = load(path)?;
    let datasheet = read_datasheet(&data)?;
    if matches!(format, ShowFormat::Json) {
        println!(
            "{}",
            crate::pyjson::dumps_indent(&datasheet_to_json(&datasheet), 1, true)
        );
    } else {
        print_datasheet(path, &datasheet, max_rows);
    }
    Ok(0)
}

fn selftest() -> Result<i32> {
    let mut checks: Vec<(String, bool)> = Vec::new();
    let load_entry = |pak: &str, path: &str| -> Result<Datasheet> {
        let (data, _) = pakread::read_entry(pak, path)?;
        read_datasheet(&data)
    };
    let base = "sharedassets/springboardentitites/datatables/";
    let deprecated = load_entry(
        "SharedDataStrm-part5.pak",
        &format!("{base}javelindata_perks_deprecated.datasheet"),
    )?;
    checks.push((
        "deprecated: version 18".to_owned(),
        deprecated.version == 18,
    ));
    checks.push((
        "deprecated: 38 columns".to_owned(),
        deprecated.columns.len() == 38,
    ));
    checks.push((
        "deprecated: 300 rows".to_owned(),
        deprecated.rows.len() == 300,
    ));
    checks.push((
        "deprecated: first PerkID = ArmorSoldier1".to_owned(),
        deprecated.rows.first().and_then(|r| r.get("PerkID"))
            == Some(&Cell::Str("ArmorSoldier1".to_owned())),
    ));
    checks.push((
        "deprecated: last PerkID = TwoHandSage4".to_owned(),
        deprecated.rows.last().and_then(|r| r.get("PerkID"))
            == Some(&Cell::Str("TwoHandSage4".to_owned())),
    ));
    checks.push((
        "deprecated: Channel is float 1.0 on row 0".to_owned(),
        deprecated.rows.first().and_then(|r| r.get("Channel")) == Some(&Cell::Float(1.0)),
    ));
    let infix = load_entry(
        "SharedDataStrm-part6.pak",
        &format!("{base}javelindata_perks_infix.datasheet"),
    )?;
    checks.push(("infix: 38 columns".to_owned(), infix.columns.len() == 38));
    checks.push(("infix: 14 rows".to_owned(), infix.rows.len() == 14));
    checks.push((
        "infix: first PerkID is an Infix perk".to_owned(),
        matches!(infix.rows.first().and_then(|r| r.get("PerkID")), Some(Cell::Str(value)) if value.starts_with("PerkID_Infix")),
    ));
    checks.push((
        "infix: column names identical to deprecated".to_owned(),
        deprecated
            .columns
            .iter()
            .map(|c| c.name.as_str())
            .eq(infix.columns.iter().map(|c| c.name.as_str())),
    ));
    let perks = load_entry(
        "SharedDataStrm-part6.pak",
        &format!("{base}javelindata_perks.datasheet"),
    )?;
    checks.push(("perks: 659 rows".to_owned(), perks.rows.len() == 659));
    checks.push((
        "perks: OnlyInOpenWorld parses as bool".to_owned(),
        matches!(
            perks.rows.first().and_then(|r| r.get("OnlyInOpenWorld")),
            Some(Cell::Bool(_))
        ),
    ));
    let unique: std::collections::HashSet<String> = perks
        .rows
        .iter()
        .filter_map(|row| match row.get("PerkID") {
            Some(Cell::Str(value)) => Some(value.clone()),
            _ => None,
        })
        .collect();
    checks.push((
        "perks: row PerkIDs are unique".to_owned(),
        unique.len() == perks.rows.len(),
    ));
    let ok = checks.iter().all(|(_, value)| *value);
    for (name, value) in checks {
        println!("{} {name}", if value { "PASS" } else { "FAIL" });
    }
    println!("selftest: {}", if ok { "OK" } else { "FAIL" });
    Ok(i32::from(!ok))
}

const USAGE: &str = r"Usage:
    everfall-pak datasheet [--json] <file|pak|entry> [max-rows]
    everfall-pak datasheet selftest";

/// Run the `datasheet` command.
pub(crate) fn run(args: &[String]) -> i32 {
    if args.is_empty() || args[0] == "selftest" {
        return match selftest() {
            Ok(code) => code,
            Err(error) => {
                eprintln!("error: {error}");
                1
            }
        };
    }
    let mut rest: Vec<String> = args.to_vec();
    let json = rest.iter().any(|arg| arg == "--json");
    rest.retain(|arg| arg != "--json");
    if rest.is_empty() {
        println!("{USAGE}");
        return 2;
    }
    let max_rows = rest
        .get(1)
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(5);
    match cmd_show(
        &rest[0],
        max_rows,
        if json {
            ShowFormat::Json
        } else {
            ShowFormat::Human
        },
    ) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error}");
            1
        }
    }
}
