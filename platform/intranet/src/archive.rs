//! Everything the site knows at one moment. A change on the disk builds a new one.

use crate::{
    Failure,
    git::Commit,
    index::Index,
    library::{self, Library, SourceFile},
    names::Names,
    pictures::Pictures,
    record::{
        Capability, Card, Day, Finding, Inventory, Mark, Pending, PendingState, Run, RunResult,
        Server, ServerDay, State, StateCounts, System, Text, read_history, read_json,
        read_server_history, read_text,
    },
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::Arc,
};

pub(crate) const CARDS: &str = "research/atlas/ontology/concepts";
pub(crate) const FINDINGS: &str = "research/findings";
pub(crate) const RUNS: &str = "research/runs";
pub(crate) const PENDING: &str = "research/pending";
pub(crate) const SYSTEMS: &str = "research/progress/systems";
const DECISIONS: &str = "docs/adr/";

/// Something wrong in one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Problem {
    pub(crate) path: String,
    pub(crate) what: String,
}

/// An architecture decision, read from the lines at the top of its document.
#[derive(Debug, Clone)]
pub(crate) struct Decision {
    pub(crate) title: String,
    pub(crate) date: String,
    /// The whole status line, which often says what replaced it.
    pub(crate) status: String,
    pub(crate) path: String,
}

impl Decision {
    pub(crate) fn state(&self) -> State {
        let (mark, label) = if self.status.starts_with("accepted") {
            (Mark::Full, "Accepted")
        } else if self.status.starts_with("superseded") {
            (Mark::Cross, "Superseded")
        } else if self.status.starts_with("retired") {
            (Mark::Cross, "Retired")
        } else {
            (Mark::Dot, "Proposed")
        };
        State { mark, label }
    }
}

/// The records, the names and the history, with the links between them.
#[derive(Debug, Default)]
pub(crate) struct Archive {
    pub(crate) systems: BTreeMap<String, System>,
    /// The body of a card is every string in its file, one per line.
    pub(crate) cards: BTreeMap<String, Text<Card>>,
    pub(crate) findings: BTreeMap<String, Text<Finding>>,
    pub(crate) runs: BTreeMap<String, Text<Run>>,
    pub(crate) pending: BTreeMap<String, Text<Pending>>,
    pub(crate) decisions: BTreeMap<String, Decision>,
    pub(crate) documents: BTreeMap<String, Arc<SourceFile>>,
    pub(crate) history: Vec<Day>,
    pub(crate) server_history: Vec<ServerDay>,
    pub(crate) inventory: Inventory,
    pub(crate) names: Names,
    /// The cards that explain each wire id.
    cards_by_wire: HashMap<u32, Vec<String>>,
    pub(crate) commits: Vec<Commit>,
    /// Files that break the rules of their record, so nothing counts them.
    pub(crate) unreadable: Vec<Problem>,
    /// References from cards and systems to something that is not there.
    pub(crate) broken: Vec<Problem>,
    pub(crate) index: Index,
    pub(crate) pictures: Pictures,
}

impl Archive {
    pub(crate) fn build(
        library: &Library,
        commits: Vec<Commit>,
        repository: &HashSet<String>,
        pictures: Pictures,
    ) -> Self {
        let mut archive = Self {
            commits,
            pictures,
            ..Self::default()
        };
        archive.read_records(library);
        archive.read_singles(library);
        archive.read_documents(library);
        archive.broken = archive.find_broken(repository);
        archive.index = archive.build_index();
        archive
    }

    fn read_records(&mut self, library: &Library) {
        let unreadable = &mut self.unreadable;
        self.systems = folder(library, SYSTEMS, unreadable, read_json);
        self.cards = folder(library, CARDS, unreadable, |text| {
            let value: Value = read_json(text)?;
            let mut body = String::new();
            gather_strings(&value, &mut body);
            let record =
                serde_json::from_value(value).map_err(|error| Failure::new(error.to_string()))?;
            Ok(Text { record, body })
        });
        self.findings = folder(library, FINDINGS, unreadable, read_text);
        self.runs = folder(library, RUNS, unreadable, read_text);
        self.pending = folder(library, PENDING, unreadable, read_text);
        for (uid, text) in &self.cards {
            for id in text.record.wires() {
                self.cards_by_wire.entry(id).or_default().push(uid.clone());
            }
        }
    }

