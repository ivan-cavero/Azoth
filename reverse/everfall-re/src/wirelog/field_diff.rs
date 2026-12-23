//! Candidate field boundaries: which byte offsets of one wire type ever change.
//!
//! Boundaries only, never names. A captured replay is useless here, its bodies
//! are identical by construction; use a corpus that varies.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::tally::Tally;
use super::{INPUT_STREAM, Plan, Window, container, event, list, records, server_log, typed_at};
use crate::error::{Error, Result, write};
use crate::json;

/// Every body of type `want` in the log, with its line's time stamp.
///
/// A channel-1 container counts only for the input stream. Otherwise the typed
/// marker is at 0 for a server record and at 24 for a client one.
fn bodies(log: &str, want: u64) -> Result<Vec<(Option<String>, Vec<u8>)>> {
    if server_log::matches(log) {
        return server_bodies(log, want);
    }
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
            let payload = record.payload();
            seen += 1;
            let body = match container(payload) {
                Some((INPUT_STREAM, at)) => (want == INPUT_STREAM).then_some(at),
                _ => [0, super::MARKER]
                    .into_iter()
                    .find_map(|at| typed_at(payload, at))
                    .and_then(|(wire, at)| (wire == want).then_some(at)),
            };
            if let Some(at) = body {
                found.push((event.ts.clone(), payload[at..].to_vec()));
            }
        }
    }
    if seen == 0 {
        return Err(Error::new("no app-data records decoded from the corpus"));
    }
    Ok(found)
}

/// The input bodies of an `everfall-worldd` log: one per logged shape.
fn server_bodies(log: &str, want: u64) -> Result<Vec<(Option<String>, Vec<u8>)>> {
    if want != INPUT_STREAM {
        return Err(server_log::no_bytes(want));
    }
    let payloads = server_log::input_payloads(log)?;
    let found: Vec<_> = payloads
        .whole
        .into_iter()
        .filter_map(|(ts, payload)| {
            let (wire, at) = container(&payload)?;
            (wire == want).then(|| (Some(ts), payload[at..].to_vec()))
        })
        .collect();
    println!(
        "everfall-worldd log: {} input bodies, one per new (length, marker, samples) shape and \
         not one per record; {} cut lines left out. A value held here may still change in \
         records that were not printed.",
        found.len(),
        payloads.cut
    );
    Ok(found)
}

type Segment<'a> = (&'a str, Vec<&'a [u8]>);
/// The segments of one width, with their bodies.
type Group<'a> = Vec<(&'a str, &'a [&'a [u8]])>;
/// One body width: the width, its segment labels and what differs between them.
type Compared = (usize, Vec<String>, Vec<Differing>);

#[derive(Serialize)]
struct Column {
    off: usize,
    distinct: usize,
    varies: bool,
    absent: usize,
    top: Vec<(u8, usize)>,
}

/// Per offset. A short body counts as absent; padding would invent bytes.
fn variability(bodies: &[&[u8]]) -> Vec<Column> {
    let longest = bodies.iter().map(|b| b.len()).max().unwrap_or(0);
    (0..longest)
        .map(|off| {
            let mut values = Tally::default();
            let mut absent = 0;
            for body in bodies {
                match body.get(off) {
                    Some(value) => values.add(value, 1),
                    None => absent += 1,
                }
            }
            let distinct = values.entries().len();
            let mut top = values.most_common();
            top.truncate(4);
            Column {
                off,
                distinct,
                varies: distinct > 1,
                absent,
                top,
            }
        })
        .collect()
}

/// `(first, last, varies)` of each stretch with the same variability.
fn runs(columns: &[Column]) -> Vec<(usize, usize, bool)> {
    let mut out: Vec<(usize, usize, bool)> = Vec::new();
    for column in columns {
        match out.last_mut() {
            Some(run) if run.2 == column.varies => run.1 = column.off,
            _ => out.push((column.off, column.off, column.varies)),
        }
    }
    out
}

fn lengths<'a>(bodies: impl IntoIterator<Item = &'a [u8]>) -> Vec<usize> {
    let mut lengths: Vec<usize> = bodies.into_iter().map(<[u8]>::len).collect();
    lengths.sort_unstable();
    lengths.dedup();
    lengths
}

struct Differing {
    off: usize,
    /// Per segment that held one value: its label and that value.
    values: Vec<(String, u8)>,
    /// Per segment in `values`: its label and how many bodies held that value.
    samples: Vec<(String, usize)>,
}

