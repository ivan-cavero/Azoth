//! The records and documents: their lists, their pages, and what is wrong in them.

use crate::{
    archive::{Archive, FINDINGS, PENDING, Problem, RUNS, SYSTEMS, is_archived, title_of},
    dictionary::{state_name, states},
    html::{Html, counted, html, thousands},
    http::Request,
    index::{Entry, Kind},
    markdown::{Reader, section},
    page::{
        Page, Section, code, detail, fact, facts, heading, links, mark, paged, rows, state,
        trail_of,
    },
    record::{Finding, FindingStatus, Mark},
};

/// The kinds of records, in the order the overview shows them.
const KINDS: [Kind; 5] = [
    Kind::Finding,
    Kind::Run,
    Kind::Pending,
    Kind::Decision,
    Kind::Document,
];
/// How many of each kind the overview shows: the newest, or the most urgent.
const SHOWN: usize = 5;

pub(crate) fn overview(archive: &Archive) -> Page {
    let index = &archive.index;
    let link = |url: &str, name: &str, count: usize, about: &str| {
        html!(
            "<li><a href=\"{}\">{}</a> <small>{}</small><p>{}</p></li>",
            url,
            name,
            thousands(count),
            about
        )
    };
    let others = html!(
        "<ul class=\"others\">{}{}{}</ul>",
        link(
            "/#systems",
            "Systems",
            archive.systems.len(),
            Kind::System.about()
        ),
        link("/cards", "Cards", archive.cards.len(), Kind::Card.about()),
        link(
            "/problems",
            "Records to repair",
            archive.unreadable.len() + archive.broken.len(),
            "Files that break a rule, and references to something that is gone."
        )
    );
    let kinds: Html = KINDS
        .into_iter()
        .map(|kind| {
            let counts: Html = states(index.of_kind(kind))
                .into_iter()
                .map(|(found, count)| {
                    html!(
                        "<li><a href=\"/{}?state={}\">{}{} <b>{}</b></a></li>",
                        kind.folder(),
                        state_name(found),
                        mark(found.mark),
                        found.label,
                        count
                    )
                })
                .collect();
            html!(
                "<section class=\"kind\"><h2><a href=\"/{}\">{}</a> <small>{}</small></h2>\
                 <p>{}</p><ul class=\"counts\">{}</ul>{}</section>",
                kind.folder(),
                kind.plural(),
                index.of_kind(kind).count(),
                kind.about(),
                counts,
                rows(index, index.of_kind(kind).take(SHOWN))
            )
        })
        .collect();
    Page {
        title: "Records".to_owned(),
        section: Some(Section::Records),
        body: html!(
            "{}{}<div class=\"kinds wide\">{}</div>",
            heading(&[], &html!("Records")),
            others,
            kinds
        ),
    }
}

/// Every entry of one kind, with a choice of state.
pub(crate) fn list(archive: &Archive, kind: Kind, request: &Request) -> Page {
    let index = &archive.index;
    let wanted = request.value("state");
    let total = index.of_kind(kind).count();
    let choice = |name: &str, label: Html, count: usize| {
        let url = if name.is_empty() {
            format!("/{}", kind.folder())
        } else {
            format!("/{}?state={name}", kind.folder())
        };
        let current = if name == wanted {
            html!(" aria-current=\"page\"")
        } else {
            Html::default()
        };
        html!(
            "<a href=\"{}\"{}>{} <small>{}</small></a>",
            url,
            current,
            label,
            thousands(count)
        )
    };
    let states = states(index.of_kind(kind));
    let choices: Html = if states.len() > 1 {
        let every = choice("", html!("All"), total);
        let one = states.iter().map(|(found, count)| {
            let label = html!("{}{}", mark(found.mark), found.label);
            choice(&state_name(*found), label, *count)
        });
        let choices: Html = std::iter::once(every).chain(one).collect();
        html!(
            "<nav class=\"choices\" aria-label=\"States\">{}</nav>",
            choices
        )
    } else {
        Html::default()
    };
    let entries: Vec<&Entry> = index
        .of_kind(kind)
        .filter(|entry| {
            wanted.is_empty() || entry.state.is_some_and(|state| state_name(state) == wanted)
        })
        .collect();
    let url = if wanted.is_empty() {
        format!("/{}", kind.folder())
    } else {
        format!("/{}?state={}", kind.folder(), crate::html::url_part(wanted))
    };
    let (shown, pager) = paged(&entries, request.value("page"), &url);
    let groups: Html = shown
        .chunk_by(|a, b| a.group == b.group)
        .map(|group| {
            let title = if group[0].group.is_empty() {
                Html::default()
            } else {
                html!("<h2>{}</h2>", group[0].group)
            };
            html!("{}{}", title, rows(index, group.iter().copied()))
        })
        .collect();
    let groups = if groups.is_empty() {
        html!("<p>Nothing here is in this state.</p>")
    } else {
        groups
    };
    let section = Section::of(kind);
    Page {
        title: kind.plural().to_owned(),
        section: Some(section),
        body: html!(
            "{}<p class=\"lead\">{}</p>{}{}{}",
            heading(&[(section.name(), section.url())], &fact(kind.plural())),
            kind.about(),
            choices,
            groups,
            pager
        ),
    }
}

