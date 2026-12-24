//! What happened and when: milestones, then findings, runs, decisions and commits by day.

use crate::{
    archive::Archive,
    calendar::{day_number, month, month_title, next_month},
    git::{Change, Commit},
    html::{Html, counted, html},
    index::{Entry, Kind},
    markdown::Reader,
    page::{Page, Section, code, detail, fact, facts, heading, links, row, share, state, trail_of},
    record::{Capability, Knowledge, Mark, Server, State, System},
};
use std::collections::BTreeMap;

/// The height of the tallest bar of a series.
const TALLEST: usize = 40;

/// The records a day can have, in the order it shows them.
const RECORDS: [(Kind, &str, &str); 3] = [
    (Kind::Run, "run", "runs"),
    (Kind::Finding, "finding", "findings"),
    (Kind::Decision, "decision", "decisions"),
];

/// Everything of one day.
#[derive(Default)]
struct Day<'a> {
    records: Vec<&'a Entry>,
    commits: Vec<&'a Commit>,
}

impl Day<'_> {
    fn of_kind(&self, kind: Kind) -> impl Iterator<Item = &Entry> {
        let records = self.records.iter().copied();
        records.filter(move |entry| entry.kind == kind)
    }

    fn count(&self, kind: Kind) -> usize {
        self.of_kind(kind).count()
    }

    /// "10 runs, 5 findings, 33 commits"
    fn tally(&self) -> String {
        let parts: Vec<_> = RECORDS
            .iter()
            .map(|(kind, one, many)| (self.count(*kind), *one, *many))
            .chain([(self.commits.len(), "commit", "commits")])
            .filter(|(count, _, _)| *count > 0)
            .map(|(count, one, many)| counted(count, one, many))
            .collect();
        parts.join(", ")
    }
}

type Days<'a> = BTreeMap<&'a str, Day<'a>>;

fn days(archive: &Archive) -> Days<'_> {
    let runs = archive.runs.iter();
    let runs = runs.map(|(name, text)| (Kind::Run, name, &text.record.date));
    let findings = archive.findings.iter();
    let findings = findings.map(|(name, text)| (Kind::Finding, name, &text.record.date));
    let decisions = archive.decisions.iter();
    let decisions = decisions.map(|(number, found)| (Kind::Decision, number, &found.date));
    let mut days = Days::new();
    for (kind, name, date) in runs.chain(findings).chain(decisions) {
        if let Some(at) = archive.index.at_url(&kind.url(name))
            && day_number(date).is_some()
        {
            let entry = &archive.index.entries[at];
            days.entry(date).or_default().records.push(entry);
        }
    }
    for commit in &archive.commits {
        days.entry(&commit.day).or_default().commits.push(commit);
    }
    days
}

/// The page of a month, or the main one with the last month. Nothing comes back for a
/// month in which nothing happened.
pub(crate) fn page(archive: &Archive, wanted: Option<&str>) -> Option<Page> {
    let days = days(archive);
    let newest = days.keys().next_back().map_or("", |day| month(day));
    let shown = wanted.unwrap_or(newest);
    let list: Html = days
        .iter()
        .rev()
        .filter(|(date, _)| month(date) == shown)
        .map(|(date, day)| day_section(archive, date, day))
        .collect();
    let (title, top) = match wanted {
        Some(_) if list.is_empty() => return None,
        Some(wanted) => {
            let title = month_title(wanted);
            let top = heading(&[("Activity", Section::Activity.url())], &fact(&title));
            (title, top)
        }
        None => (
            "Activity".to_owned(),
            html!(
                "{}{}",
                heading(&[], &html!("Milestones and activity")),
                milestones(archive)
            ),
        ),
    };
    Some(Page {
        title,
        section: Some(Section::Activity),
        body: html!(
            "{}<section><h2>Every day so far</h2>{}{}</section>\
             <section><h2>{}</h2>{}</section>",
            top,
            chart(&days),
            months(&days, shown),
            month_title(shown),
            list
        ),
    })
}

/// Something the game does that a real client confirmed.
struct Milestone<'a> {
    system: &'a System,
    capability: &'a Capability,
    run: &'a str,
}

impl Milestone<'_> {
    fn reached(&self) -> &'static str {
        let is_understood = self.capability.knowledge == Knowledge::Understood;
        match (is_understood, self.capability.server == Server::Verified) {
            (true, true) => "Understood and served",
            (true, false) => "Understood",
            (false, _) => "Served",
        }
    }
}

