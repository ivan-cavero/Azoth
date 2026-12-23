//! Each test breaks one record and requires the checker to name what is wrong.

use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicUsize, Ordering};

use everfall_knowledge::{Date, Knowledge, KnowledgeBase, Recorded, Server};

const SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const FINDING: &str = "research/findings/2026-01-02-example.md";
const RUN: &str = "research/runs/run-1.md";
const PENDING: &str = "research/pending/example.md";
const SYSTEM: &str = "research/progress/systems/movement.json";
const COMPONENTS: &str = "research/progress/components.json";
const HISTORY: &str = "research/progress/history.jsonl";

/// A small valid repository in a temporary folder, removed at the end.
struct Repository(PathBuf);

impl Repository {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("everfall-knowledge-{}-{number}", process::id());
        let repository = Self(std::env::temp_dir().join(name));
        repository.write("research/atlas/ontology/concepts/msg.example.json", "{}");
        repository.write("research/functions/inventory.json", r#"{"builds": []}"#);
        repository.write("server/code.rs", "");
        repository.write(
            "research/atlas/az-type-registry.json",
            r#"{"types": [{"name": "WalkComponentServerFacet_Go"}, {"name": null},
                {"name": "Javelin::SwimComponentClientFacet_Dive"}, {"name": "PingMsg"}]}"#,
        );
        repository.write(COMPONENTS, r#"{"Walk": "movement"}"#);
        repository.write(HISTORY, "");
        repository.write(
            FINDING,
            &format!(
                "---\nid: finding-2026-01-02-example\ndate: 2026-01-02\ntitle: An example\n\
                 status: current\nreplaced_by:\nevidence: [capture]\nbuilds: [{SHA}]\n\
                 wires: [0x1]\nfunctions: []\ncards: [msg.example]\nruns: [run-1]\n---\nText.\n"
            ),
        );
        repository.write(
            RUN,
            &format!(
                "---\nid: run-1\ndate: 2026-01-02\ntitle: Does it work?\nresult: confirmed\n\
                 build: {SHA}\nclient: stock\nserver: {SHA}\nfolder: .azoth/logs/runs/run-1\n\
                 findings: [finding-2026-01-02-example]\n---\n\
                 ## Question\n## Setup\n## Result\n## Not tested\n"
            ),
        );
        repository.write(
            PENDING,
            "---\nid: pending-example\ntitle: Do it\narea: movement\npriority: normal\nstate: open\n\
             blocked_by:\nsystem: movement\nsources: [STATUS.md:1]\n---\nWhy.\n",
        );
        repository.write(
            SYSTEM,
            r#"{"id": "movement", "title": "Movement", "why": "",
                "capabilities": [{"id": "walk", "title": "Walk", "knowledge": "understood",
                "server": "verified", "evidence": ["server/code.rs", "run:run-1"],
                "missing": ""}]}"#,
        );
        repository
    }

    fn write(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().expect("a record has a folder")).expect("create folder");
        fs::write(path, text).expect("write record");
    }

    fn replace(&self, name: &str, old: &str, new: &str) {
        let text = fs::read_to_string(self.0.join(name)).expect("read record");
        assert!(text.contains(old), "{name} does not contain {old:?}");
        self.write(name, &text.replace(old, new));
    }

    fn load(&self) -> KnowledgeBase {
        KnowledgeBase::load(&self.0).expect("the folders exist")
    }

    fn problems(&self) -> String {
        let base = self.load();
        let lines: Vec<String> = base.problems().iter().map(ToString::to_string).collect();
        lines.join("\n")
    }
}

impl Drop for Repository {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_records_in_this_repository_are_valid() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let base = KnowledgeBase::load(root).expect("the folders exist");
    assert_eq!(base.problems(), []);
}

#[test]
fn valid_records_have_no_problems() {
    assert_eq!(Repository::new().problems(), "");
}

#[test]
fn windows_line_endings_are_accepted() {
    let repository = Repository::new();
    repository.replace(RUN, "\n", "\r\n");
    assert_eq!(repository.problems(), "");
}

#[test]
fn a_broken_finding_is_named() {
    assert_named(&[
        (
            FINDING,
            "[msg.example]",
            "[msg.gone]",
            "unknown card: msg.gone",
        ),
        (FINDING, "[run-1]", "[run-2]", "unknown run: run-2"),
        (
            FINDING,
            "status: current",
            "status: superseded",
            "needs replaced_by",
        ),
        (
            FINDING,
            "status: current",
            "status: corrected",
            "needs a ## Correction",
        ),
        (
            FINDING,
            "replaced_by:",
            "replaced_by: x",
            "only for a superseded",
        ),
        (FINDING, "title: An example\n", "", "missing field `title`"),
        (FINDING, "title: An example", "title:", "invalid type: null"),
        (FINDING, "wires:", "wire:", "unknown field `wire`"),
        (FINDING, "[capture]", "capture", "expected a sequence"),
        (FINDING, "[capture]", "[]", "at least one kind of evidence"),
        (FINDING, "[0x1]", "[0X1]", "not a lowercase hex number"),
        (
            FINDING,
            "date: 2026-01-02",
            "date: 2026-02-30",
            "is not a date",
        ),
        (
            FINDING,
            "date: 2026-01-02",
            "date: 2026-01-03",
            "must start with its date",
        ),
    ]);
}