/// The frame of a page about one record.
fn record_page(archive: &Archive, at: usize, first: &Html, about: &Html, text: &Html) -> Page {
    let index = &archive.index;
    let entry = &index.entries[at];
    let title = Reader::new(index, "").title(&entry.title);
    Page {
        title: entry.title.replace('`', ""),
        section: Some(Section::of(entry.kind)),
        body: html!(
            "{}{}{}",
            heading(&trail_of(entry.kind), &title),
            first,
            detail(about, text, &links(index, at))
        ),
    }
}

/// Links to entries by their ids, or the id itself when nothing has it.
fn named(archive: &Archive, ids: &[String]) -> Html {
    let index = &archive.index;
    ids.iter()
        .map(|id| {
            let entry = index.find(id);
            let link = entry.map_or_else(
                || code(id),
                |entry| {
                    let title = Reader::new(index, "").title(&entry.title);
                    html!("<a href=\"{}\">{}</a>", entry.url, title)
                },
            );
            html!("<span class=\"item\">{}</span>", link)
        })
        .collect()
}

pub(crate) fn system(archive: &Archive, id: &str) -> Option<Page> {
    let index = &archive.index;
    let system = archive.systems.get(id)?;
    let at = index.position(&format!("system:{id}"))?;
    let (understood, served) = crate::progress::reached(system);
    let total = system.capabilities.len();
    let path = format!("{SYSTEMS}/{id}.json");
    let reader = Reader::new(index, &path);
    let components: Html = archive
        .names
        .components
        .iter()
        .filter(|(_, component)| component.place.as_deref() == Some(id))
        .map(|(name, _)| {
            html!(
                "<span class=\"item\"><a href=\"{}\">{}</a></span>",
                Kind::Component.url(name),
                name
            )
        })
        .collect();
    let about = facts(&[
        ("Understood", html!("{} of {}", understood, total)),
        ("Served", html!("{} of {}", served, total)),
        ("Client components", components),
        ("File", code(&path)),
    ]);
    let capabilities: Html = system
        .capabilities
        .iter()
        .map(|capability| {
            let evidence: Html = capability
                .evidence
                .iter()
                .map(|evidence| {
                    let id = ["card:", "finding:", "run:"]
                        .iter()
                        .find_map(|kind| evidence.strip_prefix(kind))
                        .unwrap_or(evidence);
                    html!("<li>{}</li>", named(archive, &[id.to_owned()]))
                })
                .collect();
            let evidence = if evidence.is_empty() {
                html!("<p>No evidence yet.</p>")
            } else {
                html!("<ul>{}</ul>", evidence)
            };
            let lab = if capability.lab {
                html!(" <span>Worked in the lab only, with programs that are not the server</span>")
            } else {
                Html::default()
            };
            let reviewed = if capability.reviewed {
                html!(" <span>Checked by a person</span>")
            } else {
                Html::default()
            };
            html!(
                "<section class=\"capability\" id=\"{}\"><h2>{}</h2>\
                 <p class=\"levels\"><span>Knowledge {}</span> <span>Server {}</span>{}{}</p>\
                 <p><b>Missing</b> {}</p><details><summary class=\"ef-disclosure\">Evidence \
                 <small>{}</small></summary>{}</details></section>",
                capability.id,
                capability.title,
                state(capability.knowledge.state()),
                state(capability.server.state()),
                lab,
                reviewed,
                reader.plain(&capability.missing),
                capability.evidence.len(),
                evidence
            )
        })
        .collect();
    let text = html!("<p class=\"lead\">{}</p>{}", system.why, capabilities);
    Some(record_page(archive, at, &Html::default(), &about, &text))
}

