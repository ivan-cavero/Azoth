//! Puts everything that has a page into the index, in the order its list shows it.

use crate::{
    archive::{Archive, CARDS, FINDINGS, PENDING, RUNS, SYSTEMS, is_archived, title_of},
    calendar::month_title,
    index::{Entry, Index, Kind, address_text},
    names::{Landmark, address},
    record::{FindingStatus, Knowledge, Mark, Server, State, Text},
};
use std::{cmp::Reverse, collections::BTreeMap};

impl Archive {
    pub(crate) fn build_index(&self) -> Index {
        let mut index = Index::default();
        self.add_systems(&mut index);
        self.add_cards(&mut index);
        self.add_fields(&mut index);
        self.add_findings(&mut index);
        self.add_runs(&mut index);
        self.add_pending(&mut index);
        self.add_decisions(&mut index);
        self.add_wires(&mut index);
        self.add_components(&mut index);
        self.add_functions(&mut index);
        self.add_types(&mut index);
        self.add_documents(&mut index);
        self.add_commits(&mut index);
        let typed = self.typed_links(&index);
        index.connect(&typed);
        index
    }

    fn add_systems(&self, index: &mut Index) {
        for (id, system) in &self.systems {
            let count = |is_counted: fn(Knowledge, Server) -> bool| {
                let capabilities = system.capabilities.iter();
                capabilities
                    .filter(|found| is_counted(found.knowledge, found.server))
                    .count()
            };
            let mut entry = Entry::new(Kind::System, id, &system.title);
            entry.note = format!(
                "of {}: {} understood, {} served",
                system.capabilities.len(),
                count(|knowledge, _| knowledge == Knowledge::Understood),
                count(|_, server| server == Server::Verified),
            );
            entry.text.clone_from(&system.why);
            let url = entry.url.clone();
            let at = index.add(entry);
            index.name_file(&format!("{SYSTEMS}/{id}.json"), at);
            index.name(&format!("system:{id}"), at);
            for capability in &system.capabilities {
                let title = format!("{}: {}", system.title, capability.title);
                let key = format!("{id}/{}", capability.id);
                let mut entry = Entry::new(Kind::System, &key, &title);
                entry.url = format!("{url}#{}", capability.id);
                entry.note = format!(
                    "knowledge {}, server {}",
                    capability.knowledge.state().label.to_ascii_lowercase(),
                    capability.server.state().label.to_ascii_lowercase()
                );
                entry.text = format!(
                    "Missing: {}\n{}",
                    capability.missing,
                    capability.evidence.join("\n")
                );
                index.add(entry);
            }
        }
    }

    fn add_cards(&self, index: &mut Index) {
        for (uid, text) in &self.cards {
            let card = &text.record;
            let mut entry = Entry::new(Kind::Card, uid, &card.name);
            entry.state = Some(card.state());
            entry.note.clone_from(uid);
            card.group().clone_into(&mut entry.group);
            let wires = card.wires().into_iter().map(|id| format!("{id:#x}"));
            let aliases: Vec<_> = card.aliases.iter().cloned().chain(wires).collect();
            entry.aliases = aliases.join(" ");
            entry.text.clone_from(&text.body);
            let at = index.add(entry);
            index.name(uid, at);
            index.name_file(&format!("{CARDS}/{uid}.json"), at);
        }
    }

    fn add_fields(&self, index: &mut Index) {
        for (uid, text) in &self.cards {
            for field in &text.record.fields {
                let key = format!("{uid}.{}", field.name);
                let mut entry = Entry::new(Kind::Field, &key, &field.name);
                entry.url = format!("{}#field-{}", Kind::Card.url(uid), field.name);
                entry.state = Some(field.state());
                entry.note.clone_from(&field.codec);
                entry.group.clone_from(&text.record.name);
                entry.text.clone_from(&field.note);
                index.add(entry);
            }
        }
    }

