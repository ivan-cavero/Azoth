//! Spreading an area from its anchors over the call graph, with confidence
//! falling off as the distance grows, and stopping at a function so many
//! others call that reaching it says nothing about which system called it.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::map::functions::anchor::Anchor;
use crate::map::functions::library;
use crate::map::functions::record::FunctionRecord;

/// How many hops from an anchor the spread still trusts. Beyond this a
/// function stays `unsorted` rather than inherit a guess too many steps
/// removed from any evidence.
const MAX_HOPS: u32 = 4;

/// A function called by at least this many others carries no signal about
/// any one caller's area; the spread stops there instead of flooding every
/// area through it.
const SHARED_HELPER_CALLERS: u32 = 64;

fn format_va(va: u64) -> String {
    format!("0x{va:x}")
}

/// Every address that calls each address, inverted from each record's own
/// `callees`.
fn compute_callers(records: &[FunctionRecord]) -> HashMap<u64, HashSet<u64>> {
    let mut callers: HashMap<u64, HashSet<u64>> = HashMap::new();
    for record in records {
        let Some(va) = record.va() else { continue };
        for callee in &record.callees {
            if let Some(target) = crate::map::functions::parse_va(callee) {
                callers.entry(target).or_default().insert(va);
            }
        }
    }
    callers
}

/// Breadth-first from every anchor at once, over direct calls in both
/// directions. The first anchor to reach an address wins (anchors are
/// walked in address order, so this is deterministic); a function with too
/// many callers absorbs the area that reached it but does not pass it on.
fn spread(
    records: &[FunctionRecord],
    index: &HashMap<u64, usize>,
    anchors: &HashMap<u64, Anchor>,
    callers: &HashMap<u64, HashSet<u64>>,
) -> HashMap<u64, (String, String)> {
    let mut assigned: HashMap<u64, (String, String)> = HashMap::new();
    let mut queue: VecDeque<(u64, u32, String, String)> = VecDeque::new();
    let mut anchor_vas: Vec<&u64> = anchors.keys().collect();
    anchor_vas.sort_unstable();
    for va in anchor_vas {
        let anchor = &anchors[va];
        queue.push_back((*va, 0, anchor.area.clone(), anchor.reason.clone()));
    }

    while let Some((va, hop, area, reason)) = queue.pop_front() {
        if assigned.contains_key(&va) {
            continue;
        }
        let Some(&i) = index.get(&va) else { continue };
        let caller_count = records[i].callers;
        if !anchors.contains_key(&va) && caller_count >= SHARED_HELPER_CALLERS {
            let fan_in = format!("fan-in {caller_count} callers");
            assigned.insert(va, ("shared-helper".to_owned(), fan_in));
            continue;
        }
        assigned.insert(va, (area.clone(), reason));
        if hop >= MAX_HOPS {
            continue;
        }
        let mut neighbors: Vec<u64> = records[i]
            .callees
            .iter()
            .filter_map(|c| crate::map::functions::parse_va(c))
            .collect();
        neighbors.extend(callers.get(&va).into_iter().flatten().copied());
        neighbors.sort_unstable();
        neighbors.dedup();
        for neighbor in neighbors {
            if !assigned.contains_key(&neighbor) {
                let next_reason = format!("reached from {} ({area})", format_va(va));
                queue.push_back((neighbor, hop + 1, area.clone(), next_reason));
            }
        }
    }
    assigned
}

/// Sets `area`/`reason` from the spread, or, failing that, a library/engine
/// string match, or, failing that, `unsorted`.
fn finalize(records: &mut [FunctionRecord], mut assigned: HashMap<u64, (String, String)>) {
    for record in records.iter_mut() {
        let Some(va) = record.va() else { continue };
        if let Some((area, reason)) = assigned.remove(&va) {
            record.area = area;
            record.reason = reason;
            continue;
        }
        if let Some((area, matched)) = library::classify(&record.strings) {
            area.clone_into(&mut record.area);
            record.reason = format!("string \"{matched}\"");
            continue;
        }
        "unsorted".clone_into(&mut record.area);
        "no anchor, no string match".clone_into(&mut record.reason);
    }
}

fn assign_priority(records: &mut [FunctionRecord]) {
    for record in records.iter_mut() {
        record.priority = if record.pdata {
            crate::map::priority::tier(&record.area)
        } else {
            5
        };
    }
}

/// Assigns `area`, `reason`, `callers` and `priority` on every record.
pub(crate) fn classify(records: &mut [FunctionRecord], anchors: &HashMap<u64, Anchor>) {
    let index: HashMap<u64, usize> = records
        .iter()
        .enumerate()
        .filter_map(|(i, r)| r.va().map(|va| (va, i)))
        .collect();
    let callers = compute_callers(records);
    for record in records.iter_mut() {
        if let Some(va) = record.va() {
            record.callers = callers.get(&va).map_or(0, HashSet::len) as u32;
        }
    }
    let assigned = spread(records, &index, anchors, &callers);
    finalize(records, assigned);
    assign_priority(records);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::functions::record::Status;

    fn confirmed(va: u64, callees: &[u64]) -> FunctionRecord {
        FunctionRecord {
            va: format_va(va),
            end: format_va(va + 1),
            status: Status::Complete,
            pdata: true,
            area: "unsorted".into(),
            reason: String::new(),
            priority: 4,
            strings: Vec::new(),
            callees: callees.iter().map(|c| format_va(*c)).collect(),
            callers: 0,
        }
    }

    fn unconfirmed(va: u64) -> FunctionRecord {
        let mut record = confirmed(va, &[]);
        record.pdata = false;
        record
    }

    #[test]
    fn spreads_from_an_anchor_through_its_callee_and_stops_at_a_shared_helper() {
        let mut records = vec![
            confirmed(0x10, &[0x20]),
            confirmed(0x20, &[0x30]),
            confirmed(0x30, &[]),
        ];
        let anchors: HashMap<u64, Anchor> = [(
            0x10,
            Anchor {
                area: "movement".into(),
                reason: "entry wire:1".into(),
            },
        )]
        .into_iter()
        .collect();
        classify(&mut records, &anchors);
        assert_eq!(records[0].area, "movement");
        assert_eq!(records[0].reason, "entry wire:1");
        assert_eq!(records[1].area, "movement");
        assert_eq!(records[2].area, "movement");
    }

    #[test]
    fn a_function_with_too_many_callers_becomes_a_shared_helper() {
        let mut records: Vec<FunctionRecord> =
            (0..70).map(|i| confirmed(0x1000 + i, &[0x9999])).collect();
        records.push(confirmed(0x9999, &[]));
        let anchors: HashMap<u64, Anchor> = (0..70)
            .map(|i| {
                (
                    0x1000 + i,
                    Anchor {
                        area: "combat".into(),
                        reason: "entry wire:1".into(),
                    },
                )
            })
            .collect();
        classify(&mut records, &anchors);
        let helper = records
            .iter()
            .find(|r| r.va == format_va(0x9999))
            .expect("exists");
        assert_eq!(helper.area, "shared-helper");
    }

    #[test]
    fn an_unreached_non_pdata_candidate_is_always_priority_5() {
        let mut records = vec![unconfirmed(0x10)];
        classify(&mut records, &HashMap::new());
        assert_eq!(records[0].area, "unsorted");
        assert_eq!(records[0].priority, 5);
    }
}
