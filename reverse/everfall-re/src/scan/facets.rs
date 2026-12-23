//! Client facet factories: every client facet the client builds by name, and the
//! function that builds it.
//!
//! Each class has a descriptor table in `.rdata` ending in five qwords
//! `[A][B][factory][D][E]`, where only `factory` is per class. A, B, D and E are
//! functions in `.text`, so they move with the build. To find them again: find a
//! class-name string, take the factory that loads it, find that address as a
//! qword, and read the four values around it. The name is the string the factory
//! passes to the reflection registry.

use serde::Serialize;

use crate::bytes::{contains, find_all, i32_at, u64_at};
use crate::error::{Error, Result};
use crate::pe::Pe;

/// The build the shared slots were read from.
const BUILD: &str = "30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033";
const SHARED_A: u64 = 0x1_406C_7CD0;
const SHARED_B: u64 = 0x1_416A_1F50;
const SHARED_D: u64 = 0x1_4171_B6D0;
const SHARED_E: u64 = 0x1_417A_BDD0;

/// Factories read by hand. The first one also says which section holds them.
const ANCHORS: [(&str, &[u64]); 4] = [
    (
        "PlayerPositionTrackingComponentClientFacet",
        &[0x1_42D0_0110],
    ),
    ("PositionInTheWorldComponentClientFacet", &[0x1_45C2_1B20]),
    ("PositionalTicketingComponentClientFacet", &[0x1_4260_6910]),
    (
        "GameRigidBodyComponentClientFacet",
        &[0x1_4169_9AB0, 0x1_4169_9AC0],
    ),
];
const EXPECTED_TABLES: usize = 369;
const EXPECTED_NAMES: usize = 368;
/// Bytes of a factory searched for its name.
const FACTORY_SPAN: usize = 0x500;

#[derive(Serialize)]
pub(crate) struct Facets {
    pub(crate) build_sha256: String,
    pub(crate) facets: Vec<Facet>,
}

#[derive(Serialize)]
pub(crate) struct Facet {
    table: String,
    factory: String,
    name: Option<String>,
}

/// A printable string of 6 to 110 bytes at `va`.
fn name_at(pe: &Pe, va: u64) -> Option<&str> {
    let raw = pe.read_va(va, 160);
    let body = &raw[..raw.iter().position(|&b| b == 0)?];
    let fits = (6..=110).contains(&body.len()) && body.iter().all(|b| (0x20..0x7F).contains(b));
    fits.then(|| std::str::from_utf8(body).ok()).flatten()
}

/// The name a factory passes on: the first `...ClientFacet` string it loads with
/// `lea`/`mov r64,[rip+disp32]`, else the first string.
fn factory_name(pe: &Pe, factory: u64) -> Option<String> {
    let code = pe.read_va(factory, FACTORY_SPAN);
    let strings = || {
        (0..code.len().saturating_sub(7)).filter_map(|i| {
            let is_load = matches!(code[i], 0x48 | 0x49 | 0x4C | 0x4D)
                && matches!(code[i + 1], 0x8D | 0x8B)
                && code[i + 2] & 0xC7 == 0x05;
            if !is_load {
                return None;
            }
            let displacement = i64::from(i32_at(code, i + 3)?);
            name_at(
                pe,
                (factory + i as u64 + 7).checked_add_signed(displacement)?,
            )
        })
    };
    strings()
        .find(|s| s.ends_with("ClientFacet"))
        .or_else(|| strings().next())
        .map(str::to_owned)
}

/// `(table, factory)` for every table whose tail matches.
fn tables(pe: &Pe, code: std::ops::Range<u64>) -> Vec<(u64, u64)> {
    let prefix = [SHARED_A.to_le_bytes(), SHARED_B.to_le_bytes()].concat();
    let data = pe.data();
    find_all(data, &prefix)
        .filter_map(|at| {
            let factory = u64_at(data, at + 16)?;
            let matches = code.contains(&factory)
                && u64_at(data, at + 24) == Some(SHARED_D)
                && u64_at(data, at + 32) == Some(SHARED_E);
            matches.then(|| pe.va_of(at).map(|table| (table, factory)))?
        })
        .collect()
}

