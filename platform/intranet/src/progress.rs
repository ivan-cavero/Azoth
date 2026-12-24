//! The first page: the next step, how much is understood and served, and how that changed.

use crate::{
    archive::{Archive, percent},
    calendar::{month, month_title, next_month},
    entries::document_url,
    html::{Html, counted, html, thousands},
    index::Kind,
    library::STATUS,
    markdown::{Reader, section},
    page::{Page, Section, heading, mark, mark_name, spread, state},
    record::{Capability, Day, Knowledge, PendingState, Server, State, System},
};
use serde_json::{Value, json};
use std::{cmp::Reverse, collections::BTreeMap};

pub(crate) fn page(archive: &Archive) -> Page {
    let now = archive.now();
    Page {
        title: "Progress".to_owned(),
        section: Some(Section::Progress),
        body: html!(
            "{}{}{}{}{}{}{}{}",
            heading(&[], &html!("Progress")),
            next_step(archive),
            measures(archive, &now),
            over_time(archive),
            standing(archive),
            systems(archive),
            history(archive, &now),
            totals(archive, &now)
        ),
    }
}

/// One section of STATUS.md with its own heading, or nothing when the file has none.
fn status_section(archive: &Archive, title: &str) -> Html {
    let Some(file) = archive.documents.get(STATUS) else {
        return Html::default();
    };
    section(&file.text, title).map_or_else(Html::default, |found| {
        html!(
            "<div><h2>{}</h2>{}</div>",
            found.heading,
            Reader::new(&archive.index, STATUS).text(found.text)
        )
    })
}

fn next_step(archive: &Archive) -> Html {
    html!(
        "<section class=\"next ef-panel\" aria-label=\"Now\">{}{}\
         <p class=\"source\">From <a href=\"{}\">STATUS.md</a></p></section>",
        status_section(archive, "Next step"),
        status_section(archive, "Goal now"),
        document_url(STATUS)
    )
}

fn standing(archive: &Archive) -> Html {
    html!(
        "<section class=\"standing\" aria-label=\"In words\">{}{}</section>",
        status_section(archive, "What works"),
        status_section(archive, "What does not")
    )
}

/// One state of a measure: what it is called, what it means and how many are in it.
struct Level {
    state: State,
    means: &'static str,
    count: usize,
}

fn measures(archive: &Archive, now: &Day) -> Html {
    let knowledge = Knowledge::ALL.map(|level| Level {
        state: level.state(),
        means: level.means(),
        count: now.knowledge.get(level),
    });
    let server = Server::ALL.map(|level| Level {
        state: level.state(),
        means: level.means(),
        count: now.server.get(level),
    });
    let lab = archive.capabilities().filter(|found| found.lab).count();
    html!(
        "<section class=\"measures\" aria-label=\"Measures\">{}{}\
         <p class=\"caveat\">The percentages cover the {} that the systems list so far, not the \
         whole game, and the list keeps growing. A person has checked {} of them. {} worked only \
         in the lab, with programs that are not the server.</p></section>",
        measure("Understood", "We know what it means", &knowledge, now),
        measure("Served", "Our server does it", &server, now),
        counted(now.capabilities, "capability", "capabilities"),
        now.reviewed,
        lab
    )
}

/// The best state in large, then every state with its count. There are no weights.
fn measure(name: &str, about: &str, levels: &[Level; 4], now: &Day) -> Html {
    let best = levels[3].count;
    let counts: Vec<_> = levels
        .iter()
        .map(|level| (level.state, level.count))
        .collect();
    let rows: Html = levels
        .iter()
        .rev()
        .map(|level| {
            html!(
                "<tr><th scope=\"row\">{}</th><td class=\"number\">{}</td>\
                 <td class=\"number\">{}</td><td class=\"means\">{}</td></tr>",
                state(level.state),
                level.count,
                percent(level.count, now.capabilities),
                level.means
            )
        })
        .collect();
    html!(
        "<div class=\"measure\"><h2>{} <small>{}</small></h2>\
         <p class=\"figure\"><b>{}</b> of {} <span>{}</span></p>{}\
         <table><caption class=\"unseen\">{}: every state</caption><tbody>{}</tbody></table></div>",
        name,
        about,
        best,
        now.capabilities,
        percent(best, now.capabilities),
        spread(&counts),
        name,
        rows
    )
}