#[derive(Serialize)]
struct DifferingJson<'a> {
    off: usize,
    #[serde(serialize_with = "json::pairs")]
    values: &'a [(String, u8)],
    #[serde(serialize_with = "json::pairs")]
    samples: &'a [(String, usize)],
}

/// Offsets steady inside every segment but different between segments: constancy
/// alone would flag every tag byte, difference alone every noisy one.
fn differing(segments: &[(String, usize, Vec<Column>)]) -> Vec<Differing> {
    if segments.len() < 2 {
        return Vec::new();
    }
    let width = segments.iter().map(|(_, _, c)| c.len()).max().unwrap_or(0);
    (0..width)
        .filter_map(|off| {
            let steady: Vec<(&String, u8, usize)> = segments
                .iter()
                .filter_map(|(label, bodies, columns)| {
                    let column = columns.get(off)?;
                    let held = column.absent == 0 && !column.varies;
                    held.then(|| (label, column.top[0].0, *bodies))
                })
                .collect();
            let changes = steady.len() >= 2 && steady.iter().any(|s| s.1 != steady[0].1);
            changes.then(|| Differing {
                off,
                values: steady.iter().map(|s| (s.0.clone(), s.1)).collect(),
                samples: steady.iter().map(|s| (s.0.clone(), s.2)).collect(),
            })
        })
        .collect()
}

pub(crate) struct Options {
    pub(crate) wire: u64,
    pub(crate) min_samples: usize,
    pub(crate) max_samples: usize,
    pub(crate) length: Option<usize>,
    pub(crate) out: Option<PathBuf>,
}

#[derive(Serialize)]
struct Map<'a> {
    #[serde(rename = "type")]
    wire: String,
    bodies: usize,
    distinct: usize,
    runs: &'a [(usize, usize, bool)],
    lengths: &'a [usize],
    columns: &'a [Column],
}

/// Report on all bodies, or per labelled segment when `plan` is given.
pub(crate) fn run(log: &str, plan: Option<&Plan>, options: &Options) -> Result<()> {
    let wire = options.wire;
    let all = bodies(log, wire)?;
    let capped = &all[..all.len().min(options.max_samples)];
    if capped.len() < options.min_samples.max(1) {
        return Err(Error::new(format!(
            "only {} bodies of type {wire:#x} found (need {})",
            capped.len(),
            options.min_samples
        )));
    }
    if let Some(plan) = plan {
        return by_segment(&all, &plan.segments, options);
    }
    let mut chosen: Vec<&[u8]> = capped.iter().map(|(_, b)| b.as_slice()).collect();
    if let Some(length) = options.length {
        let before = chosen.len();
        chosen.retain(|b| b.len() == length);
        if chosen.is_empty() {
            return Err(Error::new(format!(
                "no bodies of exactly {length} bytes (had {before} of other lengths)"
            )));
        }
        println!(
            "filtered to {length} bytes: {} of {before} bodies",
            chosen.len()
        );
    }
    let mut distinct = chosen.clone();
    distinct.sort_unstable();
    distinct.dedup();
    let columns = variability(&chosen);
    let found = runs(&columns);
    let lengths = lengths(chosen.iter().copied());
    println!(
        "type {wire:#x}: {} bodies, {} distinct, lengths {}",
        chosen.len(),
        distinct.len(),
        list(&lengths)
    );
    if distinct.len() < 2 {
        println!(
            "\nALL BODIES IDENTICAL. There is nothing to differentiate: this corpus carries \
             one value per offset, which is what a replayed capture looks like."
        );
        return Ok(());
    }
    let count = |varies| columns.iter().filter(|c| c.varies == varies).count();
    println!(
        "offsets: {} constant, {} varying\n",
        count(false),
        count(true)
    );
    println!("runs (start..end, varies?):");
    for &(start, end, varies) in &found {
        let flag = if varies { "VARIES" } else { "const " };
        let sample = if varies {
            let values: Vec<String> = columns[start]
                .top
                .iter()
                .take(3)
                .map(|(value, count)| format!("{value:#04x}x{count}"))
                .collect();
            format!("  e.g. {}", values.join(", "))
        } else {
            String::new()
        };
        println!(
            "  0x{start:03x}..0x{end:03x}  {:3}d  {flag}{sample}",
            end - start + 1
        );
    }
    if let Some(out) = &options.out {
        let map = Map {
            wire: format!("{wire:#x}"),
            bodies: chosen.len(),
            distinct: distinct.len(),
            runs: &found,
            lengths: &lengths,
            columns: &columns,
        };
        write(out, &json::render(&map, 1)?)?;
        println!("\nwrote {}", out.display());
    }
    Ok(())
}

