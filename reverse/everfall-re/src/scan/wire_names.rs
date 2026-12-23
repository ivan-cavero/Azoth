//! A name for every wire type, from the printable run before its GUID in the
//! image, with the AZ type registry as a second source.
//!
//! This pairing is a heuristic and is known to disagree with `message-names`
//! (research/findings/2026-10-28-wire-label-audit.md). The rules below each fix a
//! measured misnaming on 1.460 (`30fe6461`):
//! - nearest run wins, never the longest (wire 726 became a cvar name);
//! - `{GUID}` in between belongs to the same descriptor, a plain GUID is another
//!   descriptor, so there is no adjacent name (wire 449 took slot 121's name);
//! - a run cut by the 0x100 window or by the 110-byte cap is a fragment (`cc8a`);
//! - GUIDs occur in both cases (slots 121 and 6792 are upper case);
//! - one name belongs to one GUID, the first (wires 2637 and 1458);
//! - a name has two lower-case letters in a row (`p<WF`, `F)@` are noise).

use std::collections::HashMap;

use serde::Serialize;

use crate::bytes::{GUID_LEN, braced_guid_at, find_all, guid_at, latin1};
use crate::pe::Pe;
use crate::typeindex;

/// The build whose anchors were verified by hand.
const BUILD: &str = "30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033";
/// Fewer names than this is a broken rule, not a new build.
const MIN_NAMED: usize = 1500;
const ANCHORS: [(usize, &str); 8] = [
    (349, "PingMsg"),
    (726, "StartMovementCommunicationMsg"),
    (739, "AckMovementMsg"),
    (740, "CommitMovementMsg"),
    (
        1589,
        "ActionListComponentServerFacet_ReceiveInputFromClient",
    ),
    (4216, "ReceivePlayerPositionClientMsg"),
    (4246, "TimeComponentClientFacet_SyncTimeChange"),
    (4247, "TimeComponentClientFacet_SyncDayPhase"),
];
/// How far before a GUID its name is looked for.
const WINDOW: usize = 0x100;
/// Longest run taken as one piece.
const RUN_CAP: usize = 110;

#[derive(Serialize)]
pub(crate) struct Table {
    pub(crate) build_sha256: String,
    pub(crate) wire_types: usize,
    pub(crate) named: usize,
    pub(crate) names: Vec<Row>,
    ambiguous_names: usize,
}

#[derive(Serialize)]
pub(crate) struct Row {
    wire_type: usize,
    guid: String,
    pub(crate) name: Option<String>,
    source: Option<&'static str>,
}

/// An identifier with a lower-case word in it and mostly letters and digits.
pub(crate) fn looks_like_a_name(text: &str) -> bool {
    let bytes = text.as_bytes();
    let shaped = bytes.len() >= 3
        && (bytes[0].is_ascii_alphabetic() || bytes[0] == b'_')
        && bytes
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || b"_:.<>".contains(&b));
    let word = bytes
        .windows(2)
        .any(|w| w.iter().all(u8::is_ascii_lowercase));
    let plain = bytes
        .iter()
        .filter(|&&b| b.is_ascii_alphanumeric() || b == b'_')
        .count();
    shaped && word && plain * 4 >= bytes.len() * 3
}

fn printable(b: u8) -> bool {
    (0x20..=0x7E).contains(&b)
}

/// The name before a GUID: the closest whole run that is not another
/// descriptor's GUID.
fn name_before(data: &[u8], guid: usize) -> Option<String> {
    let start = guid.saturating_sub(WINDOW);
    let window = &data[start..guid];
    let end = window.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
    let body = &window[..end];

    let mut runs = Vec::new();
    let mut at = 0;
    while at < body.len() {
        let length = body[at..]
            .iter()
            .take(RUN_CAP)
            .take_while(|&&b| printable(b))
            .count();
        if length >= 3 {
            runs.push(at..at + length);
            at += length;
        } else {
            at += length + 1;
        }
    }
    for run in runs.into_iter().rev() {
        let clipped = start > 0 && run.start == 0;
        let continues = (run.start > 0 && printable(body[run.start - 1]))
            || body.get(run.end).is_some_and(|&b| printable(b));
        if clipped || continues {
            continue;
        }
        let text = &body[run.clone()];
        if text.len() == GUID_LEN && guid_at(text, 0) {
            if braced_guid_at(body, run.start.wrapping_sub(1)) {
                continue;
            }
            return None;
        }
        let text = latin1(text);
        if looks_like_a_name(&text) {
            return Some(text);
        }
    }
    None
}

/// Lower-case GUID to the name next to it, and how many later claims on a
/// taken name were refused.
fn adjacent_names(data: &[u8]) -> (HashMap<String, String>, usize) {
    let mut by_guid = HashMap::new();
    let mut claimed: HashMap<String, String> = HashMap::new();
    let mut refused = 0;
    let mut next = 0;
    // Every dashed GUID has its first dash 8 bytes in.
    for dash in find_all(data, b"-") {
        let Some(at) = dash.checked_sub(8) else {
            continue;
        };
        if at < next || !guid_at(data, at) {
            continue;
        }
        next = at + GUID_LEN;
        let raw = &data[at..next];
        let guid = latin1(raw).to_ascii_lowercase();
        // The all-zero GUID is padding, never a registration.
        if guid == "00000000-0000-0000-0000-000000000000" {
            continue;
        }
        // Upper case inside braces is part of another descriptor's text; lower
        // case inside braces is how some types register.
        if braced_guid_at(data, at.wrapping_sub(1)) && raw != guid.as_bytes() {
            continue;
        }
        let Some(name) = name_before(data, at) else {
            continue;
        };
        if claimed.get(&name).is_some_and(|owner| *owner != guid) {
            refused += 1;
            continue;
        }
        claimed.insert(name.clone(), guid.clone());
        by_guid.entry(guid).or_insert(name);
    }
    (by_guid, refused)
}