/// One section of STATUS.md as plain Markdown, for the JSON API.
fn status_text(archive: &Archive, title: &str) -> Option<String> {
    let file = archive.documents.get(STATUS)?;
    let part = section(&file.text, title)?;
    let text = part.text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// A day's knowledge states as a JSON object.
fn knowledge_json(day: &Day) -> Value {
    let mut map = serde_json::Map::new();
    for level in Knowledge::ALL {
        map.insert(level.key().to_owned(), json!(day.knowledge.get(level)));
    }
    Value::Object(map)
}

fn server_json(day: &Day) -> Value {
    let mut map = serde_json::Map::new();
    for level in Server::ALL {
        map.insert(level.key().to_owned(), json!(day.server.get(level)));
    }
    Value::Object(map)
}

fn day_json(day: &Day) -> Value {
    json!({
        "date": day.date,
        "systems": day.systems,
        "capabilities": day.capabilities,
        "reviewed": day.reviewed,
        "knowledge": knowledge_json(day),
        "server": server_json(day),
        "components": day.components,
        "components_classified": day.components_classified,
        "cards": day.cards,
        "findings": day.findings,
        "runs": day.runs,
        "pending": day.pending,
    })
}

/// Findings and runs counted once on their own record date, by calendar month.
#[derive(Debug, Clone)]
struct MonthRecords {
    month: String,
    findings: usize,
    runs: usize,
    cumulative_findings: usize,
    cumulative_runs: usize,
}

fn records_by_month(archive: &Archive) -> Vec<MonthRecords> {
    let mut by_month: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for text in archive.findings.values() {
        by_month
            .entry(month(&text.record.date).to_owned())
            .or_default()
            .0 += 1;
    }
    for text in archive.runs.values() {
        by_month
            .entry(month(&text.record.date).to_owned())
            .or_default()
            .1 += 1;
    }
    let (Some(first), Some(last)) = (
        by_month.keys().next().cloned(),
        by_month.keys().next_back().cloned(),
    ) else {
        return Vec::new();
    };
    let mut months = Vec::new();
    let mut current = first;
    let (mut findings, mut runs) = (0, 0);
    loop {
        let (new_findings, new_runs) = by_month.get(&current).copied().unwrap_or_default();
        findings += new_findings;
        runs += new_runs;
        months.push(MonthRecords {
            month: current.clone(),
            findings: new_findings,
            runs: new_runs,
            cumulative_findings: findings,
            cumulative_runs: runs,
        });
        if current == last {
            break;
        }
        current = next_month(&current);
    }
    months
}

/// Progress over time: what was saved each day, and the dated records before that.
fn over_time(archive: &Archive) -> Html {
    let mut days: Vec<&Day> = archive.history.iter().collect();
    days.sort_by(|a, b| a.date.cmp(&b.date));
    let snapshots = if days.is_empty() {
        html!(
            "<p class=\"note\">No saved snapshot yet. <code>tools\\blood.ps1 records record \
             &lt;date&gt;</code> saves one line in <code>research/progress/history.jsonl</code> \
             each day.</p>"
        )
    } else {
        let knowledge = stacked_chart("Knowledge", &days, |day| {
            [
                Knowledge::Understood,
                Knowledge::Decoded,
                Knowledge::Identified,
                Knowledge::None,
            ]
            .map(|level| (level.state(), day.knowledge.get(level)))
            .to_vec()
        });
        let server = stacked_chart("Server", &days, |day| {
            [
                Server::Verified,
                Server::Implemented,
                Server::Partial,
                Server::None,
            ]
            .map(|level| (level.state(), day.server.get(level)))
            .to_vec()
        });
        let trends = trends_chart(&days);
        html!(
            "<h3>Saved snapshots <small>{} in research/progress/history.jsonl</small></h3>\
             <p class=\"source\">Each row is a day somebody saved the totals. States are as saved \
             that day; earlier states were never written down.</p><div class=\"snapshots\">{}{}</div>\
             <h3>Counts at each saved snapshot</h3><dl class=\"trends\">{}</dl>",
            counted(days.len(), "day", "days"),
            knowledge,
            server,
            trends
        )
    };
    let months = records_by_month(archive);
    let dated = if months.is_empty() {
        html!("<p class=\"note\">No finding or run has a date yet.</p>")
    } else {
        let findings: usize = months.iter().map(|found| found.findings).sum();
        let runs: usize = months.iter().map(|found| found.runs).sum();
        html!(
            "<div class=\"month-charts\">{}{}</div>\
             <p class=\"source\">Counts each record once on its own date as the records stand now; \
             a record added or corrected later can change a past month. Saved snapshots above are \
             what was recorded on that day.</p>",
            month_figure(
                "Findings by month",
                &months,
                |found| found.findings,
                findings
            ),
            month_figure("Runs by month", &months, |found| found.runs, runs)
        )
    };
    html!(
        "<section id=\"over-time\"><h2>Progress over time</h2>\
         <p>Where we are and how we got here. Saved snapshots chart knowledge, server work and \
         totals; dated records show what existed before the first snapshot.</p>{}<h3>Records by \
         their own dates</h3>{}<p class=\"source\">Machine-readable: <a href=\"/api/progress.json\">\
         /api/progress.json</a>.</p></section>",
        snapshots,
        dated
    )
}

/// Horizontal stacked bars, one per saved snapshot, best state first.
fn stacked_chart(title: &str, days: &[&Day], levels: impl Fn(&Day) -> Vec<(State, usize)>) -> Html {
    let total = days.first().map_or(0, |day| day.capabilities);
    let rows: Html = days
        .iter()
        .map(|day| {
            let counts = levels(day);
            let summary: Vec<String> = counts
                .iter()
                .map(|(found, count)| format!("{count} {}", found.label.to_ascii_lowercase()))
                .collect();
            html!(
                "<div class=\"stack-row\"><span class=\"stack-date\">{}</span><div>{}<p class=\"stack-counts\">{}</p></div></div>",
                day.date,
                stack_svg(&counts, day.capabilities),
                summary.join(" · ")
            )
        })
        .collect();
    let legend: Html = days.first().map_or_else(Html::default, |day| {
        levels(day).iter().map(|(found, _)| state(*found)).collect()
    });
    html!(
        "<figure class=\"snapshot\"><figcaption><h3>{} <small>of {}</small></h3></figcaption>\
         <div class=\"stack-rows\">{}</div><div class=\"legend\">{}</div></figure>",
        title,
        counted(total, "capability", "capabilities"),
        rows,
        legend
    )
}

fn stack_svg(levels: &[(State, usize)], total: usize) -> Html {
    if total == 0 {
        return Html::default();
    }
    let mut done = 0;
    let parts: Html = levels
        .iter()
        .filter_map(|(found, count)| {
            let start = done * 1000 / total;
            done += count;
            let end = done * 1000 / total;
            (end > start).then(|| {
                html!(
                    "<rect class=\"{}\" x=\"{}\" y=\"0\" width=\"{}\" height=\"18\"><title>{}: {} of {} ({})</title></rect>",
                    mark_name(found.mark),
                    start,
                    end - start,
                    found.label,
                    count,
                    total,
                    percent(*count, total)
                )
            })
        })
        .collect();
    html!(
        "<svg class=\"stack\" viewBox=\"0 0 1000 18\" preserveAspectRatio=\"none\" aria-hidden=\"true\">{}</svg>",
        parts
    )
}

fn trends_chart(days: &[&Day]) -> Html {
    type Count = fn(&Day) -> usize;
    let series: [(&str, Count); 4] = [
        ("Capabilities", |day| day.capabilities),
        ("Findings", |day| day.findings),
        ("Runs", |day| day.runs),
        ("Pending", |day| day.pending),
    ];
    series
        .iter()
        .map(|(name, value)| {
            let values: Vec<usize> = days.iter().map(|day| value(day)).collect();
            let latest = values.last().copied().unwrap_or_default();
            let delta = days
                .len()
                .checked_sub(2)
                .map_or_else(Html::default, |before| change(latest, values[before]));
            let delta = if delta.is_empty() && days.len() > 1 {
                html!(" <small>no change</small>")
            } else {
                delta
            };
            let range = match (days.first(), days.last()) {
                (Some(first), Some(last)) => format!("{} to {}", first.date, last.date),
                _ => String::new(),
            };
            html!(
                "<div class=\"trend\"><dt>{}</dt><dd><b>{}</b>{}</dd>{}<p class=\"source\">{}</p></div>",
                name,
                thousands(latest),
                delta,
                sparkline(&values),
                range
            )
        })
        .collect()
}

/// A tiny line of the values, scaled to its own minimum and maximum.
fn sparkline(values: &[usize]) -> Html {
    if values.is_empty() {
        return Html::default();
    }
    const WIDTH: usize = 220;
    const HEIGHT: usize = 56;
    const PAD: usize = 8;
    let least = values.iter().copied().min().unwrap_or_default();
    let most = values.iter().copied().max().unwrap_or_default();
    let x_at = |at: usize| -> usize {
        if values.len() == 1 {
            WIDTH / 2
        } else {
            PAD + at * (WIDTH - 2 * PAD) / (values.len() - 1)
        }
    };
    let y_at = |value: usize| -> usize {
        if most == least {
            HEIGHT / 2
        } else {
            HEIGHT - PAD - (value - least) * (HEIGHT - 2 * PAD) / (most - least)
        }
    };
    let points: Vec<String> = values
        .iter()
        .enumerate()
        .map(|(at, value)| format!("{},{}", x_at(at), y_at(*value)))
        .collect();
    let dots: Html = values
        .iter()
        .enumerate()
        .map(|(at, value)| {
            html!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"3\"><title>{}</title></circle>",
                x_at(at),
                y_at(*value),
                thousands(*value)
            )
        })
        .collect();
    let line = if values.len() > 1 {
        html!("<polyline points=\"{}\"/>", points.join(" "))
    } else {
        Html::default()
    };
    html!(
        "<svg class=\"trend-line\" viewBox=\"0 0 {} {}\" aria-hidden=\"true\">{}{}</svg>",
        WIDTH,
        HEIGHT,
        line,
        dots
    )
}