    fn add_findings(&self, index: &mut Index) {
        for (name, text) in newest_first(&self.findings, |finding| &finding.date) {
            let finding = &text.record;
            let mut entry = Entry::new(Kind::Finding, &finding.id, &finding.title);
            entry.url = Kind::Finding.url(name);
            entry.state = Some(finding.status.state());
            entry.note = match (&finding.replaced_by, finding.status) {
                (Some(next), FindingStatus::Superseded) => format!("read {next}"),
                _ => finding.date.clone(),
            };
            entry.group = month_title(&finding.date);
            entry.aliases = [&finding.wires[..], &finding.functions[..]]
                .concat()
                .join(" ");
            entry.text.clone_from(&text.body);
            let at = index.add(entry);
            index.name(&finding.id, at);
            index.name_file(&format!("{FINDINGS}/{name}.md"), at);
        }
    }

    fn add_runs(&self, index: &mut Index) {
        for (name, text) in newest_first(&self.runs, |run| &run.date) {
            let run = &text.record;
            let mut entry = Entry::new(Kind::Run, name, &run.title);
            entry.state = Some(run.result.state());
            entry.note.clone_from(&run.date);
            entry.group = month_title(&run.date);
            entry.text.clone_from(&text.body);
            let at = index.add(entry);
            index.name(name, at);
            index.name_file(&format!("{RUNS}/{name}.md"), at);
        }
    }

    /// Unfinished items first and the most urgent before, as `records pending` lists them.
    fn add_pending(&self, index: &mut Index) {
        let mut items: Vec<_> = self.pending.iter().collect();
        items.sort_by_key(|(_, text)| {
            let item = &text.record;
            let closed = (!item.state.is_unfinished()).then_some(item.state);
            (closed, item.priority, &item.area, &item.id)
        });
        for (name, text) in items {
            let item = &text.record;
            let mut entry = Entry::new(Kind::Pending, &item.id, &item.title);
            entry.url = Kind::Pending.url(name);
            entry.state = Some(item.state.state());
            entry.note.clone_from(&item.area);
            let group = if item.state.is_unfinished() {
                item.priority.label()
            } else {
                item.state.state().label
            };
            group.clone_into(&mut entry.group);
            entry.text = format!("{}\n{}", item.sources.join(", "), text.body);
            if let Some(cause) = &item.blocked_by {
                entry.text.push_str("\nBlocked by ");
                entry.text.push_str(cause);
            }
            let at = index.add(entry);
            index.name(&item.id, at);
            index.name_file(&format!("{PENDING}/{name}.md"), at);
        }
    }

    fn add_decisions(&self, index: &mut Index) {
        for (number, decision) in self.decisions.iter().rev() {
            let mut entry = Entry::new(Kind::Decision, number, &decision.title);
            entry.state = Some(decision.state());
            entry.note.clone_from(&decision.date);
            entry.aliases = format!("ADR {number} {}", decision.path);
            if let Some(file) = self.documents.get(&decision.path) {
                entry.text.clone_from(&file.text);
            }
            let at = index.add(entry);
            index.name_decision(number, at);
            index.name_file(&decision.path, at);
        }
    }

    /// Closed logs last: what is true now comes first.
    fn add_documents(&self, index: &mut Index) {
        let mut documents: Vec<_> = self.documents.iter().collect();
        documents.sort_by_key(|(path, _)| {
            let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
            (is_archived(path), folder, path.as_str())
        });
        for (path, file) in documents {
            if index.find(path).is_some() {
                continue;
            }
            let mut entry = Entry::new(Kind::Document, path, &title_of(file));
            entry.url = document_url(path);
            let (folder, name) = path.rsplit_once('/').unwrap_or(("Repository", path));
            folder.clone_into(&mut entry.group);
            name.clone_into(&mut entry.note);
            let (mark, label) = if is_archived(path) {
                (Mark::Bar, "Archived")
            } else {
                (Mark::Full, "In use")
            };
            entry.state = Some(State { mark, label });
            entry.text.clone_from(&file.text);
            let at = index.add(entry);
            index.name(path, at);
        }
    }

