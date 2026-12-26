//! `map put <file.json>`: validates and stores one or many notes
//! atomically. Nothing is written unless every submission in the file
//! passes every check, including the quote check against the executable.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde::Deserialize;

use crate::args::Args;
use crate::commands::{self, Outcome};
use crate::error::{Error, Result};
use crate::map::REQUIRED_BUILD_SHA256;
use crate::map::claims;
use crate::map::entry::Entry;
use crate::map::functions::record::FunctionRecord;
use crate::map::note::{Evidence, FunctionRef, Note, Pass, State};
use crate::map::quotes::{self, Zword};
use crate::map::store::{Lock, read_jsonl, write_jsonl};
use crate::paths;
use crate::pe::Pe;

const ENTRIES_FILE: &str = "research/atlas/map/entries.jsonl";
const NOTES_FILE: &str = "research/atlas/map/notes.jsonl";
const WHAT_LIMIT: usize = 600;
const QUOTE_LIMIT: usize = 160;

/// One submitted note. A plain first pass has no `agrees`; a check pass
/// gives `agrees` and `reason` alongside its own independent `what`.
#[derive(Debug, Deserialize)]
struct Submission {
    agent: String,
    id: String,
    #[serde(default)]
    state: Option<State>,
    what: String,
    #[serde(default)]
    known: Vec<String>,
    #[serde(default)]
    unknown: Vec<String>,
    #[serde(default)]
    children: Vec<String>,
    #[serde(default)]
    functions: Vec<FunctionRef>,
    #[serde(default)]
    evidence: Vec<Evidence>,
    #[serde(default)]
    server: Option<String>,
    #[serde(default)]
    passes: Vec<Pass>,
    #[serde(default)]
    agrees: Option<bool>,
    #[serde(default)]
    reason: Option<String>,
}

fn parse_submissions(bytes: &[u8]) -> Result<Vec<Submission>> {
    if let Ok(many) = serde_json::from_slice::<Vec<Submission>>(bytes) {
        return Ok(many);
    }
    serde_json::from_slice::<Submission>(bytes)
        .map(|one| vec![one])
        .map_err(|e| Error::new(format!("not a note or an array of notes: {e}")))
}

/// An evidence or function address, parsed from its `0x...` text.
fn parse_va(text: &str) -> Option<u64> {
    u64::from_str_radix(text.strip_prefix("0x")?, 16).ok()
}

/// Everything `map put` can refuse without touching the executable: unknown
/// id, claim ownership, text limits, missing evidence, a dangling child, and
/// (because 'checked' is only ever produced by an agreeing check pass) a
/// hedge-free claim of 'checked' or 'proven' outside that flow.
fn structural_problems(
    s: &Submission,
    entries: &HashMap<&str, &Entry>,
    function_vas: &HashSet<u64>,
    existing: Option<&Note>,
    claims: &[claims::Claim],
) -> Vec<String> {
    let mut problems = Vec::new();
    match s.id.strip_prefix("function:") {
        // A function id names an address in the local function index
        // (map functions build), not an entries.jsonl row: 612k of them
        // never belong there.
        Some(hex) if hex.starts_with("0x") => {
            if !crate::map::functions::parse_va(hex).is_some_and(|va| function_vas.contains(&va)) {
                problems.push(format!("{}: no such function in the index", s.id));
                return problems;
            }
        }
        _ => {
            if !entries.contains_key(s.id.as_str()) {
                problems.push(format!("{}: no such entry", s.id));
                return problems;
            }
        }
    }
    if claims::holder(claims, &s.id) != Some(s.agent.as_str()) {
        problems.push(format!("{}: not claimed by {}", s.id, s.agent));
    }
    if s.what.trim().is_empty() {
        problems.push(format!("{}: what is empty", s.id));
    } else if s.what.chars().count() > WHAT_LIMIT {
        problems.push(format!("{}: what is over {WHAT_LIMIT} characters", s.id));
    }
    if s.evidence.is_empty() {
        problems.push(format!("{}: no evidence", s.id));
    }
    for e in &s.evidence {
        if e.quote.chars().count() > QUOTE_LIMIT {
            problems.push(format!(
                "{}: a quote is over {QUOTE_LIMIT} characters",
                s.id
            ));
        }
        if parse_va(&e.va).is_none() {
            problems.push(format!("{}: evidence va {} is not hex", s.id, e.va));
        }
    }
    for f in &s.functions {
        if parse_va(&f.va).is_none() {
            problems.push(format!("{}: function va {} is not hex", s.id, f.va));
        }
    }
    for child in &s.children {
        if !entries.contains_key(child.as_str()) {
            problems.push(format!("{}: child {child} does not exist", s.id));
        }
    }
    match (s.agrees, s.state) {
        (Some(_), _) => {
            if s.reason.as_deref().unwrap_or_default().trim().is_empty() {
                problems.push(format!("{}: a check pass needs a reason", s.id));
            }
            if !matches!(existing.map(|n| n.state), Some(State::Read)) {
                problems.push(format!(
                    "{}: a check pass needs an earlier note in state read",
                    s.id
                ));
            }
        }
        (None, Some(State::Read)) => {}
        (None, Some(State::Checked | State::Proven)) => {
            problems.push(format!(
                "{}: checked and proven are only set by an agreeing check pass, never claimed directly",
                s.id
            ));
        }
        (None, None) => problems.push(format!("{}: state must be read or checked", s.id)),
    }
    problems
}