    fn read_singles(&mut self, library: &Library) {
        let text = |path| library.text(path).unwrap_or_default();
        let mut failures = Vec::new();
        match read_history(text(library::HISTORY)) {
            Ok(history) => self.history = history,
            Err(failure) => failures.push((library::HISTORY, failure)),
        }
        match read_server_history(text(library::SERVER_HISTORY)) {
            Ok(history) => self.server_history = history,
            Err(failure) => failures.push((library::SERVER_HISTORY, failure)),
        }
        match read_json(text(library::INVENTORY)) {
            Ok(inventory) => self.inventory = inventory,
            Err(failure) => failures.push((library::INVENTORY, failure)),
        }
        // The order matters: places and landmarks complete what the types name.
        let names = &mut self.names;
        if let Err(failure) = names.read_types(text(library::WIRES), text(library::TYPES)) {
            failures.push((library::WIRES, failure));
        }
        if let Err(failure) = names.read_places(text(library::COMPONENTS)) {
            failures.push((library::COMPONENTS, failure));
        }
        if let Err(failure) = names.read_landmarks(text(library::FUNCTIONS)) {
            failures.push((library::FUNCTIONS, failure));
        }
        self.unreadable
            .extend(failures.into_iter().map(|(path, failure)| Problem {
                path: path.to_owned(),
                what: failure.to_string(),
            }));
    }

    /// Every other Markdown file, and the records that could not be read as such.
    fn read_documents(&mut self, library: &Library) {
        for file in library.files() {
            let is_record = [FINDINGS, RUNS, PENDING]
                .iter()
                .any(|folder| stem(&file.path, folder).is_some())
                && !self
                    .unreadable
                    .iter()
                    .any(|problem| problem.path == file.path);
            if !file.is_markdown() || is_record {
                continue;
            }
            if let Some((number, decision)) = read_decision(file) {
                self.decisions.insert(number, decision);
            }
            self.documents.insert(file.path.clone(), Arc::clone(file));
        }
    }

    pub(crate) fn capabilities(&self) -> impl Iterator<Item = &Capability> {
        self.systems
            .values()
            .flat_map(|system| system.capabilities.iter())
    }

    /// The totals of this moment, counted as `tools\blood.ps1 records record` counts them.
    pub(crate) fn now(&self) -> Day {
        Day {
            date: "Now".to_owned(),
            systems: self.systems.len(),
            capabilities: self.capabilities().count(),
            reviewed: self.capabilities().filter(|found| found.reviewed).count(),
            knowledge: StateCounts::of(self.capabilities().map(|found| found.knowledge)),
            server: StateCounts::of(self.capabilities().map(|found| found.server)),
            components: self.names.registered_components(),
            components_classified: self.names.placed,
            cards: self.cards.len(),
            findings: self.findings.len(),
            runs: self.runs.len(),
            pending: PendingState::ALL
                .iter()
                .filter(|state| state.is_unfinished())
                .map(|state| self.pending_in(*state))
                .sum(),
        }
    }

    pub(crate) fn pending_in(&self, state: PendingState) -> usize {
        self.pending
            .values()
            .filter(|item| item.record.state == state)
            .count()
    }

    pub(crate) fn cards_of_wire(&self, id: u32) -> impl Iterator<Item = &Card> {
        let uids = self.cards_by_wire.get(&id).into_iter().flatten();
        uids.filter_map(|uid| Some(&self.cards.get(uid)?.record))
    }

    /// The first run that confirmed a capability with a real client.
    pub(crate) fn first_proof(&self, capability: &Capability) -> Option<&Run> {
        capability
            .evidence
            .iter()
            .filter_map(|evidence| self.runs.get(evidence.strip_prefix("run:")?))
            .map(|text| &text.record)
            .filter(|run| run.result == RunResult::Confirmed)
            .min_by(|a, b| a.date.cmp(&b.date))
    }

    /// How far we are with one wire id: its card, a name, or nothing.
    pub(crate) fn wire_state(&self, id: u32) -> State {
        let wire = self.names.wire(id);
        let (mark, label) = if self.cards_by_wire.contains_key(&id) {
            (Mark::Full, "Has a card")
        } else if wire.is_some_and(|wire| wire.registration.is_some()) {
            (Mark::Half, "Named")
        } else if wire.is_some_and(|wire| wire.registry_name.is_some()) {
            (Mark::Dot, "Name not confirmed")
        } else {
            (Mark::Empty, "No name")
        };
        State { mark, label }
    }