    fn add_wires(&self, index: &mut Index) {
        for wire in &self.names.wires {
            let mut entry = Entry::new(Kind::Wire, &wire.key(), &wire.title());
            entry.state = Some(self.wire_state(wire.id));
            entry.aliases = format!(
                "wire {} {} {}",
                wire.id,
                wire.guid,
                wire.registry_name.as_deref().unwrap_or_default()
            );
            if let Some(found) = &wire.registration {
                entry.note.clone_from(&found.owner);
                entry.aliases.push(' ');
                entry.aliases.push_str(&found.name);
                let places = [&found.record_fn, &found.thunk, &found.type_descriptor];
                for place in places.into_iter().flatten() {
                    entry.text.push_str(place);
                    entry.text.push('\n');
                }
            }
            let at = index.add(entry);
            index.name_wire(wire.id, at);
            if let Some(name) = wire.name().filter(|name| is_distinct(name)) {
                index.name(name, at);
            }
        }
    }

    /// Components without a system first: somebody has to place them.
    fn add_components(&self, index: &mut Index) {
        let mut components: Vec<_> = self
            .names
            .components
            .iter()
            .map(|(name, component)| {
                let place = component.place.as_deref();
                let system = place.and_then(|place| self.systems.get(place));
                let (rank, group) = match (place, system) {
                    (None, _) => (0, "No system yet"),
                    (Some(_), Some(system)) => (1, system.title.as_str()),
                    (Some("engine"), None) => (2, "Engine"),
                    (Some("test"), None) => (3, "Test"),
                    (Some(place), None) => (4, place),
                };
                (rank, group, name, component)
            })
            .collect();
        components.sort_by_key(|(rank, group, name, _)| (*rank, *group, *name));
        for (rank, group, name, component) in components {
            let mut entry = Entry::new(Kind::Component, name, name);
            let (mark, label) = match rank {
                0 => (Mark::Empty, "No system yet"),
                1 => (Mark::Full, "In a system"),
                _ => (Mark::Half, "Not a system"),
            };
            entry.state = Some(State { mark, label });
            group.clone_into(&mut entry.group);
            entry.note = match component.wires.len() {
                0 => String::new(),
                1 => "1 message".to_owned(),
                many => format!("{many} messages"),
            };
            if let Some(place) = &component.place {
                entry.text = format!("system:{place}");
            }
            index.add(entry);
        }
    }

    fn add_types(&self, index: &mut Index) {
        for registered in &self.names.types {
            // A type with a wire id is found through its wire.
            if registered.wire_type.is_none() {
                let mut entry = Entry::new(Kind::Type, &registered.name, &registered.name);
                entry.note.clone_from(&registered.guid);
                entry.aliases.clone_from(&registered.guid);
                index.add(entry);
            }
        }
    }

