//! Which wire types the client sends in each labelled action window. A type seen
//! only while a panel is open is a lead about that panel, not a proof.

use std::collections::HashMap;
use std::path::Path;

use serde::Serialize;

use super::tally::Tally;
use super::{INPUT_STREAM, Plan, container, event, optional_json, records, rows, typed_at};
use crate::error::{Error, Result};
use crate::json;

/// `(time stamp, wire type)` of every typed record.
fn typed_records(log: &str) -> Result<Vec<(Option<String>, u64)>> {
    let mut found = Vec::new();
    let mut seen = 0;
    for line in log.lines().filter(|l| l.contains("\"app-data\"")) {
        let Some(event) = event(line) else { continue };
        let Some(read) = event
            .raw
            .as_deref()
            .filter(|r| !r.is_empty())
            .and_then(records)
        else {
            continue;
        };
        for record in read {
            seen += 1;
            let payload = record.payload();
            if let Some((wire, _)) = container(payload).or_else(|| typed_at(payload, 0)) {
                found.push((event.ts.clone(), wire));
            }
        }
    }
    if seen == 0 {
        return Err(Error::new("no app-data records decoded from the corpus"));
    }
    Ok(found)
}

/// Wire type to name: the registration-hook table first, the adjacency table
/// only for types the first leaves unnamed. A missing file gives no names.
pub(crate) fn names(derived: &Path) -> HashMap<u64, String> {
    let mut names = HashMap::new();
    let adjacent = optional_json(&derived.join("wire-type-names.json"));
    for row in rows(&adjacent, "names") {
        if let (Some(wire), Some(name)) = (row["wire_type"].as_u64(), row["name"].as_str())
            && !name.is_empty()
        {
            names.insert(wire, name.to_owned());
        }
    }
    let verified = optional_json(&derived.join("message-names.json"));
    for row in rows(&verified, "rows") {
        let wire = row["wire"]
            .as_str()
            .and_then(|w| u64::from_str_radix(w.trim_start_matches("0x"), 16).ok());
        if let (Some(wire), Some(name)) = (wire, row["names"][0]["name"].as_str()) {
            names.insert(wire, name.to_owned());
        }
    }
    names
}

#[derive(Serialize)]
pub(crate) struct Lead {
    wire_type: String,
    name: Option<String>,
    total: usize,
    #[serde(serialize_with = "json::pairs")]
    present_in: Vec<(String, usize)>,
    absent_in: Vec<String>,
}

#[derive(Serialize)]
pub(crate) struct Analysis {
    corpus: String,
    corpus_offset: usize,
    records: usize,
    records_outside_windows: usize,
    segments: Vec<String>,
    #[serde(serialize_with = "json::pairs")]
    per_segment: Vec<(String, Ordered<usize>)>,
    #[serde(serialize_with = "json::pairs")]
    segment_names: Vec<(String, Ordered<Option<String>>)>,
    pub(crate) appeared: Vec<Lead>,
    vanished: Vec<Lead>,
    plan: serde_json::Value,
}

/// An object whose keys keep their order.
#[derive(Serialize)]
struct Ordered<V: Serialize>(#[serde(serialize_with = "json::pairs")] Vec<(String, V)>);

pub(crate) struct Options<'a> {
    pub(crate) corpus: &'a Path,
    pub(crate) offset: usize,
    /// A type seen fewer times than this is no signal.
    pub(crate) minimum: usize,
}

