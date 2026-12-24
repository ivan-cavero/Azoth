//! One list with everything that has a page, and the links between those things. A link is
//! found where a text names an id, a path or an address, so nobody types the way back.

use crate::{html::url_part, names::address, record::State};
use std::{
    collections::{BTreeSet, HashMap},
    fmt::Write as _,
};

/// The kinds of things with a page, in the order a search shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Kind {
    System,
    Card,
    Field,
    Finding,
    Run,
    Pending,
    Decision,
    Wire,
    Component,
    Function,
    Type,
    Document,
    Commit,
}

impl Kind {
    pub(crate) const ALL: [Self; 13] = [
        Self::System,
        Self::Card,
        Self::Field,
        Self::Finding,
        Self::Run,
        Self::Pending,
        Self::Decision,
        Self::Wire,
        Self::Component,
        Self::Function,
        Self::Type,
        Self::Document,
        Self::Commit,
    ];

    /// The first part of its URLs.
    pub(crate) const fn folder(self) -> &'static str {
        match self {
            Self::System => "systems",
            Self::Card => "cards",
            Self::Field => "fields",
            Self::Finding => "findings",
            Self::Run => "runs",
            Self::Pending => "pending",
            Self::Decision => "decisions",
            Self::Wire => "wires",
            Self::Component => "components",
            Self::Function => "functions",
            Self::Type => "types",
            Self::Document => "documents",
            Self::Commit => "commits",
        }
    }

    pub(crate) const fn plural(self) -> &'static str {
        match self {
            Self::System => "Systems",
            Self::Card => "Cards",
            Self::Field => "Fields",
            Self::Finding => "Findings",
            Self::Run => "Runs",
            Self::Pending => "Pending",
            Self::Decision => "Decisions",
            Self::Wire => "Wire ids",
            Self::Component => "Client components",
            Self::Function => "Client functions",
            Self::Type => "Client types",
            Self::Document => "Documents",
            Self::Commit => "Commits",
        }
    }

    /// One sentence for somebody who meets the word here.
    pub(crate) const fn about(self) -> &'static str {
        match self {
            Self::System => "What the game must do, and how far we are.",
            Self::Card => "What each message, codec, flow and endpoint is, as we know it today.",
            Self::Field => "The parts of every message and codec that has a card.",
            Self::Finding => "What we discovered, when, and how we know it.",
            Self::Run => "What we tried with a real client, and what happened.",
            Self::Pending => "What is left to do or to answer.",
            Self::Decision => "How the project is built, and why.",
            Self::Wire => {
                "Every type in the client's table. Its position there is the id it has on the wire."
            }
            Self::Component => {
                "The parts of the client that its own names mention, and the system each belongs to."
            }
            Self::Function => "The addresses in the client's code that somebody wrote about.",
            Self::Type => "The names in the client's type registry that have no wire id.",
            Self::Document => "Guides, references and closed logs.",
            Self::Commit => "Every change to the repository.",
        }
    }

    /// True when people quote its id, so a list shows it beside the title.
    pub(crate) const fn shows_key(self) -> bool {
        matches!(
            self,
            Self::Wire | Self::Function | Self::Decision | Self::Commit
        )
    }

    /// The kind whose URLs start with this.
    pub(crate) fn of_folder(folder: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.folder() == folder)
    }

    pub(crate) fn url(self, name: &str) -> String {
        format!("/{}/{}", self.folder(), url_part(name))
    }
}

/// One thing with a page.
#[derive(Debug, Clone)]
pub(crate) struct Entry {
    pub(crate) kind: Kind,
    /// Its id, as people and records write it.
    pub(crate) key: String,
    pub(crate) url: String,
    pub(crate) title: String,
    pub(crate) state: Option<State>,
    /// A few words beside the title: a date, an owner, what replaced it.
    pub(crate) note: String,
    /// The heading it goes under in a list of its kind.
    pub(crate) group: String,
    pub(crate) text: String,
    /// Other ids that mean this thing.
    pub(crate) aliases: String,
    /// The addresses it covers.
    pub(crate) range: Option<(u64, u64)>,
}

impl Entry {
    pub(crate) fn new(kind: Kind, key: &str, title: &str) -> Self {
        Self {
            kind,
            key: key.to_owned(),
            url: kind.url(key),
            title: title.to_owned(),
            state: None,
            note: String::new(),
            group: String::new(),
            text: String::new(),
            aliases: String::new(),
            range: None,
        }
    }
}

/// What a search reads of one entry, in lower case. The letters keep their positions, so
/// a place found here is the same place in the entry's own text.
#[derive(Debug)]
pub(crate) struct Searchable {
    /// Its id, title and aliases.
    pub(crate) identity: String,
    pub(crate) text: String,
}
/// A word of a text that names something with a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Mention {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) entry: usize,
}