#[test]
fn a_broken_run_or_pending_item_is_named() {
    assert_named(&[
        (RUN, "## Not tested\n", "", "missing section ## Not tested"),
        (RUN, "build: a", "build: ", "not a full lowercase SHA-256"),
        (RUN, "runs/run-1", "runs/run-2", "folder must be"),
        (RUN, "id: run-1", "id: run-2", "id must be run-1"),
        (
            PENDING,
            "state: open",
            "state: blocked",
            "blocked_by goes with",
        ),
        (PENDING, "state: open", "state: done", "needs a ## Closed"),
        (
            PENDING,
            "system: movement",
            "system: gone",
            "unknown system: gone",
        ),
        (PENDING, "[STATUS.md:1]", "[]", "at least one source"),
    ]);
}

#[test]
fn a_component_in_the_wrong_place_is_named() {
    assert_named(&[
        (COMPONENTS, "movement", "gone", "unknown system: gone"),
        (COMPONENTS, "Walk", "Fly", "the client has no component Fly"),
    ]);
}

#[test]
fn the_gaps_are_what_has_no_place_or_no_check() {
    let repository = Repository::new();
    let base = repository.load();
    let gaps = base.gaps();
    assert_eq!(gaps.components, ["Swim"]);
    assert_eq!(gaps.cards, ["msg.example"]);
    assert_eq!(gaps.drafts, ["movement/walk"]);
    assert!(gaps.systems.is_empty());

    repository.replace(SYSTEM, "\"missing\"", "\"reviewed\": true, \"missing\"");
    assert!(repository.load().gaps().drafts.is_empty());
}

#[test]
fn the_history_has_one_line_per_day_with_a_change() {
    let repository = Repository::new();
    let day = |text: &str| Date::try_from(text.to_owned()).expect("a valid date");
    let record = |date: &str| repository.load().record(day(date));
    let lines = || {
        let text = fs::read_to_string(repository.0.join(HISTORY)).expect("read history");
        text.lines().count()
    };

    assert_eq!(record("2026-01-02").expect("first"), Recorded::Saved);
    assert_eq!(record("2026-01-03").expect("same"), Recorded::Unchanged);
    assert_eq!(lines(), 1);

    repository.replace(SYSTEM, "understood", "decoded");
    assert_eq!(record("2026-01-02").expect("same day"), Recorded::Saved);
    assert_eq!(lines(), 1, "the line of the day is replaced");

    repository.replace(SYSTEM, "decoded", "identified");
    assert_eq!(record("2026-01-04").expect("later"), Recorded::Saved);
    assert_eq!(lines(), 2);
    assert!(record("2026-01-03").is_err(), "the past is not rewritten");
    assert_eq!(repository.problems(), "");
}

#[test]
fn a_state_without_its_evidence_is_named() {
    assert_named(&[
        (
            SYSTEM,
            "\"run:run-1\"",
            "\"card:msg.example\"",
            "understood needs a run",
        ),
        (
            SYSTEM,
            "\"run:run-1\"",
            "\"card:msg.example\"",
            "verified needs a run",
        ),
        (SYSTEM, "\"server/code.rs\", ", "", "needs a server/ path"),
        (
            SYSTEM,
            "server/code.rs",
            "server/gone.rs",
            "unknown path: server/gone.rs",
        ),
        (
            SYSTEM,
            "\"server/code.rs\", \"run:run-1\"",
            "",
            "walk: needs evidence",
        ),
        (
            SYSTEM,
            "\"verified\"",
            "\"finished\"",
            "unknown variant `finished`",
        ),
    ]);
}

/// Applies each (record, old text, new text) and expects a problem in that record.
fn assert_named(cases: &[(&str, &str, &str, &str)]) {
    for &(name, old, new, expected) in cases {
        let repository = Repository::new();
        repository.replace(name, old, new);
        let problems = repository.problems();
        assert!(
            problems
                .lines()
                .any(|line| line.starts_with(name) && line.contains(expected)),
            "{old:?} -> {new:?}: expected {expected:?}, got {problems:?}"
        );
    }
}

#[test]
fn a_missing_folder_is_an_error_and_not_an_empty_report() {
    let repository = Repository::new();
    fs::remove_dir_all(repository.0.join("research/runs")).expect("remove folder");
    assert!(KnowledgeBase::load(&repository.0).is_err());
}

#[test]
fn the_report_counts_every_state() {
    let repository = Repository::new();
    repository.replace(SYSTEM, "understood", "decoded");
    let report = repository.load().report();
    assert_eq!(report.capabilities, 1);
    for entry in report.knowledge {
        assert_eq!(entry.count, usize::from(entry.state == Knowledge::Decoded));
    }
    for entry in report.server {
        assert_eq!(entry.count, usize::from(entry.state == Server::Verified));
    }
}

#[test]
fn the_pending_list_shows_urgent_items_first_and_hides_finished_ones() {
    let repository = Repository::new();
    let item = |id: &str, priority: &str, state: &str| {
        format!(
            "---\nid: pending-{id}\ntitle: Title {id}\narea: a\npriority: {priority}\n\
             state: {state}\nsources: [x]\n---\n## Closed\n"
        )
    };
    repository.write(PENDING, &item("example", "later", "open"));
    repository.write(
        "research/pending/urgent.md",
        &item("urgent", "next", "open"),
    );
    repository.write("research/pending/old.md", &item("old", "next", "done"));

    let base = KnowledgeBase::load(&repository.0).expect("the records load");
    assert_eq!(base.problems(), []);
    let list = base.pending_list().to_string();
    let urgent = list
        .find("Title urgent")
        .expect("the urgent item is listed");
    let later = list
        .find("Title example")
        .expect("the later item is listed");
    assert!(urgent < later, "wrong order:{list}");
    assert!(!list.contains("Title old"), "finished item listed:{list}");
}