pub(crate) fn finding(archive: &Archive, name: &str) -> Option<Page> {
    let index = &archive.index;
    let text = archive.findings.get(name)?;
    let finding = &text.record;
    let at = index.at_url(&Kind::Finding.url(name))?;
    let path = format!("{FINDINGS}/{name}.md");
    let reader = Reader {
        wires: &finding.wires,
        ..Reader::new(index, &path).pictures(&archive.pictures)
    };
    let evidence: Vec<_> = finding.evidence.iter().map(|kind| kind.label()).collect();
    let evidence = if evidence.is_empty() {
        "None written down".to_owned()
    } else {
        evidence.join(", ")
    };
    let wires: Html = finding
        .wires
        .iter()
        .map(|id| {
            html!(
                "<span class=\"item\"><a href=\"/wires/{}\">{}</a></span>",
                id,
                id
            )
        })
        .collect();
    let functions: Html = finding
        .functions
        .iter()
        .map(|address| {
            html!(
                "<span class=\"item\"><a href=\"{}\">{}</a></span>",
                Kind::Function.url(address),
                address
            )
        })
        .collect();
    let builds: Html = finding
        .builds
        .iter()
        .map(|build| html!("<span class=\"item\">{}</span>", code(build)))
        .collect();
    let about = facts(&[
        ("State", state(finding.status.state())),
        ("Found on", fact(&finding.date)),
        ("Known from", fact(&evidence)),
        ("Wire ids", wires),
        ("Functions", functions),
        ("Cards", named(archive, &finding.cards)),
        ("Runs", named(archive, &finding.runs)),
        ("Client builds", builds),
        (
            "First written in",
            code(finding.source.as_deref().unwrap_or_default()),
        ),
        ("File", code(&path)),
    ]);
    let (first, body) = verdict(archive, finding, &text.body, reader);
    Some(record_page(
        archive,
        at,
        &first,
        &about,
        &reader.text(&body),
    ))
}

/// What a page says before anything else, because its text could mislead.
fn warning(shape: Mark, title: &str, text: &Html) -> Html {
    html!(
        "<section class=\"warning\"><h2>{}{}</h2>{}</section>",
        mark(shape),
        title,
        text
    )
}

/// What a corrected or superseded finding says first, and its text without the part that
/// moved up.
fn verdict(archive: &Archive, finding: &Finding, body: &str, reader: Reader<'_>) -> (Html, String) {
    let shape = finding.status.state().mark;
    match finding.status {
        FindingStatus::Current => (Html::default(), body.to_owned()),
        FindingStatus::Corrected => {
            let (text, rest) = match section(body, "Correction") {
                Some(part) => (
                    reader.text(part.text),
                    format!("{}{}", &body[..part.start], &body[part.end..]),
                ),
                None => (
                    html!("<p>The finding does not say which.</p>"),
                    body.to_owned(),
                ),
            };
            let title = "Corrected: the conclusion holds, a detail was wrong";
            (warning(shape, title, &text), rest)
        }
        FindingStatus::Superseded => {
            let next = named(archive, finding.replaced_by.as_slice());
            let text = html!("<p>Read this one instead: {}</p>", next);
            (
                warning(shape, "Superseded: do not use it", &text),
                body.to_owned(),
            )
        }
    }
}

pub(crate) fn run(archive: &Archive, name: &str) -> Option<Page> {
    let index = &archive.index;
    let text = archive.runs.get(name)?;
    let run = &text.record;
    let at = index.at_url(&Kind::Run.url(name))?;
    let path = format!("{RUNS}/{name}.md");
    let about = facts(&[
        ("Result", state(run.result.state())),
        ("Date", fact(&run.date)),
        ("Client", fact(run.client.label())),
        ("Findings", named(archive, &run.findings)),
        ("Client build", code(&run.build)),
        (
            "Server build",
            run.server
                .as_deref()
                .map_or_else(|| html!("Nobody wrote it down"), code),
        ),
        ("Logs, on the computer that ran it", code(&run.folder)),
        ("File", code(&path)),
    ]);
    let body = Reader::new(index, &path)
        .pictures(&archive.pictures)
        .text(&text.body);
    Some(record_page(archive, at, &Html::default(), &about, &body))
}