/// Append without a duplicate.
fn merge_strings(into: &mut Vec<String>, from: Vec<String>) {
    for item in from {
        if !into.contains(&item) {
            into.push(item);
        }
    }
}

fn merge_evidence(into: &mut Vec<Evidence>, from: Vec<Evidence>) {
    for item in from {
        if !into
            .iter()
            .any(|e| e.va == item.va && e.quote == item.quote)
        {
            into.push(item);
        }
    }
}

fn merge_functions(into: &mut Vec<FunctionRef>, from: Vec<FunctionRef>) {
    for item in from {
        if !into.iter().any(|f| f.va == item.va && f.role == item.role) {
            into.push(item);
        }
    }
}

/// The note `s` produces, merged onto `existing` when there is one.
fn apply(s: Submission, existing: Option<Note>) -> Note {
    let mut note = existing.unwrap_or_else(|| Note {
        id: s.id.clone(),
        state: State::Read,
        what: String::new(),
        known: Vec::new(),
        unknown: Vec::new(),
        children: Vec::new(),
        functions: Vec::new(),
        evidence: Vec::new(),
        server: None,
        passes: Vec::new(),
    });
    match s.agrees {
        None => {
            note.what = s.what;
            note.state = s.state.unwrap_or(State::Read);
            note.known = s.known;
            note.unknown = s.unknown;
            note.children = s.children;
            note.functions = s.functions;
            note.evidence = s.evidence;
            note.server = s.server;
            note.passes = s.passes;
        }
        Some(true) => {
            merge_strings(&mut note.known, s.known);
            merge_strings(&mut note.unknown, s.unknown);
            merge_strings(&mut note.children, s.children);
            merge_functions(&mut note.functions, s.functions);
            merge_evidence(&mut note.evidence, s.evidence);
            note.passes.extend(s.passes);
            if let Some(server) = s.server {
                note.server = Some(server);
            }
            note.state = State::Checked;
        }
        Some(false) => {
            let first_pass_what = note.what.clone();
            merge_strings(&mut note.known, s.known);
            merge_functions(&mut note.functions, s.functions);
            merge_evidence(&mut note.evidence, s.evidence);
            note.passes.extend(s.passes);
            note.unknown
                .push(format!("disagreement: first-pass what: {first_pass_what}"));
            note.unknown.push(format!(
                "disagreement: check-pass reason: {}",
                s.reason.unwrap_or_default()
            ));
            merge_strings(&mut note.unknown, s.unknown);
            note.state = State::Read;
        }
    }
    note
}