pub(crate) fn scan(pe: &Pe) -> Result<Facets> {
    let probe = ANCHORS[0].1[0];
    let code = pe
        .sections
        .iter()
        .find(|s| probe >= s.va && probe - s.va < s.rsize as u64)
        .map(|s| s.va..s.va + s.rsize as u64)
        .ok_or_else(|| Error::new("no section holds the facet factories"))?;
    let mut facets: Vec<Facet> = tables(pe, code)
        .into_iter()
        .map(|(table, factory)| Facet {
            table: format!("{table:#x}"),
            factory: format!("{factory:#x}"),
            name: factory_name(pe, factory),
        })
        .collect();
    facets.sort_by(|a, b| a.factory.cmp(&b.factory));
    Ok(Facets {
        build_sha256: pe.sha256().to_owned(),
        facets,
    })
}

/// Shared table words that no longer occur, the evidence when a build moved them.
pub(crate) fn absent_words(pe: &Pe) -> Vec<u64> {
    [SHARED_A, SHARED_B, SHARED_D, SHARED_E]
        .into_iter()
        .filter(|word| !contains(pe.data(), &word.to_le_bytes()))
        .collect()
}

impl Facets {
    pub(crate) fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        if self.build_sha256 != BUILD {
            problems.push(format!(
                "build sha256 {} != {BUILD}; the table signature is build-scoped",
                self.build_sha256
            ));
        }
        let unnamed = self.facets.iter().filter(|f| f.name.is_none()).count();
        if unnamed > 0 {
            problems.push(format!("{unnamed} factories resolved no name"));
        }
        let mut names: Vec<&str> = self
            .facets
            .iter()
            .filter_map(|f| f.name.as_deref())
            .collect();
        names.sort_unstable();
        names.dedup();
        if let Some(stray) = names.iter().find(|n| !n.ends_with("ClientFacet")) {
            problems.push(format!("a name outside the client-facet family: {stray}"));
        }
        if self.facets.len() != EXPECTED_TABLES {
            problems.push(format!(
                "{} tables, expected {EXPECTED_TABLES}",
                self.facets.len()
            ));
        }
        let distinct = names.len() + usize::from(unnamed > 0);
        if distinct != EXPECTED_NAMES {
            problems.push(format!(
                "{distinct} distinct names, expected {EXPECTED_NAMES}"
            ));
        }
        for (name, factories) in ANCHORS {
            let got: Vec<&str> = self
                .facets
                .iter()
                .filter(|f| f.name.as_deref() == Some(name))
                .map(|f| f.factory.as_str())
                .collect();
            let want: Vec<String> = factories.iter().map(|va| format!("{va:#x}")).collect();
            if got != want {
                problems.push(format!("{name} -> {got:?}, expected {want:?}"));
            }
        }
        problems
    }

    pub(crate) fn summary(&self) -> String {
        let named = self.facets.iter().filter(|f| f.name.is_some()).count();
        format!("tables={} named={named}", self.facets.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pe::synthetic::{BASE, pe};

    #[test]
    fn finds_a_table_and_reads_the_factory_name() {
        // The code section must cover the first anchor address.
        let code_rva = u32::try_from(ANCHORS[0].1[0] - BASE).expect("fits") & !0xFFF;
        let factory = BASE + u64::from(code_rva) + 0x200;
        let name_rva = 0x1000_u32;
        let mut code = vec![0x90_u8; 0x1000];
        let displacement = (BASE + u64::from(name_rva)).wrapping_sub(factory + 7);
        code[0x200..0x203].copy_from_slice(&[0x48, 0x8D, 0x15]);
        code[0x203..0x207].copy_from_slice(&(displacement as i32).to_le_bytes());
        let table: Vec<u8> = [SHARED_A, SHARED_B, factory, SHARED_D, SHARED_E]
            .into_iter()
            .flat_map(u64::to_le_bytes)
            .collect();
        let pe = pe(&[
            (".rdata", name_rva, b"ThingClientFacet\0".to_vec()),
            (".data", 0x3000, table),
            (".text", code_rva, code),
        ]);
        let found = scan(&pe).expect("has the code section");
        assert_eq!(found.facets.len(), 1);
        assert_eq!(found.facets[0].table, format!("{:#x}", BASE + 0x3000));
        assert_eq!(found.facets[0].name.as_deref(), Some("ThingClientFacet"));
        assert!(absent_words(&pe).is_empty());
        assert!(!found.problems().is_empty());
    }
}