    /// One entry per address, then the notes that say where they are only with words.
    fn add_functions(&self, index: &mut Index) {
        let mut places: BTreeMap<u64, Vec<(&String, &Landmark)>> = BTreeMap::new();
        let mut described = Vec::new();
        for (key, landmark) in &self.names.landmarks {
            match landmark.range {
                Some((first, _)) => places.entry(first).or_default().push((key, landmark)),
                None => described.push((key, landmark)),
            }
        }
        for text in self.findings.values() {
            for function in &text.record.functions {
                if let Some(address) = address(function) {
                    places.entry(address).or_default();
                }
            }
        }
        for (address, landmarks) in places {
            let keys: Vec<&str> = landmarks.iter().map(|(key, _)| key.as_str()).collect();
            let title = if keys.is_empty() {
                "No name yet".to_owned()
            } else {
                keys.join(", ")
            };
            let mut entry = Entry::new(Kind::Function, &address_text(address), &title);
            entry.state = Some(landmarks.first().map_or(
                State {
                    mark: Mark::Empty,
                    label: "Only cited",
                },
                |(_, landmark)| landmark.state(&self.names.build),
            ));
            let last = landmarks
                .iter()
                .filter_map(|(_, landmark)| landmark.range)
                .map(|(_, last)| last)
                .max()
                .unwrap_or(address);
            entry.range = Some((address, last));
            "At an address".clone_into(&mut entry.group);
            for (_, landmark) in &landmarks {
                entry.text.push_str(&landmark.what);
                entry.text.push('\n');
            }
            let at = index.add(entry);
            index.name_address(address, at);
            for key in keys {
                index.name(key, at);
            }
        }
        for (key, landmark) in described {
            let mut entry = Entry::new(Kind::Function, key, key);
            entry.state = Some(landmark.state(&self.names.build));
            entry.note.clone_from(&landmark.place);
            "Described with words".clone_into(&mut entry.group);
            entry.text.clone_from(&landmark.what);
            let at = index.add(entry);
            index.name(key, at);
        }
    }

    fn add_commits(&self, index: &mut Index) {
        for commit in &self.commits {
            let mut entry = Entry::new(Kind::Commit, commit.short(), &commit.subject);
            entry.note.clone_from(&commit.day);
            entry.group = month_title(&commit.day);
            entry.aliases.clone_from(&commit.hash);
            entry.text.clone_from(&commit.body);
            let at = index.add(entry);
            index.name(commit.short(), at);
        }
    }

    /// Links that a record states in a field and that its text may not repeat.
    fn typed_links(&self, index: &Index) -> Vec<(usize, usize)> {
        let mut typed = Vec::new();
        let mut link = |from: &str, to: Option<usize>| {
            if let (Some(from), Some(to)) = (index.position(from), to) {
                typed.push((from, to));
            }
        };
        let wire = |text: &String| {
            let id = u32::from_str_radix(text.strip_prefix("0x")?, 16).ok()?;
            index.wire_position(id)
        };
        for (uid, text) in &self.cards {
            for id in text.record.wires() {
                link(uid, index.wire_position(id));
            }
        }
        for text in self.findings.values() {
            let finding = &text.record;
            for id in finding.cards.iter().chain(&finding.runs) {
                link(&finding.id, index.position(id));
            }
            if let Some(next) = &finding.replaced_by {
                link(&finding.id, index.position(next));
            }
            for id in &finding.wires {
                link(&finding.id, wire(id));
            }
            for function in &finding.functions {
                let entry = address(function).and_then(|found| index.address_position(found));
                link(&finding.id, entry);
            }
        }
        for (name, text) in &self.runs {
            for id in &text.record.findings {
                link(name, index.position(id));
            }
        }
        for text in self.pending.values() {
            let item = &text.record;
            if let Some(system) = &item.system {
                link(&item.id, index.position(&format!("system:{system}")));
            }
        }
        typed
    }
}

/// The file names do not always start with the date, so the order comes from the record.
fn newest_first<T>(
    records: &BTreeMap<String, Text<T>>,
    date: fn(&T) -> &String,
) -> Vec<(&String, &Text<T>)> {
    let mut records: Vec<_> = records.iter().collect();
    records.sort_by_key(|(name, text)| Reverse((date(&text.record), *name)));
    records
}

/// A document keeps its repository path in its URL.
pub(crate) fn document_url(path: &str) -> String {
    let parts: Vec<String> = path.split('/').map(crate::html::url_part).collect();
    format!("/{}/{}", Kind::Document.folder(), parts.join("/"))
}

/// True for a name that no ordinary sentence contains, so a text that has it means it.
fn is_distinct(name: &str) -> bool {
    name.len() >= 10 && name.bytes().filter(u8::is_ascii_uppercase).count() >= 2
}
