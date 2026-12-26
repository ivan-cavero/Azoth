//! The middle of the first page: the index of the systems, and a notebook with the last records.

use crate::{
    archive::Archive,
    html::{Html, counted, html},
    index::Kind,
    markdown::Reader,
    page::{mark, state},
    progress::reached,
    record::{Capability, Server, State, System},
};
use std::cmp::Reverse;

/// How many runs, and how many findings, the notebook shows.
const LATEST: usize = 5;

pub(crate) fn desk(archive: &Archive) -> Html {
    html!(
        "<div class=\"desk\">{}{}</div>",
        systems(archive),
        notebook(archive)
    )
}

fn systems(archive: &Archive) -> Html {
    let mut systems: Vec<_> = archive.systems.iter().collect();
    systems.sort_by_key(|(_, system)| {
        let (understood, served) = reached(system);
        (Reverse(served), Reverse(understood), system.title.as_str())
    });
    let folds: Html = systems
        .into_iter()
        .map(|(id, system)| fold(archive, id, system))
        .collect();
    html!(
        "<section class=\"systems\" id=\"systems\"><h2>System index</h2>\
         <p>{}, the most served first. One mark is one capability: something the game does \
         that can be checked. The marks say how far our server is with it.</p>{}</section>",
        counted(archive.systems.len(), "system", "systems"),
        folds
    )
}

/// One system: closed, its marks; open, why it matters and every capability.
fn fold(archive: &Archive, id: &str, system: &System) -> Html {
    let (understood, served) = reached(system);
    let url = Kind::System.url(id);
    let capabilities: Html = system
        .capabilities
        .iter()
        .map(|capability| {
            html!(
                "<li>{}<a href=\"{}#{}\">{}</a><span class=\"note\">Knowledge: {}</span></li>",
                state(capability.server.state()),
                url,
                capability.id,
                capability.title,
                capability.knowledge.state().label.to_ascii_lowercase()
            )
        })
        .collect();
    html!(
        "<details><summary class=\"ef-disclosure\"><span class=\"name\">{}</span>{}\
         <small>{} of {} served</small></summary><p>{}</p><ul class=\"rows\">{}</ul>\
         <p><a href=\"{}\">Open the system</a> <span class=\"source\">{} of {} understood</span></p>\
         </details>",
        system.title,
        marks(&system.capabilities, |found| found.server, Server::state),
        served,
        system.capabilities.len(),
        Reader::new(&archive.index, "").title(&system.why),
        capabilities,
        url,
        understood,
        system.capabilities.len()
    )
}

/// The last runs and findings, as somebody would find them written in a notebook.
fn notebook(archive: &Archive) -> Html {
    let runs = archive
        .runs
        .iter()
        .map(|(id, run)| Note {
            date: &run.record.date,
            url: Kind::Run.url(id),
            title: &run.record.title,
            state: run.record.result.state(),
        })
        .collect();
    let findings = archive
        .findings
        .iter()
        .map(|(id, finding)| Note {
            date: &finding.record.date,
            url: Kind::Finding.url(id),
            title: &finding.record.title,
            state: finding.record.status.state(),
        })
        .collect();
    html!(
        "<aside class=\"notebook ef-panel\" aria-label=\"Field notebook\"><p class=\"label\">Field \
         notebook</p><h3>Last runs</h3>{}<p><a href=\"/runs\">All the runs</a></p><hr>\
         <h3>Last findings</h3>{}<p><a href=\"/findings\">All the findings</a></p></aside>",
        latest(archive, runs),
        latest(archive, findings)
    )
}

struct Note<'a> {
    date: &'a str,
    url: String,
    title: &'a str,
    state: State,
}

fn latest(archive: &Archive, mut notes: Vec<Note<'_>>) -> Html {
    notes.sort_by(|a, b| (b.date, &b.url).cmp(&(a.date, &a.url)));
    let notes: Html = notes
        .iter()
        .take(LATEST)
        .map(|note| {
            html!(
                "<li><span class=\"when\"><time>{}</time>{}</span><a href=\"{}\">{}</a></li>",
                note.date,
                state(note.state),
                note.url,
                Reader::new(&archive.index, "").title(note.title)
            )
        })
        .collect();
    html!("<ol>{}</ol>", notes)
}

/// One mark per capability, the best first, with the same thing in words.
fn marks<S: Ord + Copy>(
    capabilities: &[Capability],
    level: fn(&Capability) -> S,
    shown: fn(S) -> State,
) -> Html {
    let mut sorted: Vec<_> = capabilities.iter().collect();
    sorted.sort_by_key(|capability| Reverse(level(capability)));
    let marks: Html = sorted
        .iter()
        .map(|capability| {
            let found = shown(level(capability));
            html!(
                "<span title=\"{}: {}\">{}</span>",
                capability.title,
                found.label.to_ascii_lowercase(),
                mark(found.mark)
            )
        })
        .collect();
    let words: Vec<_> = sorted
        .chunk_by(|a, b| level(a) == level(b))
        .map(|same| {
            let label = shown(level(same[0])).label.to_ascii_lowercase();
            format!("{} {label}", same.len())
        })
        .collect();
    html!(
        "<span class=\"unseen\">{}</span><span class=\"marks\" aria-hidden=\"true\">{}</span>",
        words.join(", "),
        marks
    )
}
