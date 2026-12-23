//! Loads every record and checks how they fit together.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;

use crate::front_matter;
use crate::record::{
    Capability, EvidenceRef, Finding, FindingStatus, FunctionInventory, Knowledge, Pending,
    PendingState, Run, Server, Snapshot, System, TypeRegistry,
};

/// Where the components that are not part of the game go.
const OUTSIDE_THE_GAME: [&str; 2] = ["engine", "test"];
pub(crate) const HISTORY: &str = "research/progress/history.jsonl";
const RUN_SECTIONS: [&str; 4] = ["## Question", "## Setup", "## Result", "## Not tested"];

/// Something wrong in one record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// The record, from the root of the repository.
    pub path: PathBuf,
    /// What is wrong with it.
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = self.path.to_string_lossy().replace('\\', "/");
        write!(f, "{path}: {}", self.message)
    }
}

/// A record with the text that follows its header.
#[derive(Debug)]
pub(crate) struct Text<T> {
    pub(crate) record: T,
    body: String,
}

impl<T> Text<T> {
    fn has_section(&self, heading: &str) -> bool {
        self.body.lines().any(|line| line.trim_end() == heading)
    }
}

/// Every record in the repository, keyed by file name.
#[derive(Debug)]
pub struct KnowledgeBase {
    pub(crate) root: PathBuf,
    pub(crate) cards: BTreeSet<String>,
    /// Every component named in the client.
    pub(crate) components: BTreeSet<String>,
    /// Where each component belongs: a system, `engine` or `test`.
    pub(crate) classified: BTreeMap<String, String>,
    pub(crate) history: Vec<Snapshot>,
    pub(crate) findings: BTreeMap<String, Text<Finding>>,
    pub(crate) runs: BTreeMap<String, Text<Run>>,
    pub(crate) pending: BTreeMap<String, Text<Pending>>,
    pub(crate) systems: BTreeMap<String, System>,
    pub(crate) functions: FunctionInventory,
    problems: Vec<Problem>,
}

impl KnowledgeBase {
    /// Loads and checks the records of the repository at `root`.
    ///
    /// A broken record becomes a [`Problem`]; the others still load.
    ///
    /// # Errors
    ///
    /// Fails when a folder of records cannot be read.
    pub fn load(root: impl AsRef<Path>) -> io::Result<Self> {
        let root = root.as_ref();
        let mut loader = Loader {
            root,
            problems: Vec::new(),
        };
        let cards = files("json", &root.join("research/atlas/ontology/concepts"))?
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        let findings = loader.texts("research/findings")?;
        let runs = loader.texts("research/runs")?;
        let pending = loader.texts("research/pending")?;
        let systems = loader.folder("research/progress/systems", "json", from_json)?;
        let functions = loader
            .file(&root.join("research/functions/inventory.json"), from_json)
            .unwrap_or(FunctionInventory { builds: Vec::new() });

        let components = loader
            .file(
                &root.join("research/atlas/az-type-registry.json"),
                from_json::<TypeRegistry>,
            )
            .map(|registry| {
                let names = registry.types.iter().filter_map(|kind| kind.component());
                names.map(str::to_owned).collect()
            })
            .unwrap_or_default();
        let classified = loader
            .file(&root.join("research/progress/components.json"), from_json)
            .unwrap_or_default();
        let history = loader
            .file(&root.join(HISTORY), |text| {
                text.lines().map(from_json).collect()
            })
            .unwrap_or_default();

        let mut base = Self {
            root: root.to_owned(),
            cards,
            components,
            classified,
            history,
            findings,
            runs,
            pending,
            systems,
            functions,
            problems: loader.problems,
        };
        let found = base.check();
        base.problems.extend(found);
        Ok(base)
    }

    /// Everything that is wrong, in a stable order.
    pub fn problems(&self) -> &[Problem] {
        &self.problems
    }