fn check_build(pe: &Pe) -> Result<()> {
    if pe.sha256() == REQUIRED_BUILD_SHA256 {
        return Ok(());
    }
    Err(Error::new(format!(
        "the executable is build {}, not the required {REQUIRED_BUILD_SHA256}",
        pe.sha256()
    )))
}

/// Address-range and quote problems: everything that needs the executable
/// and, for a '.text' address, zword.
fn evidence_problems(s: &Submission, pe: &Pe, target: &Path, zword: &Zword) -> Vec<String> {
    let mut problems = Vec::new();
    for f in &s.functions {
        let Some(va) = parse_va(&f.va) else { continue };
        if quotes::known_section(pe, va).is_none() {
            problems.push(format!(
                "{}: function va {} is outside .text/.rdata/.data",
                s.id, f.va
            ));
        }
    }
    for e in &s.evidence {
        let Some(va) = parse_va(&e.va) else { continue };
        if quotes::known_section(pe, va).is_none() {
            problems.push(format!(
                "{}: evidence va {} is outside .text/.rdata/.data",
                s.id, e.va
            ));
            continue;
        }
        match quotes::verify(pe, target, va, &e.quote, zword) {
            Ok(true) => {}
            Ok(false) => problems.push(format!("{}: quote not found at {}", s.id, e.va)),
            Err(error) => problems.push(format!("{}: checking {} failed: {error}", s.id, e.va)),
        }
    }
    problems
}