fn month_figure(
    title: &str,
    months: &[MonthRecords],
    pick: fn(&MonthRecords) -> usize,
    total: usize,
) -> Html {
    let most = months.iter().map(pick).max().unwrap_or_default().max(1);
    let rows: Html = months
        .iter()
        .map(|found| {
            let count = pick(found);
            let width = count * 300 / most;
            let bar = if width > 0 {
                html!(
                    "<rect width=\"{}\" height=\"14\"><title>{}: {}</title></rect>",
                    width,
                    month_title(&found.month),
                    count
                )
            } else {
                Html::default()
            };
            html!(
                "<div class=\"month-row\"><span class=\"month-name\">{}</span>\
                 <svg class=\"month-bar\" viewBox=\"0 0 300 14\" preserveAspectRatio=\"none\" aria-hidden=\"true\">{}</svg>\
                 <span class=\"month-count\">{}</span></div>",
                month_title(&found.month),
                bar,
                count
            )
        })
        .collect();
    html!(
        "<figure class=\"month-figure\"><figcaption>{} <small>{}</small></figcaption>\
         <div class=\"month-bars\">{}</div></figure>",
        title,
        counted(total, "record", "records"),
        rows
    )
}

fn system_json(system: &System) -> Value {
    let (understood, served) = reached(system);
    let url = Kind::System.url(&system.id);
    let items: Vec<Value> = system
        .capabilities
        .iter()
        .map(|capability| {
            json!({
                "id": capability.id,
                "title": capability.title,
                "url": format!("{url}#{}", capability.id),
                "knowledge": capability.knowledge.key(),
                "server": capability.server.key(),
                "lab": capability.lab,
                "reviewed": capability.reviewed,
                "missing": capability.missing,
                "evidence": capability.evidence,
            })
        })
        .collect();
    json!({
        "id": system.id,
        "title": system.title,
        "url": url,
        "why": system.why,
        "understood": understood,
        "served": served,
        "capabilities": system.capabilities.len(),
        "items": items,
    })
}