    /// Cards and systems speak of the present, so what they cite must exist. Findings, runs
    /// and the sources of pending items are history, and history may name a deleted file.
    fn find_broken(&self, repository: &HashSet<String>) -> Vec<Problem> {
        let mut broken = Vec::new();
        let mut note = |path: String, what: String| broken.push(Problem { path, what });
        for (uid, text) in &self.cards {
            let path = || format!("{CARDS}/{uid}.json");
            for evidence in &text.record.evidence {
                for missing in missing_files(&evidence.reference, repository) {
                    note(path(), format!("cites {missing}, which is not there"));
                }
            }
            for relation in &text.record.relations {
                let is_there = self.cards.contains_key(&relation.to)
                    || atlas_file(&relation.to).is_some_and(|file| repository.contains(&file));
                if !is_there {
                    let what = format!(
                        "points to {}, which is no card and no atlas file",
                        relation.to
                    );
                    note(path(), what);
                }
            }
            if let Some(package) = &text.record.owners.package {
                let folder = format!("server/crates/{package}/");
                if !repository.iter().any(|file| file.starts_with(&folder)) {
                    let status = &text.record.status;
                    let what = format!("is {status} by the crate {package}, which is not there");
                    note(path(), what);
                }
            }
        }
        for (id, system) in &self.systems {
            let path = || format!("{SYSTEMS}/{id}.json");
            for capability in &system.capabilities {
                for evidence in &capability.evidence {
                    for missing in missing_files(evidence, repository) {
                        let what = format!("{} cites {missing}, which is not there", capability.id);
                        note(path(), what);
                    }
                }
                if capability.server == Server::Verified && self.first_proof(capability).is_none() {
                    let what = format!("{} is verified without a confirmed run", capability.id);
                    note(path(), what);
                }
            }
        }
        broken
    }
}

/// Reads the records of one folder, keyed by file name.
fn folder<T>(
    library: &Library,
    path: &str,
    unreadable: &mut Vec<Problem>,
    read: impl Fn(&str) -> Result<T, Failure>,
) -> BTreeMap<String, T> {
    let mut records = BTreeMap::new();
    for file in library.files() {
        let Some(name) = stem(&file.path, path) else {
            continue;
        };
        match read(&file.text) {
            Ok(record) => {
                records.insert(name.to_owned(), record);
            }
            Err(failure) => unreadable.push(Problem {
                path: file.path.clone(),
                what: failure.to_string(),
            }),
        }
    }
    records
}

/// The file name without its extension, when the file is directly in the folder.
fn stem<'a>(path: &'a str, folder: &str) -> Option<&'a str> {
    let file = path.strip_prefix(folder)?.strip_prefix('/')?;
    let (name, _) = file.rsplit_once('.')?;
    (!file.contains('/')).then_some(name)
}