#[derive(Serialize)]
struct Block<'a> {
    body_width: usize,
    segments: &'a [String],
    differing: &'a [DifferingJson<'a>],
}

#[derive(Serialize)]
struct Report<'a> {
    #[serde(rename = "type")]
    wire: String,
    widths: Vec<Block<'a>>,
    mixed_widths: bool,
    // Repeated at the top when there is one width, as older readers expect.
    #[serde(skip_serializing_if = "Option::is_none")]
    segments: Option<&'a [String]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    body_width: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    differing: Option<&'a [DifferingJson<'a>]>,
}

/// Bodies of each labelled segment, printed as they are attributed.
fn attribute<'a>(
    all: &'a [(Option<String>, Vec<u8>)],
    windows: &'a [Window],
    wire: u64,
) -> Vec<Segment<'a>> {
    let mut segments: Vec<Segment<'a>> = Vec::new();
    for window in windows {
        if !segments.iter().any(|(label, _)| *label == window.label) {
            segments.push((window.label.as_str(), Vec::new()));
        }
    }
    let mut total = 0;
    for (ts, body) in all {
        let Some(ts) = ts else { continue };
        total += 1;
        if let Some(window) = windows.iter().find(|w| w.holds(ts))
            && let Some(segment) = segments.iter_mut().find(|s| s.0 == window.label)
        {
            segment.1.push(body);
        }
    }
    println!("type {wire:#x}: {total} bodies total, attributed to segments:");
    for window in windows {
        let bodies = segments
            .iter()
            .find(|s| s.0 == window.label)
            .map_or(&[][..], |s| &s.1);
        let mut sizes = lengths(bodies.iter().copied());
        sizes.truncate(6);
        println!(
            "  {:18} {:5} bodies   lengths {}",
            window.label,
            bodies.len(),
            list(sizes)
        );
    }

    segments
}

/// Bodies are compared per width only: a longer body inserts bytes, so the same
/// offset is another field (idle 283 against panel-open 298 showed 133 false ones).
fn by_segment(
    all: &[(Option<String>, Vec<u8>)],
    windows: &[Window],
    options: &Options,
) -> Result<()> {
    let wire = options.wire;
    let segments = attribute(all, windows, wire);
    let mut widths: BTreeMap<usize, Group<'_>> = BTreeMap::new();
    let mut skipped = Vec::new();
    for (label, bodies) in &segments {
        if bodies.len() >= 2 && lengths(bodies.iter().copied()).len() == 1 {
            widths
                .entry(bodies[0].len())
                .or_default()
                .push((label, bodies));
        } else {
            skipped.push(*label);
        }
    }
    if !widths.values().any(|group| group.len() >= 2) {
        return Err(Error::new(format!(
            "need at least two segments of the SAME body width, each with >=2 bodies; widths \
             present: {}; skipped: {}. Segments of different widths are never compared.",
            list(widths.keys()),
            list(&skipped)
        )));
    }
    if !skipped.is_empty() {
        let quoted = skipped.iter().map(|s| format!("'{s}'"));
        println!(
            "\nskipped (too few bodies or mixed lengths): {}",
            list(quoted)
        );
    }
    if widths.len() > 1 {
        println!(
            "\n{} distinct body widths present {}: each group is compared on its own.",
            widths.len(),
            list(widths.keys())
        );
    }

    let mut blocks: Vec<Compared> = Vec::new();
    for (&width, group) in widths.iter().filter(|(_, group)| group.len() >= 2) {
        let columns: Vec<(String, usize, Vec<Column>)> = group
            .iter()
            .map(|&(label, bodies)| (label.to_owned(), bodies.len(), variability(bodies)))
            .collect();
        let found = differing(&columns);
        let mut labels: Vec<String> = columns.into_iter().map(|c| c.0).collect();
        labels.sort_unstable();
        let quoted = labels.iter().map(|s| format!("'{s}'"));
        println!("\nsegments compared: {}   body width {width}", list(quoted));
        println!(
            "offsets steady within every segment but differing between them: {}",
            found.len()
        );
        if found.is_empty() {
            println!(
                "  none. Either the actions had no effect on this type, or the segments were \
                 too short to separate motion noise from a held value."
            );
        }
        for entry in &found {
            let values: Vec<String> = entry
                .values
                .iter()
                .map(|(label, value)| format!("{label}={value:#04x}"))
                .collect();
            println!("  0x{:03x}  {}", entry.off, values.join(", "));
        }
        blocks.push((width, labels, found));
    }

    if let Some(out) = &options.out {
        write_report(out, wire, &blocks, widths.len())?;
    }
    Ok(())
}