pub(crate) fn data(archive: &Archive) -> Value {
    let now = archive.now();
    let mut history: Vec<&Day> = archive.history.iter().collect();
    history.sort_by(|a, b| a.date.cmp(&b.date));
    let pending_count = |state: PendingState| archive.pending_in(state);
    let understood = now.knowledge.get(Knowledge::Understood);
    let served = now.server.get(Server::Verified);
    let inventory: Vec<Value> = archive
        .inventory
        .builds
        .iter()
        .map(|build| {
            json!({
                "build": build.build,
                "version": build.version,
                "measured": build.measured,
                "functions": build.functions,
                "code_bytes": build.code_bytes,
                "method": build.method,
            })
        })
        .collect();
    let systems: Vec<Value> = archive.systems.values().map(system_json).collect();
    let months: Vec<Value> = records_by_month(archive)
        .iter()
        .map(|found| {
            json!({
                "month": found.month,
                "findings": found.findings,
                "runs": found.runs,
                "cumulative_findings": found.cumulative_findings,
                "cumulative_runs": found.cumulative_runs,
            })
        })
        .collect();
    json!({
        "totals": {
            "systems": now.systems,
            "capabilities": now.capabilities,
            "reviewed": now.reviewed,
            "knowledge": knowledge_json(&now),
            "server": server_json(&now),
            "lab_only": archive.capabilities().filter(|found| found.lab).count(),
            "components": now.components,
            "components_classified": now.components_classified,
            "cards": now.cards,
            "findings": now.findings,
            "runs": now.runs,
            "pending": {
                "open": pending_count(PendingState::Open),
                "blocked": pending_count(PendingState::Blocked),
                "done": pending_count(PendingState::Done),
                "dropped": pending_count(PendingState::Dropped),
                "unfinished": now.pending,
            },
            "inventory": inventory,
        },
        "measures": {
            "understood": {
                "count": understood,
                "total": now.capabilities,
                "percent": percent(understood, now.capabilities),
            },
            "served": {
                "count": served,
                "total": now.capabilities,
                "percent": percent(served, now.capabilities),
            },
        },
        "goal_now": status_text(archive, "Goal now"),
        "next_step": status_text(archive, "Next step"),
        "status_url": document_url(STATUS),
        "history": history.iter().map(|day| day_json(day)).collect::<Vec<_>>(),
        "systems": systems,
        "records_by_month": months,
        "notes": {
            "totals": "Current live counts, counted as tools\\blood.ps1 records report counts them.",
            "measures": "Percentages cover the capabilities listed by the systems so far; every capability counts the same.",
            "history": "Saved snapshots from research/progress/history.jsonl, oldest first. history.pending is the unfinished count (open + blocked) as saved; states are as saved that day.",
            "systems": "Every system and capability with its knowledge and server state; urls open the HTML pages.",
            "records_by_month": "Findings and runs counted now by their own record dates, not saved snapshots; records added or corrected later can change a past month.",
            "goal_now": "Markdown of the 'Goal now' section of STATUS.md.",
            "next_step": "Markdown of the 'Next step' section of STATUS.md."
        }
    })
}
/// How many capabilities of a system are understood, and how many are served.
pub(crate) fn reached(system: &System) -> (usize, usize) {
    let count = |is_counted: fn(&&Capability) -> bool| {
        system.capabilities.iter().filter(is_counted).count()
    };
    (
        count(|found| found.knowledge == Knowledge::Understood),
        count(|found| found.server == Server::Verified),
    )
}