fn gather_strings(value: &Value, out: &mut String) {
    match value {
        Value::String(text) => {
            out.push_str(text);
            out.push('\n');
        }
        Value::Array(items) => items.iter().for_each(|item| gather_strings(item, out)),
        Value::Object(items) => items.values().for_each(|item| gather_strings(item, out)),
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// Reads `docs/adr/0011-knowledge-records.md`: a title, a date and a status.
fn read_decision(file: &SourceFile) -> Option<(String, Decision)> {
    let name = file.path.strip_prefix(DECISIONS)?;
    let number = name
        .get(..4)
        .filter(|digits| digits.bytes().all(|byte| byte.is_ascii_digit()))?;
    let field = |name: &str| {
        let (_, rest) = file.text.split_once(&format!("\n{name}: "))?;
        let (value, _) = rest.split_once("\n\n")?;
        Some(value.lines().collect::<Vec<_>>())
    };
    let status = field("Status").unwrap_or_default().join(" ");
    let heading = title_of(file);
    let title = heading
        .strip_prefix(number)
        .map_or(heading.as_str(), |rest| rest.trim_start_matches(['.', ' ']));
    let decision = Decision {
        title: title.to_owned(),
        date: field("Date")
            .and_then(|lines| lines.first().map(|line| (*line).to_owned()))
            .unwrap_or_default(),
        status,
        path: file.path.clone(),
    };
    Some((number.to_owned(), decision))
}

/// The first heading of a document, or its file name.
pub(crate) fn title_of(file: &SourceFile) -> String {
    file.text
        .lines()
        .find_map(|line| line.strip_prefix("# "))
        .map_or_else(
            || file.path.rsplit('/').next().unwrap_or_default().to_owned(),
            |title| title.trim().to_owned(),
        )
}

/// True for a document kept as history, which may no longer be true.
pub(crate) fn is_archived(path: &str) -> bool {
    ["docs/archive/", "docs/journal/", "research/docs/archive/"]
        .iter()
        .any(|folder| path.starts_with(folder))
}

/// The data file that an id such as `atlas.presence-codecs` means.
fn atlas_file(id: &str) -> Option<String> {
    Some(format!(
        "research/atlas/{}.json",
        id.strip_prefix("atlas.")?
    ))
}

/// The repository files a text cites that are not in the repository.
fn missing_files<'a>(
    text: &'a str,
    repository: &'a HashSet<String>,
) -> impl Iterator<Item = &'a str> {
    const TOP_FOLDERS: [&str; 8] = [
        "deploy/",
        "docs/",
        "platform/",
        "research/",
        "reverse/",
        "server/",
        "services/",
        "tools/",
    ];
    // The deleted Python world is read from git (ADR 0014), and builds stay on the computer
    // that made them.
    const ELSEWHERE: [&str; 2] = ["services/world/", "reverse/builds/"];
    text.split(|sign: char| !(sign.is_ascii_alphanumeric() || "_-./".contains(sign)))
        .map(|word| word.trim_end_matches(['.', '/', '-']))
        .filter(|word| {
            TOP_FOLDERS.iter().any(|folder| word.starts_with(folder))
                && !ELSEWHERE.iter().any(|folder| word.starts_with(folder))
                && word
                    .rsplit_once('.')
                    .is_some_and(|(_, extension)| !extension.contains('/'))
                && !repository.contains(*word)
        })
}

/// A count as a share of the total: `4.6%`, rounded as the records tool rounds.
pub(crate) fn percent(count: usize, total: usize) -> String {
    let per_mille = (count * 1000 + total / 2).checked_div(total).unwrap_or(0);
    format!("{}.{}%", per_mille / 10, per_mille % 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_is_rounded_as_the_records_tool_rounds_it() {
        assert_eq!(percent(7, 152), "4.6%");
        assert_eq!(percent(20, 152), "13.2%");
        assert_eq!(percent(1, 1), "100.0%");
        assert_eq!(percent(0, 0), "0.0%");
    }

    #[test]
    fn a_decision_keeps_its_whole_status() {
        let file = SourceFile {
            path: "docs/adr/0010-no-python.md".to_owned(),
            text: "# 0010. No Python\n\nDate: 2026-11-02\nStatus: superseded by ADR 0014\n\
                   (the tools)\n\nText\n"
                .to_owned(),
        };
        let (number, decision) = read_decision(&file).unwrap();
        assert_eq!(
            (number.as_str(), decision.title.as_str()),
            ("0010", "No Python")
        );
        assert_eq!(decision.date, "2026-11-02");
        assert_eq!(decision.status, "superseded by ADR 0014 (the tools)");
        assert_eq!(decision.state().label, "Superseded");
    }

    #[test]
    fn only_a_path_that_is_gone_is_missing() {
        let repository = HashSet::from(["docs/a.md".to_owned()]);
        let missing: Vec<_> = missing_files(
            "docs/a.md:12, docs/b.md (see server/crates/x) tools/c.rs. In git: \
             services/world/tests/test_rep.py. On one computer: reverse/builds/30fe/meta.json",
            &repository,
        )
        .collect();
        assert_eq!(missing, ["docs/b.md", "tools/c.rs"]);
    }

    #[test]
    fn an_atlas_id_means_a_data_file() {
        let file = atlas_file("atlas.presence-codecs");
        assert_eq!(file.as_deref(), Some("research/atlas/presence-codecs.json"));
        assert_eq!(atlas_file("msg.replicate"), None);
    }
}