fn write_report(out: &Path, wire: u64, blocks: &[Compared], widths: usize) -> Result<()> {
    let rendered: Vec<Vec<DifferingJson<'_>>> = blocks
        .iter()
        .map(|(_, _, found)| {
            found
                .iter()
                .map(|d| DifferingJson {
                    off: d.off,
                    values: &d.values,
                    samples: &d.samples,
                })
                .collect()
        })
        .collect();
    let single = (blocks.len() == 1).then(|| (&blocks[0], &rendered[0]));
    let report = Report {
        wire: format!("{wire:#x}"),
        widths: blocks
            .iter()
            .zip(&rendered)
            .map(|((width, labels, _), differing)| Block {
                body_width: *width,
                segments: labels,
                differing,
            })
            .collect(),
        mixed_widths: widths > 1,
        segments: single.map(|(block, _)| block.1.as_slice()),
        body_width: single.map(|(block, _)| block.0),
        differing: single.map(|(_, differing)| differing.as_slice()),
    };
    write(out, &json::render(&report, 1)?)?;
    println!("\nwrote {}", out.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wirelog::synthetic::{contained, line, typed};

    #[test]
    fn takes_bodies_from_each_record_form() {
        let log = [
            line(
                "a",
                &[
                    (1, contained(INPUT_STREAM, b"in", 0)),
                    (0, typed(5, b"server")),
                ],
            ),
            line("b", &[(0, contained(5, b"client", 0))]),
        ]
        .join("\n");
        let of = |want| -> Vec<Vec<u8>> {
            bodies(&log, want)
                .expect("decodes")
                .into_iter()
                .map(|b| b.1)
                .collect()
        };
        assert_eq!(of(INPUT_STREAM), [b"in".to_vec()]);
        assert_eq!(of(5), [b"server".to_vec(), b"client".to_vec()]);
        assert!(bodies("nothing", 5).is_err());
    }

    #[test]
    fn takes_input_bodies_from_a_server_log_and_refuses_other_types() {
        let hex = crate::bytes::hex(&contained(INPUT_STREAM, b"in", 0));
        let log = format!(
            "[2026-12-23T22:32:46.5Z] input: payload channel=1 type=0x635 state=idle len=29 \
             hex={hex} (peer 127.0.0.1:27000)"
        );
        assert_eq!(
            bodies(&log, INPUT_STREAM).expect("reads"),
            [(Some("2026-12-23T22:32:46Z".to_owned()), b"in".to_vec())]
        );
        let refused = bodies(&log, 5).expect_err("no bytes").to_string();
        assert!(refused.contains("inbound record:"), "{refused}");
    }

    #[test]
    fn a_short_body_is_absent_not_zero() {
        let columns = variability(&[&[7, 1], &[7, 2], &[7]]);
        assert_eq!((columns[0].varies, columns[0].absent), (false, 0));
        assert_eq!((columns[1].distinct, columns[1].absent), (2, 1));
        assert_eq!(runs(&columns), [(0, 0, false), (1, 1, true)]);
    }

    #[test]
    fn reports_only_offsets_steady_inside_and_different_between() {
        let segment =
            |label: &str, bodies: &[&[u8]]| (label.to_owned(), bodies.len(), variability(bodies));
        let found = differing(&[
            segment("idle", &[&[1, 9, 0], &[1, 9, 1]]),
            segment("open", &[&[1, 8, 0], &[1, 8, 0], &[1, 8, 0]]),
        ]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].off, 1);
        assert_eq!(
            found[0].values,
            [("idle".to_owned(), 9), ("open".to_owned(), 8)]
        );
        // Bodies per segment, not the three columns each one has.
        assert_eq!(
            found[0].samples,
            [("idle".to_owned(), 2), ("open".to_owned(), 3)]
        );
    }
}