    fn check(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        for (name, finding) in &self.findings {
            let path = format!("research/findings/{name}.md");
            report(&mut problems, &path, self.finding_problems(name, finding));
        }
        for (name, run) in &self.runs {
            let path = format!("research/runs/{name}.md");
            report(&mut problems, &path, self.run_problems(name, run));
        }
        for (name, pending) in &self.pending {
            let path = format!("research/pending/{name}.md");
            report(&mut problems, &path, self.pending_problems(name, pending));
        }
        for (name, system) in &self.systems {
            let path = format!("research/progress/systems/{name}.json");
            report(&mut problems, &path, self.system_problems(name, system));
        }
        report(
            &mut problems,
            "research/progress/components.json",
            self.component_problems(),
        );
        if !self.history.is_sorted_by(|a, b| a.date < b.date) {
            let message = "needs one line per day, oldest first".to_owned();
            report(&mut problems, HISTORY, vec![message]);
        }
        problems
    }

    fn finding_problems(&self, name: &str, text: &Text<Finding>) -> Vec<String> {
        let finding = &text.record;
        let mut found = wrong_id(&finding.id, &format!("finding-{name}"));
        if !name.starts_with(&format!("{}-", finding.date.as_str())) {
            found.push("file name must start with its date".to_owned());
        }
        if finding.evidence.is_empty() {
            found.push("needs at least one kind of evidence".to_owned());
        }
        let cards = finding.cards.iter().cloned().map(EvidenceRef::Card);
        let runs = finding.runs.iter().cloned().map(EvidenceRef::Run);
        found.extend(cards.chain(runs).filter_map(|link| self.broken(&link)));

        match (finding.status, &finding.replaced_by) {
            (FindingStatus::Superseded, None) => {
                found.push("a superseded finding needs replaced_by".to_owned());
            }
            (FindingStatus::Superseded, Some(next)) if *next == finding.id => {
                found.push("a finding cannot replace itself".to_owned());
            }
            (FindingStatus::Superseded, Some(next)) => {
                found.extend(self.broken(&EvidenceRef::Finding(next.clone())));
            }
            (_, Some(_)) => {
                found.push("replaced_by is only for a superseded finding".to_owned());
            }
            (FindingStatus::Corrected, None) if !text.has_section("## Correction") => {
                found.push("a corrected finding needs a ## Correction section".to_owned());
            }
            (FindingStatus::Current | FindingStatus::Corrected, None) => {}
        }
        found
    }

    fn run_problems(&self, name: &str, text: &Text<Run>) -> Vec<String> {
        let run = &text.record;
        let mut found = wrong_id(&run.id, name);
        let folder = format!(".azoth/logs/runs/{name}");
        if run.folder != folder {
            found.push(format!("folder must be {folder}"));
        }
        for section in RUN_SECTIONS {
            if !text.has_section(section) {
                found.push(format!("missing section {section}"));
            }
        }
        let findings = run.findings.iter().cloned().map(EvidenceRef::Finding);
        found.extend(findings.filter_map(|link| self.broken(&link)));
        found
    }

    fn pending_problems(&self, name: &str, text: &Text<Pending>) -> Vec<String> {
        let pending = &text.record;
        let mut found = wrong_id(&pending.id, &format!("pending-{name}"));
        if (pending.state == PendingState::Blocked) != pending.blocked_by.is_some() {
            found.push("blocked_by goes with state blocked, and only with it".to_owned());
        }
        if pending.sources.is_empty() {
            found.push("needs at least one source".to_owned());
        }
        if let Some(system) = &pending.system
            && !self.systems.contains_key(system)
        {
            found.push(format!("unknown system: {system}"));
        }
        let finished = matches!(pending.state, PendingState::Done | PendingState::Dropped);
        if finished && !text.has_section("## Closed") {
            found.push("a finished item needs a ## Closed section".to_owned());
        }
        found
    }