pub(crate) fn pending(archive: &Archive, name: &str) -> Option<Page> {
    let index = &archive.index;
    let text = archive.pending.get(name)?;
    let item = &text.record;
    let at = index.at_url(&Kind::Pending.url(name))?;
    let path = format!("{PENDING}/{name}.md");
    let reader = Reader::new(index, &path).pictures(&archive.pictures);
    let system = item.system.as_ref().map(|id| format!("system:{id}"));
    let sources: Html = item
        .sources
        .iter()
        .map(|source| {
            let file = source.split(':').next().unwrap_or(source);
            let link = match index.find(file) {
                Some(entry) => html!("<a href=\"{}\">{}</a>", entry.url, source),
                None => code(source),
            };
            html!("<span class=\"item\">{}</span>", link)
        })
        .collect();
    let about = facts(&[
        ("State", state(item.state.state())),
        ("Blocked by", named(archive, item.blocked_by.as_slice())),
        ("Priority", fact(item.priority.label())),
        ("Area", fact(&item.area)),
        ("System", named(archive, system.as_slice())),
        ("Comes from", sources),
        ("File", code(&path)),
    ]);
    let body = reader.text(&text.body);
    Some(record_page(archive, at, &Html::default(), &about, &body))
}

pub(crate) fn decision(archive: &Archive, number: &str) -> Option<Page> {
    let index = &archive.index;
    let decision = archive.decisions.get(number)?;
    let file = archive.documents.get(&decision.path)?;
    let at = index.at_url(&Kind::Decision.url(number))?;
    let reader = Reader::new(index, &decision.path).pictures(&archive.pictures);
    let about = facts(&[
        ("State", state(decision.state())),
        ("Number", fact(&format!("ADR {number}"))),
        ("Date", fact(&decision.date)),
        ("File", code(&decision.path)),
    ]);
    // The title, the date and the status already stand at the top and at the side.
    let body = file.text.find("\n## ").map_or("", |at| &file.text[at..]);
    let text = html!(
        "<p class=\"lead\">Status: {}</p>{}",
        reader.line(&decision.status),
        reader.text(body)
    );
    Some(record_page(archive, at, &Html::default(), &about, &text))
}

pub(crate) fn document(archive: &Archive, path: &str) -> Option<Page> {
    let index = &archive.index;
    let file = archive.documents.get(path)?;
    let at = index.position(path)?;
    let problem = archive
        .unreadable
        .iter()
        .find(|problem| problem.path == path);
    let first = if let Some(problem) = problem {
        warning(
            Mark::Cross,
            "This record breaks a rule, so nothing counts it",
            &html!("<p>{}</p>", problem.what),
        )
    } else if is_archived(path) {
        warning(
            Mark::Bar,
            "A closed log: it may no longer be true",
            &html!(
                "<p>It is kept for its history. The findings and cards say what is true now.</p>"
            ),
        )
    } else {
        Html::default()
    };
    let title = title_of(file);
    let body = file
        .text
        .strip_prefix(&format!("# {title}\n"))
        .unwrap_or(&file.text);
    let about = facts(&[
        (
            "Length",
            fact(&counted(file.text.lines().count(), "line", "lines")),
        ),
        ("File", code(path)),
    ]);
    let text = Reader::new(index, path)
        .pictures(&archive.pictures)
        .text(body);
    Some(record_page(archive, at, &first, &about, &text))
}

/// What a person has to repair: the site only reads.
pub(crate) fn problems(archive: &Archive) -> Page {
    let index = &archive.index;
    let list = |problems: &[Problem]| -> Html {
        problems
            .chunk_by(|a, b| a.path == b.path)
            .map(|of_file| {
                let path = &of_file[0].path;
                let name = match index.find(path) {
                    Some(entry) => html!("<a href=\"{}\">{}</a>", entry.url, path),
                    None => fact(path),
                };
                let what: Html = of_file
                    .iter()
                    .map(|problem| html!("<li>{}</li>", problem.what))
                    .collect();
                html!("<li><code>{}</code><ul>{}</ul></li>", name, what)
            })
            .collect()
    };
    let part = |title: &str, about: &str, problems: &[Problem]| {
        let list = if problems.is_empty() {
            html!("<p>None.</p>")
        } else {
            html!("<ul class=\"problems\">{}</ul>", list(problems))
        };
        html!(
            "<section><h2>{} <small>{}</small></h2><p>{}</p>{}</section>",
            title,
            problems.len(),
            about,
            list
        )
    };
    Page {
        title: "Records to repair".to_owned(),
        section: Some(Section::Records),
        body: html!(
            "{}{}{}",
            heading(
                &[(Section::Records.name(), Section::Records.url())],
                &html!("Records to repair")
            ),
            part(
                "Files that break a rule",
                "Nothing counts them until they are repaired.",
                &archive.unreadable
            ),
            part(
                "References to something that is gone",
                "Cards and systems speak of the present, so what they name should exist. Findings, \
                 runs and the sources of pending items are history and are not checked.",
                &archive.broken
            )
        ),
    }
}