/// Every entry, and how to find it from a word.
#[derive(Debug, Default)]
pub(crate) struct Index {
    pub(crate) entries: Vec<Entry>,
    /// The same entries, as a search reads them.
    pub(crate) searchable: Vec<Searchable>,
    words: HashMap<String, usize>,
    /// Records by file name, for old notes that shorten the path.
    file_names: HashMap<String, usize>,
    addresses: HashMap<u64, usize>,
    wires: HashMap<u32, usize>,
    decisions: HashMap<String, usize>,
    urls: HashMap<String, usize>,
    links: Vec<BTreeSet<usize>>,
    linked_from: Vec<BTreeSet<usize>>,
}

impl Index {
    pub(crate) fn add(&mut self, entry: Entry) -> usize {
        self.searchable.push(Searchable {
            identity: format!("{} {} {}", entry.key, entry.title, entry.aliases)
                .to_ascii_lowercase(),
            text: entry.text.to_ascii_lowercase(),
        });
        let at = self.entries.len();
        self.urls.entry(entry.url.clone()).or_insert(at);
        self.entries.push(entry);
        at
    }

    /// Makes a word lead to an entry. A word that means two things leads nowhere.
    pub(crate) fn name(&mut self, word: &str, entry: usize) {
        self.words
            .entry(word.to_owned())
            .and_modify(|known| {
                if *known != entry {
                    *known = usize::MAX;
                }
            })
            .or_insert(entry);
    }

    /// Makes the path of a record, and its bare file name, lead to an entry.
    pub(crate) fn name_file(&mut self, path: &str, entry: usize) {
        self.name(path, entry);
        if let Some((_, file)) = path.rsplit_once('/') {
            self.file_names.insert(file.to_owned(), entry);
        }
    }

    pub(crate) fn name_address(&mut self, address: u64, entry: usize) {
        self.addresses.entry(address).or_insert(entry);
    }

    pub(crate) fn name_wire(&mut self, id: u32, entry: usize) {
        self.wires.insert(id, entry);
    }

    pub(crate) fn name_decision(&mut self, number: &str, entry: usize) {
        self.decisions.insert(number.to_owned(), entry);
    }

    /// The entry with this id or path.
    pub(crate) fn find(&self, word: &str) -> Option<&Entry> {
        self.position(word).map(|at| &self.entries[at])
    }

    pub(crate) fn position(&self, word: &str) -> Option<usize> {
        self.words.get(word).copied().filter(|at| *at != usize::MAX)
    }

    pub(crate) fn wire(&self, id: u32) -> Option<&Entry> {
        self.wires.get(&id).map(|at| &self.entries[*at])
    }

    pub(crate) fn wire_position(&self, id: u32) -> Option<usize> {
        self.wires.get(&id).copied()
    }

    pub(crate) fn address_position(&self, address: u64) -> Option<usize> {
        self.addresses.get(&address).copied()
    }

    /// Finds the words of a text that name something. `wires` are the wire ids the record
    /// says it is about; any other short number counts only after the word "wire".
    pub(crate) fn mentions(&self, text: &str, wires: &[String]) -> Vec<Mention> {
        let mut found = Vec::new();
        let mut before = ["", ""];
        for (start, word) in words(text) {
            if let Some(entry) = self.meaning(word, before, wires) {
                found.push(Mention {
                    start,
                    end: start + word.len(),
                    entry,
                });
            }
            before = [before[1], word];
        }
        found
    }

    fn meaning(&self, word: &str, before: [&str; 2], wires: &[String]) -> Option<usize> {
        let is_after = |name: &str| before[1].eq_ignore_ascii_case(name);
        if let Some(address) = address(word) {
            return self.addresses.get(&address).copied();
        }
        if let Some(digits) = word.strip_prefix("0x") {
            let is_wire = is_after("wire")
                || is_after("wires")
                || (is_after("type") || is_after("id")) && before[0].eq_ignore_ascii_case("wire")
                || wires.iter().any(|known| known == word);
            let id = u32::from_str_radix(digits, 16).ok().filter(|_| is_wire)?;
            return self.wires.get(&id).copied();
        }
        if (is_after("ADR") || is_after("ADRs"))
            && let Some(entry) = self.decisions.get(word)
        {
            return Some(*entry);
        }
        if let Some(entry) = self.position(word) {
            return Some(entry);
        }
        let (_, last) = word.rsplit_once('/')?;
        self.file_names
            .get(last)
            .copied()
            .or_else(|| self.position(last).filter(|_| !last.contains('.')))
    }