pub(crate) fn analyse(
    log: &str,
    plan: Plan,
    names: &HashMap<u64, String>,
    options: &Options<'_>,
) -> Result<Analysis> {
    let labels: Vec<String> = plan.segments.iter().map(|w| w.label.clone()).collect();
    let mut segments: Vec<(&str, Tally<u64>)> = Vec::new();
    for window in &plan.segments {
        if !segments.iter().any(|s| s.0 == window.label) {
            segments.push((&window.label, Tally::default()));
        }
    }
    let (mut total, mut outside) = (0, 0);
    for (ts, wire) in typed_records(log)? {
        total += 1;
        let Some(ts) = ts else { continue };
        match plan.segments.iter().find(|w| w.holds(&ts)) {
            Some(window) => {
                if let Some(segment) = segments.iter_mut().find(|s| s.0 == window.label) {
                    segment.1.add(&wire, 1);
                }
            }
            None => outside += 1,
        }
    }
    let of = |label: &str| segments.iter().find(|s| s.0 == label).map(|s| &s.1);
    let mut overall = Tally::default();
    for (_, counts) in &segments {
        for (wire, count) in counts.entries() {
            overall.add(wire, *count);
        }
    }

    let (mut appeared, mut vanished) = (Vec::new(), Vec::new());
    for (wire, count) in overall.most_common() {
        // The input stream runs in every window: it can never separate two.
        if count < options.minimum || wire == INPUT_STREAM {
            continue;
        }
        let present: Vec<(String, usize)> = segments
            .iter()
            .filter(|s| s.1.get(&wire) > 0)
            .map(|s| (s.0.to_owned(), s.1.get(&wire)))
            .collect();
        let absent: Vec<String> = labels
            .iter()
            .filter(|l| of(l).is_none_or(|c| c.get(&wire) == 0))
            .cloned()
            .collect();
        if present.is_empty() || absent.is_empty() {
            continue;
        }
        let group = if present.len() <= absent.len() {
            &mut appeared
        } else {
            &mut vanished
        };
        group.push(Lead {
            wire_type: format!("{wire:#x}"),
            name: names.get(&wire).cloned(),
            total: count,
            present_in: present,
            absent_in: absent,
        });
    }

    let per_segment = segments
        .iter()
        .map(|(label, counts)| {
            let ranked = counts.most_common().into_iter();
            let ranked = ranked.map(|(w, c)| (format!("{w:#x}"), c));
            ((*label).to_owned(), Ordered(ranked.collect()))
        })
        .collect();
    let segment_names = segments
        .iter()
        .map(|(label, counts)| {
            let seen = counts.entries().iter();
            let pairs = seen.map(|(w, _)| (format!("{w:#x}"), names.get(w).cloned()));
            ((*label).to_owned(), Ordered(pairs.collect()))
        })
        .collect();
    Ok(Analysis {
        corpus: options
            .corpus
            .components()
            .collect::<std::path::PathBuf>()
            .display()
            .to_string(),
        corpus_offset: options.offset,
        records: total,
        records_outside_windows: outside,
        segments: labels,
        per_segment,
        segment_names,
        appeared,
        vanished,
        plan: plan.plan,
    })
}

impl Analysis {
    pub(crate) fn print(&self) {
        println!(
            "{} records; windows cover {}, {} outside",
            self.records,
            self.records - self.records_outside_windows,
            self.records_outside_windows
        );
        println!("\nper segment:");
        for label in &self.segments {
            let Some((_, counts)) = self.per_segment.iter().find(|s| &s.0 == label) else {
                continue;
            };
            let top: Vec<String> = counts
                .0
                .iter()
                .take(6)
                .map(|(w, c)| format!("{w}x{c}"))
                .collect();
            let sum: usize = counts.0.iter().map(|c| c.1).sum();
            println!("  {label:22} {sum:6} records   {}", top.join(", "));
        }
        let line = |lead: &Lead| {
            let name = lead.name.as_ref().map_or_default(|n| format!("  {n}"));
            let present: Vec<String> = lead
                .present_in
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect();
            println!(
                "  {:>8}{name}\n           total {:5}   present: {}\n           absent in: {}",
                lead.wire_type,
                lead.total,
                present.join(", "),
                lead.absent_in.join(", ")
            );
        };
        println!(
            "\ntypes that APPEAR only in some windows ({}) -- the leads:",
            self.appeared.len()
        );
        if self.appeared.is_empty() {
            println!("   none. Every type seen is either always on or too rare to judge.");
        }
        self.appeared.iter().for_each(line);
        println!(
            "\ntypes that VANISH in some windows ({}):",
            self.vanished.len()
        );
        self.vanished.iter().for_each(line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wirelog::synthetic::{contained, line, typed};

    #[test]
    fn a_type_of_one_window_is_a_lead_and_the_input_stream_never_is() {
        let input = contained(INPUT_STREAM, b"", 2);
        let log = [
            line("1", &[(1, input.clone()), (0, typed(9, b""))]),
            line("2", &[(0, typed(9, b"")), (0, typed(7, b""))]),
            line("3", &[(0, typed(7, b""))]),
            line("9", &[(0, typed(7, b""))]),
        ]
        .join("\n");
        let plan: Plan = serde_json::from_str(
            r#"{"segments":[{"label":"open","start":"1","end":"1"},
                {"label":"idle","start":"2","end":"2"},{"label":"walk","start":"3","end":"3"}]}"#,
        )
        .expect("plan");
        let names = HashMap::from([(9, "Nine".to_owned())]);
        let options = Options {
            corpus: Path::new("log"),
            offset: 0,
            minimum: 1,
        };
        let found = analyse(&log, plan, &names, &options).expect("analyses");
        assert_eq!((found.records, found.records_outside_windows), (6, 1));
        let types = |leads: &[Lead]| {
            leads
                .iter()
                .map(|l| l.wire_type.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(types(&found.vanished), ["0x9", "0x7"]);
        assert!(found.appeared.is_empty());
    }
}