    fn component_problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        for (component, place) in &self.classified {
            if !self.components.contains(component) {
                found.push(format!("the client has no component {component}"));
            }
            if !self.systems.contains_key(place) && !OUTSIDE_THE_GAME.contains(&place.as_str()) {
                found.push(format!("{component}: unknown system: {place}"));
            }
        }
        found
    }

    fn system_problems(&self, name: &str, system: &System) -> Vec<String> {
        let mut found = wrong_id(&system.id, name);
        let mut seen = BTreeSet::new();
        for capability in &system.capabilities {
            let id = &capability.id;
            if !seen.insert(id) {
                found.push(format!("{id} appears twice"));
            }
            let problems = self.capability_problems(capability);
            found.extend(problems.into_iter().map(|text| format!("{id}: {text}")));
        }
        found
    }

    fn capability_problems(&self, capability: &Capability) -> Vec<String> {
        let evidence = &capability.evidence;
        let has_run = evidence
            .iter()
            .any(|link| matches!(link, EvidenceRef::Run(_)));
        let has_code = evidence
            .iter()
            .any(|link| matches!(link, EvidenceRef::Path(path) if path.starts_with("server/")));

        let mut found: Vec<String> = evidence
            .iter()
            .filter_map(|link| self.broken(link))
            .collect();
        let claims = capability.knowledge > Knowledge::None || capability.server > Server::None;
        if claims && evidence.is_empty() {
            found.push("needs evidence".to_owned());
        }
        if capability.knowledge == Knowledge::Understood && !has_run {
            found.push("understood needs a run".to_owned());
        }
        if capability.server >= Server::Implemented && !has_code {
            found.push("implemented or verified needs a server/ path".to_owned());
        }
        if capability.server == Server::Verified && !has_run {
            found.push("verified needs a run".to_owned());
        }
        found
    }

    fn broken(&self, link: &EvidenceRef) -> Option<String> {
        let (kind, name, exists) = match link {
            EvidenceRef::Card(uid) => ("card", uid, self.cards.contains(uid)),
            EvidenceRef::Run(id) => ("run", id, self.runs.contains_key(id)),
            EvidenceRef::Finding(id) => {
                let known = id
                    .strip_prefix("finding-")
                    .is_some_and(|name| self.findings.contains_key(name));
                ("finding", id, known)
            }
            EvidenceRef::Path(path) => ("path", path, self.root.join(path).is_file()),
        };
        (!exists).then(|| format!("unknown {kind}: {name}"))
    }
}

struct Loader<'root> {
    root: &'root Path,
    problems: Vec<Problem>,
}

impl Loader<'_> {
    fn texts<T: DeserializeOwned>(
        &mut self,
        folder: &str,
    ) -> io::Result<BTreeMap<String, Text<T>>> {
        self.folder(folder, "md", |text| {
            front_matter::parse(text).map(|(record, body)| Text { record, body })
        })
    }

    fn folder<T>(
        &mut self,
        folder: &str,
        extension: &str,
        parse: impl Fn(&str) -> Result<T, String>,
    ) -> io::Result<BTreeMap<String, T>> {
        let mut records = BTreeMap::new();
        for (name, path) in files(extension, &self.root.join(folder))? {
            if let Some(record) = self.file(&path, &parse) {
                records.insert(name, record);
            }
        }
        Ok(records)
    }

    fn file<T>(&mut self, path: &Path, parse: impl Fn(&str) -> Result<T, String>) -> Option<T> {
        let read = fs::read_to_string(path).map_err(|error| error.to_string());
        match read.and_then(|text| parse(&text)) {
            Ok(record) => Some(record),
            Err(message) => {
                self.problems.push(Problem {
                    path: path.strip_prefix(self.root).unwrap_or(path).to_owned(),
                    message,
                });
                None
            }
        }
    }
}

fn from_json<T: DeserializeOwned>(text: &str) -> Result<T, String> {
    serde_json::from_str(text).map_err(|error| error.to_string())
}

/// The files of a folder with that extension, as (name without extension, path).
fn files(extension: &str, folder: &Path) -> io::Result<Vec<(String, PathBuf)>> {
    let context =
        |error: io::Error| io::Error::new(error.kind(), format!("{}: {error}", folder.display()));
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).map_err(context)? {
        let path = entry.map_err(context)?.path();
        if path.extension().is_some_and(|actual| actual == extension)
            && let Some(name) = path.file_stem().and_then(|name| name.to_str())
        {
            found.push((name.to_owned(), path));
        }
    }
    found.sort();
    Ok(found)
}

fn wrong_id(actual: &str, expected: &str) -> Vec<String> {
    if actual == expected {
        Vec::new()
    } else {
        vec![format!("id must be {expected}")]
    }
}

fn report(problems: &mut Vec<Problem>, path: &str, messages: Vec<String>) {
    problems.extend(messages.into_iter().map(|message| Problem {
        path: PathBuf::from(path),
        message,
    }));
}