fn systems(archive: &Archive) -> Html {
    let mut systems: Vec<_> = archive.systems.iter().collect();
    systems.sort_by_key(|(_, system)| {
        let (understood, served) = reached(system);
        (Reverse(served), Reverse(understood), system.title.as_str())
    });
    let rows: Html = systems
        .into_iter()
        .map(|(id, system)| {
            let (understood, served) = reached(system);
            let total = system.capabilities.len();
            html!(
                "<tr><th scope=\"row\"><a href=\"{}\">{}</a></th>\
                 <td><span class=\"count\">{} <small>of {}</small></span> {}</td>\
                 <td><span class=\"count\">{} <small>of {}</small></span> {}</td></tr>",
                Kind::System.url(id),
                system.title,
                understood,
                total,
                marks(
                    &system.capabilities,
                    |found| found.knowledge,
                    Knowledge::state
                ),
                served,
                total,
                marks(&system.capabilities, |found| found.server, Server::state),
            )
        })
        .collect();
    html!(
        "<section class=\"systems\" id=\"systems\"><h2>Systems</h2>\
         <p>{}, the most served first. One mark is one capability: something the game does \
         that can be checked.</p>\
         <div class=\"table\"><table><thead><tr><th scope=\"col\">System</th>\
         <th scope=\"col\">Understood</th><th scope=\"col\">Served</th></tr></thead>\
         <tbody>{}</tbody></table></div></section>",
        counted(archive.systems.len(), "system", "systems"),
        rows
    )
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

/// The saved days, newest first, with today's count above them.
fn history(archive: &Archive, now: &Day) -> Html {
    let mut days: Vec<&Day> = archive.history.iter().collect();
    days.push(now);
    let rows: Html = days
        .iter()
        .enumerate()
        .rev()
        .map(|(at, day)| {
            let before = at.checked_sub(1).map(|at| days[at]);
            let number = |count: fn(&Day) -> usize| {
                let change =
                    before.map_or_else(Html::default, |before| change(count(day), count(before)));
                html!(
                    "<td class=\"number\">{}{}</td>",
                    thousands(count(day)),
                    change
                )
            };
            html!(
                "<tr><th scope=\"row\">{}</th>{}{}{}{}{}{}{}{}</tr>",
                day.date,
                number(|day| day.knowledge.get(Knowledge::Understood)),
                number(|day| day.knowledge.get(Knowledge::Decoded)),
                number(|day| day.server.get(Server::Verified)),
                number(|day| day.capabilities),
                number(|day| day.cards),
                number(|day| day.findings),
                number(|day| day.runs),
                number(|day| day.pending),
            )
        })
        .collect();
    html!(
        "<section id=\"history\"><h2>History</h2>\
         <p>One line for each day somebody saved the totals, with the change since the line \
         before.</p>\
         <div class=\"table\"><table><thead><tr><th scope=\"col\">Day</th>\
         <th scope=\"col\">Understood</th><th scope=\"col\">Decoded</th>\
         <th scope=\"col\">Served</th><th scope=\"col\">Capabilities</th>\
         <th scope=\"col\">Cards</th><th scope=\"col\">Findings</th><th scope=\"col\">Runs</th>\
         <th scope=\"col\">Pending</th></tr></thead><tbody>{}</tbody></table></div></section>",
        rows
    )
}

fn change(now: usize, before: usize) -> Html {
    match now.checked_sub(before) {
        Some(0) => Html::default(),
        Some(more) => html!(" <small>+{}</small>", thousands(more)),
        None => html!(" <small>−{}</small>", thousands(before - now)),
    }
}

fn totals(archive: &Archive, now: &Day) -> Html {
    let pending = |state| archive.pending_in(state);
    let mut items = vec![
        (
            "Pending",
            "/pending",
            html!(
                "{} open, {} blocked",
                pending(PendingState::Open),
                pending(PendingState::Blocked)
            ),
        ),
        ("Findings", "/findings", html!("{}", now.findings)),
        ("Runs", "/runs", html!("{}", now.runs)),
        ("Cards", "/cards", html!("{}", now.cards)),
        (
            "Client components with a system",
            "/components",
            html!("{} of {}", now.components_classified, now.components),
        ),
    ];
    for build in &archive.inventory.builds {
        items.push((
            "Functions in the client",
            "/functions",
            html!(
                "{} <small>client {}</small>",
                thousands(build.functions),
                build.version
            ),
        ));
    }
    let items: Html = items
        .iter()
        .map(|(name, url, value)| {
            html!(
                "<div><dt><a href=\"{}\">{}</a></dt><dd>{}</dd></div>",
                url,
                name,
                value
            )
        })
        .collect();
    html!(
        "<section><h2>Everything counted</h2><dl class=\"ledger\">{}</dl></section>",
        items
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_says_its_direction() {
        assert_eq!(change(20, 18).as_str(), " <small>+2</small>");
        assert_eq!(change(71, 73).as_str(), " <small>−2</small>");
        assert!(change(7, 7).is_empty());
    }
}