pub(crate) fn run(args: &Args) -> Result<Outcome> {
    let [_, file] = args.words() else {
        return Err(Error::new("usage: map put <file.json>"));
    };
    let bytes = crate::error::read(Path::new(file))?;
    let submissions = parse_submissions(&bytes)?;

    let repo = paths::repository()?;
    let pe = commands::open(args)?;
    if let Err(e) = check_build(&pe) {
        println!("INVARIANT FAILED: {e}");
        return Ok(Outcome::Failed);
    }

    let entries: Vec<Entry> = read_jsonl(&repo.join(ENTRIES_FILE))?;
    let entries_by_id: HashMap<&str, &Entry> = entries.iter().map(|e| (e.id.as_str(), e)).collect();
    let function_vas: HashSet<u64> = if submissions.iter().any(|s| s.id.starts_with("function:0x"))
    {
        read_jsonl::<FunctionRecord>(&repo.join(crate::map::functions::INDEX_FILE))?
            .iter()
            .filter_map(FunctionRecord::va)
            .collect()
    } else {
        HashSet::new()
    };
    let _lock = Lock::acquire(&repo.join(".azoth/state"))?;
    let claims = claims::active(claims::load(&repo)?);
    let mut notes: Vec<Note> = read_jsonl(&repo.join(NOTES_FILE))?;
    let notes_by_id: HashMap<&str, &Note> = notes.iter().map(|n| (n.id.as_str(), n)).collect();

    let mut problems = Vec::new();
    for s in &submissions {
        problems.extend(structural_problems(
            s,
            &entries_by_id,
            &function_vas,
            notes_by_id.get(s.id.as_str()).copied(),
            &claims,
        ));
    }
    if problems.is_empty() {
        let target = match args.path("--exe") {
            Some(path) => path,
            None => paths::game_executable()?,
        };
        let zword = Zword::new(&repo);
        for s in &submissions {
            problems.extend(evidence_problems(s, &pe, &target, &zword));
        }
    }
    if !problems.is_empty() {
        for p in &problems {
            println!("INVARIANT FAILED: {p}");
        }
        println!(
            "refusing to write: {} problem(s) in {} submission(s)",
            problems.len(),
            submissions.len()
        );
        return Ok(Outcome::Failed);
    }

    for s in submissions {
        let existing_index = notes.iter().position(|n| n.id == s.id);
        let existing = existing_index.map(|i| notes[i].clone());
        let note = apply(s, existing);
        match existing_index {
            Some(i) => notes[i] = note,
            None => notes.push(note),
        }
    }
    notes.sort_by(|a, b| a.id.cmp(&b.id));
    write_jsonl(&repo.join(NOTES_FILE), &notes)?;
    println!("wrote {} note(s)", notes.len());
    Ok(Outcome::Passed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::entry::Entry;
    use crate::map::kind::Kind;

    fn submission(id: &str, agent: &str, evidence: Vec<Evidence>) -> Submission {
        Submission {
            agent: agent.to_owned(),
            id: id.to_owned(),
            state: Some(State::Read),
            what: "a short description".to_owned(),
            known: vec![],
            unknown: vec![],
            children: vec![],
            functions: vec![],
            evidence,
            server: None,
            passes: vec![],
            agrees: None,
            reason: None,
        }
    }

    fn evidence() -> Vec<Evidence> {
        vec![Evidence {
            va: "0x140001000".into(),
            quote: "x".into(),
        }]
    }

    #[test]
    fn parse_submissions_accepts_one_object_or_an_array() {
        let one = parse_submissions(br#"{"agent":"a","id":"wire:1","what":"w","evidence":[]}"#)
            .expect("one");
        assert_eq!(one.len(), 1);
        let many = parse_submissions(br#"[{"agent":"a","id":"wire:1","what":"w","evidence":[]}]"#)
            .expect("many");
        assert_eq!(many.len(), 1);
        assert!(parse_submissions(b"not json").is_err());
    }

    #[test]
    fn parse_va_needs_the_0x_prefix() {
        assert_eq!(parse_va("0x10"), Some(0x10));
        assert_eq!(parse_va("10"), None);
        assert_eq!(parse_va("0xzz"), None);
    }

    #[test]
    fn merge_helpers_drop_duplicates() {
        let mut known = vec!["a".to_owned()];
        merge_strings(&mut known, vec!["a".to_owned(), "b".to_owned()]);
        assert_eq!(known, ["a", "b"]);

        let mut ev = vec![Evidence {
            va: "0x1".into(),
            quote: "q".into(),
        }];
        merge_evidence(
            &mut ev,
            vec![
                Evidence {
                    va: "0x1".into(),
                    quote: "q".into(),
                },
                Evidence {
                    va: "0x2".into(),
                    quote: "q2".into(),
                },
            ],
        );
        assert_eq!(ev.len(), 2);
    }

    #[test]
    fn structural_problems_accepts_a_function_id_whose_va_is_in_the_index_and_rejects_others() {
        let entries: HashMap<&str, &Entry> = HashMap::new();
        let function_vas: HashSet<u64> = [0x1_4000_1000_u64].into_iter().collect();
        let claims = vec![claims::Claim {
            id: "function:0x140001000".into(),
            agent: "owner".into(),
            expires_unix: u64::MAX,
        }];

        let known = submission("function:0x140001000", "owner", evidence());
        let problems = structural_problems(&known, &entries, &function_vas, None, &claims);
        assert!(
            !problems.iter().any(|p| p.contains("no such function")),
            "{problems:?}"
        );

        let unknown = submission("function:0x140002000", "owner", evidence());
        let problems = structural_problems(&unknown, &entries, &function_vas, None, &claims);
        assert!(
            problems
                .iter()
                .any(|p| p.contains("no such function in the index")),
            "{problems:?}"
        );
    }

    #[test]
    fn structural_problems_reject_an_unclaimed_id_and_missing_evidence() {
        let mut entry = Entry::new(Kind::Wire, "1", Some("Foo".into()));
        entry.id = "wire:1".into();
        let entries: HashMap<&str, &Entry> = [("wire:1", &entry)].into_iter().collect();
        let claims = vec![claims::Claim {
            id: "wire:1".into(),
            agent: "owner".into(),
            expires_unix: u64::MAX,
        }];

        let not_claimed = submission("wire:1", "someone-else", evidence());
        let problems = structural_problems(&not_claimed, &entries, &HashSet::new(), None, &claims);
        assert!(
            problems
                .iter()
                .any(|p| p.contains("not claimed by someone-else")),
            "{problems:?}"
        );

        let mut no_evidence = submission("wire:1", "owner", vec![]);
        no_evidence.state = Some(State::Read);
        let problems = structural_problems(&no_evidence, &entries, &HashSet::new(), None, &claims);
        assert!(
            problems.iter().any(|p| p.contains("no evidence")),
            "{problems:?}"
        );
    }

    #[test]
    fn structural_problems_reject_a_hedge_free_checked_claim() {
        let mut entry = Entry::new(Kind::Wire, "1", Some("Foo".into()));
        entry.id = "wire:1".into();
        let entries: HashMap<&str, &Entry> = [("wire:1", &entry)].into_iter().collect();
        let claims = vec![claims::Claim {
            id: "wire:1".into(),
            agent: "owner".into(),
            expires_unix: u64::MAX,
        }];
        let mut direct_checked = submission("wire:1", "owner", evidence());
        direct_checked.state = Some(State::Checked);
        let problems =
            structural_problems(&direct_checked, &entries, &HashSet::new(), None, &claims);
        assert!(
            problems
                .iter()
                .any(|p| p.contains("hedge-free") || p.contains("agreeing check pass")),
            "{problems:?}"
        );
    }

    #[test]
    fn structural_problems_reject_a_check_pass_with_no_earlier_read_note() {
        let mut entry = Entry::new(Kind::Wire, "1", Some("Foo".into()));
        entry.id = "wire:1".into();
        let entries: HashMap<&str, &Entry> = [("wire:1", &entry)].into_iter().collect();
        let claims = vec![claims::Claim {
            id: "wire:1".into(),
            agent: "owner".into(),
            expires_unix: u64::MAX,
        }];
        let mut check_pass = submission("wire:1", "owner", evidence());
        check_pass.agrees = Some(true);
        check_pass.reason = Some("looks right".into());
        let problems = structural_problems(&check_pass, &entries, &HashSet::new(), None, &claims);
        assert!(
            problems
                .iter()
                .any(|p| p.contains("earlier note in state read")),
            "{problems:?}"
        );
    }

    #[test]
    fn apply_agree_merges_without_duplicates_and_sets_checked() {
        let existing = Note {
            id: "wire:1".into(),
            state: State::Read,
            what: "first pass".into(),
            known: vec!["a".into()],
            unknown: vec![],
            children: vec![],
            functions: vec![],
            evidence: vec![Evidence {
                va: "0x1".into(),
                quote: "q".into(),
            }],
            server: None,
            passes: vec![],
        };
        let mut check = submission(
            "wire:1",
            "checker",
            vec![Evidence {
                va: "0x1".into(),
                quote: "q".into(),
            }],
        );
        check.known = vec!["a".into(), "b".into()];
        check.agrees = Some(true);
        check.reason = Some("agrees".into());
        let note = apply(check, Some(existing));
        assert_eq!(note.state, State::Checked);
        assert_eq!(note.known, ["a", "b"]);
        assert_eq!(note.evidence.len(), 1);
    }

    #[test]
    fn apply_disagree_reverts_to_read_and_records_both_texts() {
        let existing = Note {
            id: "wire:1".into(),
            state: State::Read,
            what: "first pass said X".into(),
            known: vec![],
            unknown: vec![],
            children: vec![],
            functions: vec![],
            evidence: vec![],
            server: None,
            passes: vec![],
        };
        let mut check = submission("wire:1", "checker", evidence());
        check.agrees = Some(false);
        check.reason = Some("check pass said Y".into());
        let note = apply(check, Some(existing));
        assert_eq!(note.state, State::Read);
        assert!(
            note.unknown
                .iter()
                .any(|u| u.contains("first-pass what: first pass said X"))
        );
        assert!(
            note.unknown
                .iter()
                .any(|u| u.contains("check-pass reason: check pass said Y"))
        );
    }
}