/// The capabilities that are served or understood, by the day of their first proof.
fn reached(archive: &Archive) -> BTreeMap<&str, Vec<Milestone<'_>>> {
    let mut days: BTreeMap<&str, Vec<Milestone<'_>>> = BTreeMap::new();
    for system in archive.systems.values() {
        for capability in &system.capabilities {
            let is_reached = capability.server == Server::Verified
                || capability.knowledge == Knowledge::Understood;
            if let Some(run) = archive.first_proof(capability).filter(|_| is_reached) {
                days.entry(&run.date).or_default().push(Milestone {
                    system,
                    capability,
                    run: &run.id,
                });
            }
        }
    }
    days
}

fn milestones(archive: &Archive) -> Html {
    let days: Html = reached(archive)
        .into_iter()
        .rev()
        .map(|(date, reached)| {
            let items: Html = reached
                .iter()
                .map(|found| {
                    html!(
                        "<li>{}<a href=\"{}#{}\">{}</a><span class=\"note\">{}, \
                         <a href=\"{}\">{}</a></span></li>",
                        state(State {
                            mark: Mark::Full,
                            label: found.reached(),
                        }),
                        Kind::System.url(&found.system.id),
                        found.capability.id,
                        found.capability.title,
                        found.system.title,
                        Kind::Run.url(found.run),
                        found.run
                    )
                })
                .collect();
            html!(
                "<li><h3>{}</h3><ul class=\"rows\">{}</ul></li>",
                date,
                items
            )
        })
        .collect();
    html!(
        "<section class=\"milestones\" id=\"milestones\"><h2>Milestones</h2>\
         <p>Nobody has written a list of milestones, so this one is computed. Each line is \
         something the game does that a real client confirmed, on the day of the first \
         confirmed run it cites.</p><ol class=\"days\">{}</ol></section>",
        days
    )
}