    /// Reads every text once, and remembers who names whom.
    pub(crate) fn connect(&mut self, typed: &[(usize, usize)]) {
        let mut links = vec![BTreeSet::new(); self.entries.len()];
        for (from, entry) in self.entries.iter().enumerate() {
            // The card of a field already has its words.
            if entry.kind == Kind::Field {
                continue;
            }
            for mention in self.mentions(&entry.text, &[]) {
                links[from].insert(mention.entry);
            }
        }
        for (from, to) in typed {
            links[*from].insert(*to);
        }
        let mut linked_from = vec![BTreeSet::new(); self.entries.len()];
        for (from, targets) in links.iter_mut().enumerate() {
            targets.remove(&from);
            for to in targets.iter() {
                linked_from[*to].insert(from);
            }
        }
        self.links = links;
        self.linked_from = linked_from;
    }

    pub(crate) fn links(&self, entry: usize) -> &BTreeSet<usize> {
        &self.links[entry]
    }

    pub(crate) fn linked_from(&self, entry: usize) -> &BTreeSet<usize> {
        &self.linked_from[entry]
    }

    pub(crate) fn of_kind(&self, kind: Kind) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(move |entry| entry.kind == kind)
    }

    /// The entry a page is about, found by its URL.
    pub(crate) fn at_url(&self, url: &str) -> Option<usize> {
        self.urls.get(url).copied()
    }
}

/// The runs of letters, digits and `_-./` in a text, without the punctuation at their end.
fn words(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let is_part = |byte: u8| byte.is_ascii_alphanumeric() || b"_-./".contains(&byte);
    let bytes = text.as_bytes();
    let mut at = 0;
    let runs = std::iter::from_fn(move || {
        while at < bytes.len() && !is_part(bytes[at]) {
            at += 1;
        }
        if at == bytes.len() {
            return None;
        }
        let start = at;
        while at < bytes.len() && is_part(bytes[at]) {
            at += 1;
        }
        Some((start, text[start..at].trim_end_matches(['.', '-', '/'])))
    });
    runs.filter(|(_, word)| !word.is_empty())
}

/// The address as records write it.
pub(crate) fn address_text(address: u64) -> String {
    let mut text = String::from("0x");
    let _ = write!(text, "{address:x}");
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index() -> Index {
        let mut index = Index::default();
        let card = index.add(Entry::new(Kind::Card, "msg.add-actor", "AddActor"));
        index.name("msg.add-actor", card);
        index.name_file("research/atlas/ontology/concepts/msg.add-actor.json", card);
        let run = index.add(Entry::new(Kind::Run, "run-1", "A run"));
        index.name("run-1", run);
        let wire = index.add(Entry::new(Kind::Wire, "0x79", "AddActorMessage"));
        index.name_wire(0x79, wire);
        let function = index.add(Entry::new(Kind::Function, "0x146e65660", "A writer"));
        index.name_address(0x1_46e6_5660, function);
        let decision = index.add(Entry::new(Kind::Decision, "0012", "Rust only"));
        index.name_decision("0012", decision);
        index
    }

    fn named(text: &str, wires: &[String]) -> Vec<String> {
        let index = index();
        index
            .mentions(text, wires)
            .iter()
            .map(|found| {
                format!(
                    "{} = {}",
                    &text[found.start..found.end],
                    index.entries[found.entry].key
                )
            })
            .collect()
    }

    #[test]
    fn ids_paths_and_addresses_are_found_in_a_sentence() {
        assert_eq!(
            named(
                "See `card:msg.add-actor`, run-1. FUN_146e65660 (ADR 0012).",
                &[]
            ),
            [
                "msg.add-actor = msg.add-actor",
                "run-1 = run-1",
                "FUN_146e65660 = 0x146e65660",
                "0012 = 0012"
            ]
        );
        assert_eq!(
            named(
                "ontology/concepts/msg.add-actor.json .azoth/logs/runs/run-1/",
                &[]
            )
            .len(),
            2
        );
    }

    #[test]
    fn a_short_number_is_a_wire_only_when_something_says_so() {
        assert!(named("the byte 0x79 at offset 0x79", &[]).is_empty());
        assert_eq!(named("on wire `0x79`", &[]), ["0x79 = 0x79"]);
        assert_eq!(named("wire type 0x79", &[]), ["0x79 = 0x79"]);
        assert_eq!(
            named("the byte 0x79", &["0x79".to_owned()]),
            ["0x79 = 0x79"]
        );
    }

    #[test]
    fn a_word_with_two_meanings_leads_nowhere() {
        let mut index = index();
        index.name("PingMsg", 0);
        index.name("PingMsg", 1);
        assert!(index.find("PingMsg").is_none());
        assert!(index.find("run-1").is_some());
    }

    #[test]
    fn every_link_has_its_way_back() {
        let mut index = index();
        index.entries[1].text = "msg.add-actor and run-1 itself".to_owned();
        index.connect(&[(0, 2)]);
        assert_eq!(index.linked_from(0).iter().collect::<Vec<_>>(), [&1]);
        assert_eq!(index.linked_from(2).iter().collect::<Vec<_>>(), [&0]);
        assert!(
            index.linked_from(1).is_empty(),
            "a page does not link to itself"
        );
    }
}
