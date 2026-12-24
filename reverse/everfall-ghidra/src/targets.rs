//! Which functions a target names. Every answer is an exact `.pdata` range.

use std::fmt;
use std::path::Path;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::bytes::i32_at;
use crate::error::{Error, Result, read};
use crate::pe::Pe;

/// A target as the campaign manifest writes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Target {
    /// A name in `research/atlas/client-functions.json`.
    Symbol(String),
    /// Any address inside a function.
    Va(String),
    /// Every function that calls this address directly.
    CallersOf(String),
    /// Every function that overlaps `START-END`.
    Range(String),
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Symbol(name) => write!(f, "symbol {name}"),
            Self::Va(va) => write!(f, "address {va}"),
            Self::CallersOf(va) => write!(f, "callers of {va}"),
            Self::Range(range) => write!(f, "range {range}"),
        }
    }
}

/// Addresses from `start` up to `end`, written `START-END` in hexadecimal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub(crate) struct Range {
    pub(crate) start: u64,
    pub(crate) end: u64,
}

impl fmt::Display for Range {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:x}-{:x}", self.start, self.end)
    }
}

impl FromStr for Range {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self> {
        let (start, end) = text
            .split_once('-')
            .ok_or_else(|| Error::new(format!("{text} is not START-END")))?;
        let (start, end) = (address(start)?, address(end)?);
        if start >= end {
            return Err(Error::new(format!("{text} is empty")));
        }
        Ok(Self { start, end })
    }
}

impl TryFrom<String> for Range {
    type Error = Error;

    fn try_from(text: String) -> Result<Self> {
        text.parse()
    }
}

impl From<Range> for String {
    fn from(range: Range) -> Self {
        range.to_string()
    }
}

fn address(text: &str) -> Result<u64> {
    let text = text.trim();
    let digits = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .unwrap_or(text);
    u64::from_str_radix(digits, 16)
        .map_err(|_| Error::new(format!("{text} is not a hexadecimal address")))
}

pub(crate) fn load_symbols(repository: &Path) -> Result<Value> {
    let file = repository.join("research/atlas/client-functions.json");
    Ok(serde_json::from_slice(&read(&file)?)?)
}

/// Every function of the executable, once, with its largest end.
pub(crate) fn functions(pe: &Pe) -> Result<Vec<Range>> {
    let mut merged: Vec<Range> = Vec::new();
    for &(start, end) in pe.functions()? {
        match merged.last_mut() {
            Some(last) if last.start == start => last.end = last.end.max(end),
            _ => merged.push(Range { start, end }),
        }
    }
    Ok(merged)
}

/// The functions a target names, none when its address is not in a function.
pub(crate) fn resolve(pe: &Pe, symbols: &Value, target: &Target) -> Result<Vec<Range>> {
    let at = |va| -> Result<Vec<Range>> {
        let found = pe.function_at(va)?;
        Ok(found
            .map(|(start, end)| Range { start, end })
            .into_iter()
            .collect())
    };
    match target {
        Target::Va(va) => at(address(va)?),
        Target::Symbol(name) => {
            let va = symbols
                .get(name)
                .and_then(|entry| entry.get("va")?.as_str())
                .ok_or_else(|| {
                    Error::new(format!(
                        "{name} has no address in research/atlas/client-functions.json"
                    ))
                })?;
            // Some records hold a range; its start names the function.
            at(address(va.split('-').next().unwrap_or(va))?)
        }
        Target::CallersOf(va) => callers(pe, address(va)?),
        Target::Range(range) => {
            let wanted: Range = range.parse()?;
            let mut hits = functions(pe)?;
            hits.retain(|f| f.start < wanted.end && f.end > wanted.start);
            // Code without unwind data is still worth asking Ghidra for.
            Ok(if hits.is_empty() { vec![wanted] } else { hits })
        }
    }
}

/// Functions with a direct `call` to `target`, in address order.
fn callers(pe: &Pe, target: u64) -> Result<Vec<Range>> {
    const CALL: u8 = 0xE8;
    const CALL_LEN: u64 = 5;
    let text = pe.section(".text")?;
    let code = pe.bytes_of(text);
    let mut found: Vec<Range> = Vec::new();
    for (offset, _) in code.iter().enumerate().filter(|&(_, &byte)| byte == CALL) {
        let site = text.va + offset as u64;
        let Some(distance) = i32_at(code, offset + 1) else {
            break;
        };
        if (site + CALL_LEN).wrapping_add_signed(i64::from(distance)) != target {
            continue;
        }
        if let Some((start, end)) = pe.function_at(site)? {
            let caller = Range { start, end };
            if !found.contains(&caller) {
                found.push(caller);
            }
        }
    }
    Ok(found)
}

#[cfg(test)]
#[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
mod tests {
    use super::*;
    use crate::pe::synthetic::{BASE, pe};

    /// Two functions, 0x1000-0x1010 and 0x1010-0x1030. The second calls the first.
    fn client() -> Pe {
        let mut code = vec![0x90; 0x40];
        code[0x18] = 0xE8;
        code[0x19..0x1D].copy_from_slice(&(-0x1D_i32).to_le_bytes());
        let pdata = [
            [0x1000_u32, 0x1010, 0],
            [0x1010, 0x1020, 0],
            [0x1010, 0x1030, 0],
        ];
        let pdata = pdata.iter().flatten().flat_map(|v| v.to_le_bytes());
        pe(&[(".text", 0x1000, code), (".pdata", 0x2000, pdata.collect())])
    }

    fn range(start: u64, end: u64) -> Range {
        Range {
            start: BASE + start,
            end: BASE + end,
        }
    }

    #[test]
    fn a_repeated_function_keeps_its_largest_end() -> Result<()> {
        let found = functions(&client())?;
        assert_eq!(found, [range(0x1000, 0x1010), range(0x1010, 0x1030)]);
        Ok(())
    }

    #[test]
    fn targets_name_whole_functions() -> Result<()> {
        let pe = client();
        let symbols = serde_json::json!({"first": {"va": format!("0x{:x}-0x1", BASE + 0x1004)}});
        let ask = |target| resolve(&pe, &symbols, &target);
        let hex = |rva: u64| format!("0x{:x}", BASE + rva);
        let first = [range(0x1000, 0x1010)];

        assert_eq!(ask(Target::Va(hex(0x1008)))?, first);
        assert_eq!(ask(Target::Symbol("first".to_owned()))?, first);
        assert!(ask(Target::Symbol("absent".to_owned())).is_err());
        assert_eq!(ask(Target::Va(hex(0x1038)))?, []);

        let calling = ask(Target::CallersOf(hex(0x1000)))?;
        assert_eq!(calling.len(), 1);
        assert_eq!(calling[0].start, BASE + 0x1010);

        let across = format!("{}-{}", hex(0x100F), hex(0x1011));
        assert_eq!(ask(Target::Range(across))?.len(), 2);
        let outside = range(0x1034, 0x1038);
        assert_eq!(ask(Target::Range(outside.to_string()))?, [outside]);
        Ok(())
    }

    #[test]
    fn a_range_is_two_addresses_in_order() {
        assert!(
            "0x10-20"
                .parse::<Range>()
                .is_ok_and(|r| r.to_string() == "10-20")
        );
        for wrong in ["10", "20-10", "10-10", "x-y"] {
            assert!(wrong.parse::<Range>().is_err(), "{wrong}");
        }
    }
}