/// Three rows of bars over the same days. Each row has its own scale, and says it.
fn chart(days: &Days<'_>) -> Html {
    let (Some(first), Some(last)) = (days.keys().next(), days.keys().next_back()) else {
        return Html::default();
    };
    // From the first of the month, so every month name stands at its own first day.
    let starts: Vec<(String, usize)> = {
        let mut starts = Vec::new();
        let mut current = month(first).to_owned();
        while current.as_str() <= month(last) {
            if let Some(number) = day_number(&format!("{current}-01")) {
                starts.push((current.clone(), number));
            }
            current = next_month(&current);
        }
        starts
    };
    let (Some((_, start)), Some(end)) = (starts.first(), day_number(last)) else {
        return Html::default();
    };
    let width = end - start + 1;
    let lines: Html = starts
        .iter()
        .map(|(_, number)| {
            let x = share(number - start, width);
            html!("<line x1=\"{}\" x2=\"{}\" y2=\"100%\"/>", x, x)
        })
        .collect();
    type Count = fn(&Day<'_>) -> usize;
    let series: [(&str, &str, Count); 3] = [
        ("run", "runs", |day| day.count(Kind::Run)),
        ("finding", "findings", |day| day.count(Kind::Finding)),
        ("commit", "commits", |day| day.commits.len()),
    ];
    let rows: Html = series
        .iter()
        .map(|(one, many, count)| {
            let total: usize = days.values().map(count).sum();
            let most = days.values().map(count).max().unwrap_or(0);
            let bars: Html = days
                .iter()
                .filter(|(_, day)| count(day) > 0)
                .filter_map(|(date, day)| {
                    let height = (count(day) * TALLEST).div_ceil(most.max(1));
                    Some(html!(
                        "<a href=\"/activity/{}#{}\" tabindex=\"-1\"><rect x=\"{}\" \
                         width=\"{}\" y=\"{}\" height=\"{}\"/><title>{}: {}</title></a>",
                        month(date),
                        date,
                        share(day_number(date)? - start, width),
                        share(1, width),
                        TALLEST - height,
                        height,
                        date,
                        counted(count(day), one, many)
                    ))
                })
                .collect();
            html!(
                "<div class=\"series\"><p>{} <small>at most {} in a day</small></p>\
                 <svg width=\"100%\" height=\"{}\" aria-hidden=\"true\">{}{}</svg></div>",
                counted(total, one, many),
                most,
                TALLEST,
                lines,
                bars
            )
        })
        .collect();
    let names: Html = starts
        .iter()
        .map(|(name, number)| {
            html!(
                "<text x=\"{}\" y=\"14\">{}</text>",
                share(number - start, width),
                month_title(name).get(..3).unwrap_or_default().to_owned()
            )
        })
        .collect();
    html!(
        "<div class=\"chart\">{}<svg class=\"axis\" width=\"100%\" height=\"20\" \
         aria-hidden=\"true\">{}</svg></div>",
        rows,
        names
    )
}

fn months(days: &Days<'_>, shown: &str) -> Html {
    let mut months: BTreeMap<&str, usize> = BTreeMap::new();
    for (date, day) in days {
        *months.entry(month(date)).or_default() += day.commits.len();
    }
    let months: Html = months
        .iter()
        .rev()
        .map(|(name, commits)| {
            let current = if *name == shown {
                html!(" aria-current=\"page\"")
            } else {
                Html::default()
            };
            html!(
                "<a href=\"/activity/{}\"{}>{} <small>{}</small></a>",
                name,
                current,
                month_title(name),
                counted(*commits, "commit", "commits")
            )
        })
        .collect();
    html!(
        "<nav class=\"choices\" aria-label=\"Months\">{}</nav>",
        months
    )
}

fn day_section(archive: &Archive, date: &str, day: &Day<'_>) -> Html {
    let records: Html = RECORDS
        .iter()
        .flat_map(|(kind, name, _)| day.of_kind(*kind).map(move |entry| (entry, *name)))
        .map(|(entry, name)| row(&archive.index, entry, name, &Html::default()))
        .collect();
    let records = if records.is_empty() {
        records
    } else {
        html!("<ul class=\"rows\">{}</ul>", records)
    };
    let commits: Html = day
        .commits
        .iter()
        .map(|commit| {
            let (scope, subject) = split_subject(&commit.subject);
            html!(
                "<li><time>{}</time><span class=\"scope\">{}</span>\
                 <a href=\"{}\">{}</a><code>{}</code></li>",
                commit.time,
                scope,
                Kind::Commit.url(commit.short()),
                subject,
                commit.short()
            )
        })
        .collect();
    let commits = if commits.is_empty() {
        commits
    } else {
        html!("<ul class=\"commits\">{}</ul>", commits)
    };
    html!(
        "<section class=\"day\" id=\"{}\"><h3>{} <small>{}</small></h3>{}{}</section>",
        date,
        date,
        day.tally(),
        records,
        commits
    )
}

/// "feat(world): players walk" as "feat(world)" and "players walk".
fn split_subject(subject: &str) -> (&str, &str) {
    subject
        .split_once(": ")
        .filter(|(scope, _)| !scope.contains(' '))
        .unwrap_or(("", subject))
}

/// The page of one commit.
pub(crate) fn commit(archive: &Archive, commit: &Commit, changes: &[Change]) -> Page {
    let index = &archive.index;
    let url = Kind::Commit.url(commit.short());
    let about = facts(&[
        ("Commit", code(&commit.hash)),
        ("Author", fact(&commit.author)),
        ("Date", html!("{} {}", commit.day, commit.time)),
        (
            "Day",
            html!(
                "<a href=\"/activity/{}#{}\">Everything of that day</a>",
                month(&commit.day),
                commit.day
            ),
        ),
    ]);
    let files: Html = changes
        .iter()
        .map(|change| {
            let path = match index.find(&change.path) {
                Some(entry) => html!("<a href=\"{}\">{}</a>", entry.url, change.path),
                None => fact(&change.path),
            };
            html!(
                "<li><span>{}</span> <code>{}</code></li>",
                change.what,
                path
            )
        })
        .collect();
    let text = html!(
        "{}<h2>{}</h2><ul class=\"files\">{}</ul>",
        Reader::new(index, "").text(&commit.body),
        counted(changes.len(), "file", "files"),
        files
    );
    let links = index
        .at_url(&url)
        .map_or_else(Html::default, |at| links(index, at));
    Page {
        title: commit.subject.clone(),
        section: Some(Section::Activity),
        body: html!(
            "{}{}",
            heading(&trail_of(Kind::Commit), &fact(&commit.subject)),
            detail(&about, &text, &links)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_subject_is_split_only_at_its_scope() {
        assert_eq!(split_subject("feat(world): a: b"), ("feat(world)", "a: b"));
        assert_eq!(split_subject("Fix this: now"), ("", "Fix this: now"));
        assert_eq!(split_subject("no scope"), ("", "no scope"));
    }

    #[test]
    fn a_day_says_what_it_has() {
        let run = Entry::new(Kind::Run, "a", "A");
        let day = Day {
            records: vec![&run, &run],
            commits: Vec::new(),
        };
        assert_eq!(day.tally(), "2 runs");
    }
}