/// `registry` is `(guid, name)` from the AZ type registry, the second source.
pub(crate) fn scan(pe: &Pe, table: &[String], registry: &[(String, String)]) -> Table {
    let (adjacent, ambiguous_names) = adjacent_names(pe.data());
    let mut fallback: HashMap<String, &str> = HashMap::new();
    for (guid, name) in registry {
        fallback.entry(guid.to_ascii_lowercase()).or_insert(name);
    }
    let names: Vec<Row> = table
        .iter()
        .enumerate()
        .map(|(wire_type, bare)| {
            let guid = typeindex::dashed(bare);
            let (name, source) = if let Some(name) = adjacent.get(&guid) {
                (Some(name.clone()), Some("rdata"))
            } else {
                match fallback.get(&guid).filter(|n| looks_like_a_name(n)) {
                    Some(name) => (Some((*name).to_owned()), Some("az-registry")),
                    None => (None, None),
                }
            };
            Row {
                wire_type,
                guid,
                name,
                source,
            }
        })
        .collect();
    Table {
        build_sha256: pe.sha256().to_owned(),
        wire_types: names.len(),
        named: names.iter().filter(|r| r.name.is_some()).count(),
        names,
        ambiguous_names,
    }
}

impl Table {
    pub(crate) fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        if self.build_sha256 != BUILD {
            problems.push(format!(
                "build sha256 {} != {BUILD}; the GUID strings are build-scoped",
                self.build_sha256
            ));
        }
        for (wire, want) in ANCHORS {
            let got = self.names.get(wire).and_then(|r| r.name.as_deref());
            if got != Some(want) {
                problems.push(format!("wire {wire} -> {got:?}, expected {want:?}"));
            }
        }
        if self.named < MIN_NAMED {
            problems.push(format!(
                "only {} of {} wire types named; the adjacency rule is probably wrong",
                self.named, self.wire_types
            ));
        }
        problems
    }

    pub(crate) fn summary(&self) -> String {
        format!("wire types {}, named {}", self.wire_types, self.named)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pe::synthetic::pe;

    #[test]
    fn the_committed_table_answers_for_every_anchor() {
        let text = include_str!("../../../../research/derived/wire-type-names.json");
        let table: serde_json::Value = serde_json::from_str(text).expect("json");
        assert_eq!(table["build_sha256"], BUILD);
        let rows = table["names"].as_array().expect("rows");
        for (wire, want) in ANCHORS {
            let row = rows.iter().find(|row| row["wire_type"] == wire);
            assert_eq!(row.expect("anchor row")["name"], want, "wire {wire}");
        }
    }

    const A: &str = "0bcab3ac-6abb-4462-9253-44565e6bd8d8";
    const B: &str = "0e0edeca-8336-45fd-9c33-052d2fb23b4e";
    const C: &str = "0c1f07a3-01d4-426f-b853-3b2ff9979913";
    const UPPER: &str = "96C829CE-DFBC-4E5A-9F55-5B0C96DC0000";

    fn names(image: String, guids: &[&str]) -> (Vec<Option<String>>, usize) {
        let table: Vec<String> = guids.iter().map(|g| typeindex::bare(g)).collect();
        let found = scan(&pe(&[(".rdata", 0x1000, image.into_bytes())]), &table, &[]);
        (
            found.names.into_iter().map(|r| r.name).collect(),
            found.ambiguous_names,
        )
    }

    #[test]
    fn a_braced_guid_is_skipped_and_a_plain_one_stops_the_search() {
        let image = format!(
            "\0PingMsg\0{{85C7E01E-0000-0000-0000-000000000000}}\0\0{A}\0AddThing\0{UPPER}\0{B}\0"
        );
        let (got, _) = names(image, &[A, B, UPPER]);
        assert_eq!(got, [Some("PingMsg".into()), None, Some("AddThing".into())]);
    }

    #[test]
    fn one_name_belongs_to_the_first_guid() {
        let image = format!("\0UpdateTracked\0{A}\0\0\0\0UpdateTracked\0{C}\0");
        let (got, refused) = names(image, &[A, C]);
        assert_eq!(got, [Some("UpdateTracked".into()), None]);
        assert_eq!(refused, 1);
    }

    #[test]
    fn a_run_cut_by_the_window_is_not_a_name() {
        let image = format!("\0{}\0{}{A}\0", "a".repeat(40), "\0".repeat(WINDOW - 8));
        assert_eq!(names(image, &[A]).0, [None]);
    }

    #[test]
    fn noise_is_not_a_name() {
        for noise in ["p<WF", "F)@", "AB", "9lives"] {
            assert!(!looks_like_a_name(noise), "{noise}");
        }
        assert!(looks_like_a_name("AOI.PlayerCountInGrid"));
    }
}
