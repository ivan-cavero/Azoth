//! Stability: how often a run answered its question, what failed, what crashed and what is
//! blocked. Every number comes from runs, findings, pending items and decisions that exist.

use crate::{
    archive::{Archive, Decision, percent},
    calendar::{day_number, month, month_title, next_month},
    html::{Html, counted, html, thousands},
    index::{Entry, Kind},
    page::{Page, Section, counted_link, heading, row, rows},
    record::{Finding, Pending, PendingState, RunResult, ServerDay},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Fewer runs than this at a point or in a bucket is shown as a small sample.
const SMALL_SAMPLE: usize = 10;
/// The recent window whose rate is shown beside the cumulative one.
const RECENT_WINDOW: usize = 10;
/// How many architecture decisions the page shows.
const RECENT_DECISIONS: usize = 5;

/// How many runs of each result a set of runs has.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Counts {
    runs: usize,
    confirmed: usize,
    refuted: usize,
    inconclusive: usize,
    failed: usize,
}

impl Counts {
    fn add(&mut self, result: RunResult) {
        self.runs += 1;
        match result {
            RunResult::Confirmed => self.confirmed += 1,
            RunResult::Refuted => self.refuted += 1,
            RunResult::Inconclusive => self.inconclusive += 1,
            RunResult::Failed => self.failed += 1,
        }
    }

    fn absorb(&mut self, other: Self) {
        self.runs += other.runs;
        self.confirmed += other.confirmed;
        self.refuted += other.refuted;
        self.inconclusive += other.inconclusive;
        self.failed += other.failed;
    }

    fn unconfirmed(&self) -> usize {
        self.refuted + self.inconclusive + self.failed
    }

    fn is_small(&self) -> bool {
        self.runs > 0 && self.runs < SMALL_SAMPLE
    }
}

/// A share as the tool writes it, or nothing when there is no run to divide by.
fn rate(part: usize, total: usize) -> Option<String> {
    (total > 0).then(|| percent(part, total))
}

/// One run as the page and the JSON need it.
#[derive(Debug, Clone)]
struct RunLine {
    id: String,
    date: String,
    title: String,
    result: RunResult,
}

/// Everything the page and the JSON say, counted once.
struct Model<'a> {
    runs: Vec<RunLine>,
    total: Counts,
    /// Cumulative counts, one point for each date that has a run, oldest first.
    points: Vec<(String, Counts)>,
    /// Raw counts for every calendar month from the first run to the last.
    buckets: Vec<(String, Counts)>,
    recent: Counts,
    recent_runs: usize,
    recent_from: Option<String>,
    recent_to: Option<String>,
    crashes: Vec<(&'a str, &'a Finding)>,
    blockers: Vec<(&'a str, &'a Pending)>,
    closed: Vec<(&'a str, &'a Pending)>,
    decisions: Vec<(&'a str, &'a Decision)>,
}

/// A crash is a finding whose title says so. Findings have no crash field.
fn crash_title(title: &str) -> bool {
    title.to_ascii_lowercase().contains("crash")
}

/// Raw counts for every calendar month from the first run to the last.
fn month_buckets(runs: &[RunLine]) -> Vec<(String, Counts)> {
    let mut by_month: BTreeMap<String, Counts> = BTreeMap::new();
    for run in runs {
        by_month
            .entry(month(&run.date).to_owned())
            .or_default()
            .add(run.result);
    }
    let mut buckets = Vec::new();
    if let (Some(first), Some(last)) = (
        by_month.keys().next().cloned(),
        by_month.keys().next_back().cloned(),
    ) {
        let mut current = first;
        loop {
            let counts = by_month.get(&current).copied().unwrap_or_default();
            buckets.push((current.clone(), counts));
            if current == last {
                break;
            }
            current = next_month(&current);
        }
    }
    buckets
}

fn model(archive: &Archive) -> Model<'_> {
    let mut runs: Vec<RunLine> = archive
        .runs
        .iter()
        .map(|(name, text)| RunLine {
            id: name.clone(),
            date: text.record.date.clone(),
            title: text.record.title.clone(),
            result: text.record.result,
        })
        .collect();
    runs.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.id.cmp(&b.id)));

    let mut total = Counts::default();
    let mut points: Vec<(String, Counts)> = Vec::new();
    for run in &runs {
        total.add(run.result);
        match points.last_mut() {
            Some((date, counts)) if date == &run.date => counts.add(run.result),
            _ => {
                let mut counts = Counts::default();
                counts.add(run.result);
                points.push((run.date.clone(), counts));
            }
        }
    }
    let mut running = Counts::default();
    for (_, counts) in &mut points {
        running.absorb(*counts);
        *counts = running;
    }

    let buckets = month_buckets(&runs);
    let start = runs.len().saturating_sub(RECENT_WINDOW);
    let recent_slice = &runs[start..];
    let mut recent = Counts::default();
    for run in recent_slice {
        recent.add(run.result);
    }

    let mut crashes: Vec<(&str, &Finding)> = archive
        .findings
        .iter()
        .filter(|(_, text)| crash_title(&text.record.title))
        .map(|(name, text)| (name.as_str(), &text.record))
        .collect();
    crashes.sort_by(|a, b| b.1.date.cmp(&a.1.date).then_with(|| a.0.cmp(b.0)));

    let mut blockers: Vec<(&str, &Pending)> = archive
        .pending
        .iter()
        .filter(|(_, text)| text.record.state == PendingState::Blocked)
        .map(|(name, text)| (name.as_str(), &text.record))
        .collect();
    blockers.sort_by(|a, b| a.0.cmp(b.0));

    let mut closed: Vec<(&str, &Pending)> = archive
        .pending
        .iter()
        .filter(|(_, text)| {
            matches!(
                text.record.state,
                PendingState::Done | PendingState::Dropped
            )
        })
        .map(|(name, text)| (name.as_str(), &text.record))
        .collect();
    closed.sort_by(|a, b| {
        a.1.state
            .key()
            .cmp(b.1.state.key())
            .then_with(|| a.0.cmp(b.0))
    });

    let mut decisions: Vec<(&str, &Decision)> = archive
        .decisions
        .iter()
        .map(|(number, decision)| (number.as_str(), decision))
        .collect();
    decisions.sort_by(|a, b| b.1.date.cmp(&a.1.date).then_with(|| b.0.cmp(a.0)));

    Model {
        recent_runs: recent_slice.len(),
        recent_from: recent_slice.first().map(|run| run.date.clone()),
        recent_to: recent_slice.last().map(|run| run.date.clone()),
        runs,
        total,
        points,
        buckets,
        recent,
        crashes,
        blockers,
        closed,
        decisions,
    }
}
fn entry<'a>(archive: &'a Archive, kind: Kind, name: &str) -> Option<&'a Entry> {
    let at = archive.index.at_url(&kind.url(name))?;
    Some(&archive.index.entries[at])
}

fn small_note(counts: Counts) -> String {
    if counts.runs == 0 {
        "No runs".to_owned()
    } else if counts.is_small() {
        "Small sample (fewer than 10 runs)".to_owned()
    } else {
        String::new()
    }
}

pub(crate) fn page(archive: &Archive) -> Page {
    let model = model(archive);
    Page {
        title: "Stability".to_owned(),
        section: Some(Section::Stability),
        body: html!(
            "{}<p class=\"lead\">Did a run answer its question, or did it fail, come back \
             inconclusive, or refute it? Nothing here is typed in: every number is counted from \
             runs, findings, pending items and decisions in the repository.</p>\
             {}{}{}{}{}{}{}{}{}",
            heading(&[], &html!("Stability")),
            keys(&model),
            server_section(&archive.server_history),
            rate_section(&model),
            method_section(&model),
            not_confirmed_section(archive, &model),
            crash_section(archive, &model),
            blocker_section(archive, &model),
            closed_section(archive, &model),
            decision_section(archive, &model)
        ),
    }
}
/// The four numbers a person should see first.
fn keys(model: &Model<'_>) -> Html {
    let total = model.total;
    let unconfirmed_rate = rate(total.unconfirmed(), total.runs).unwrap_or_else(|| "—".to_owned());
    let failed_rate = rate(total.failed, total.runs).unwrap_or_else(|| "—".to_owned());
    let items = [
        (
            "Runs",
            thousands(total.runs),
            "one record, one result".to_owned(),
            "/runs".to_owned(),
        ),
        (
            "Not confirmed",
            format!(
                "{} of {}",
                thousands(total.unconfirmed()),
                thousands(total.runs)
            ),
            format!(
                "{unconfirmed_rate} · refuted {}, inconclusive {}, failed {}",
                total.refuted, total.inconclusive, total.failed
            ),
            "#runs-not-confirmed".to_owned(),
        ),
        (
            "Failed runs",
            format!("{} of {}", thousands(total.failed), thousands(total.runs)),
            format!("{failed_rate} · the run could not answer"),
            "/runs?state=failed".to_owned(),
        ),
        (
            "Open blockers",
            thousands(model.blockers.len()),
            "pending items marked blocked now · pending records have no date".to_owned(),
            "/pending?state=blocked".to_owned(),
        ),
    ];
    let cards: Html = items
        .iter()
        .map(|(name, figure, note, url)| {
            html!(
                "<div class=\"key\"><dt><a href=\"{}\">{}</a></dt><dd>{} <small>{}</small></dd></div>",
                url,
                name,
                figure,
                note
            )
        })
        .collect();
    html!(
        "<section aria-label=\"At a glance\"><dl class=\"keys\">{}</dl></section>",
        cards
    )
}

/// Totals the server section and its JSON share.
#[derive(Debug, Default)]
struct ServerTotals {
    days: usize,
    peak_players: Option<u64>,
    peak_players_date: Option<String>,
    latest_date: Option<String>,
    latest_tick_avg_us: Option<u64>,
    max_tick_us: Option<u64>,
    max_tick_date: Option<String>,
    tick_samples: u64,
    peer_samples: u64,
    overruns_max: Option<u64>,
    log_files: u64,
}

fn server_totals(days: &[ServerDay]) -> ServerTotals {
    let mut totals = ServerTotals {
        days: days.len(),
        ..ServerTotals::default()
    };
    for day in days {
        if let Some(peak) = day.peak_players
            && totals.peak_players.is_none_or(|current| peak >= current)
        {
            totals.peak_players = Some(peak);
            totals.peak_players_date = Some(day.date.clone());
        }
        if let Some(avg) = day.tick_avg_us {
            totals.latest_tick_avg_us = Some(avg);
            totals.latest_date = Some(day.date.clone());
        }
        if let Some(max) = day.tick_max_us
            && totals.max_tick_us.is_none_or(|current| max > current)
        {
            totals.max_tick_us = Some(max);
            totals.max_tick_date = Some(day.date.clone());
        }
        totals.tick_samples += day.tick_samples;
        totals.peer_samples += day.peer_samples;
        if let Some(overruns) = day.overruns_max {
            totals.overruns_max = Some(totals.overruns_max.unwrap_or_default().max(overruns));
        }
        totals.log_files = totals.log_files.max(day.log_files);
    }
    totals
}

/// Microseconds as milliseconds with three decimals and no float rounding.
fn millis(us: u64) -> String {
    format!("{}.{:03}", us / 1000, us % 1000)
}

fn peak_value(day: &ServerDay) -> Option<u64> {
    day.peak_players
}

fn peak_detail(day: &ServerDay) -> String {
    format!(
        "{}: peak {} players ({} peer samples)",
        day.date,
        day.peak_players
            .map_or_else(|| "—".to_owned(), |value| value.to_string()),
        day.peer_samples
    )
}

fn tick_value(day: &ServerDay) -> Option<u64> {
    day.tick_avg_us
}

fn tick_detail(day: &ServerDay) -> String {
    day.tick_avg_us.map_or_else(
        || format!("{}: no tick summary", day.date),
        |avg| {
            format!(
                "{}: average tick {avg} µs ({}) ms; slowest {}",
                day.date,
                millis(avg),
                day.tick_max_us
                    .map_or_else(|| "—".to_owned(), |max| format!("{} ms", millis(max)))
            )
        },
    )
}

/// One line chart drawn at a fixed scale; the table beside it carries every value.
#[expect(
    clippy::too_many_lines,
    reason = "the axes, grid, labels and markers of one small SVG chart stay together"
)]
fn server_chart(
    days: &[ServerDay],
    value: fn(&ServerDay) -> Option<u64>,
    detail: fn(&ServerDay) -> String,
    unit: &str,
    label: &str,
) -> Html {
    const WIDTH: usize = 720;
    const HEIGHT: usize = 200;
    const LEFT: usize = 46;
    const RIGHT: usize = 18;
    const TOP: usize = 18;
    const BOTTOM: usize = 34;
    let plot_width = WIDTH - LEFT - RIGHT;
    let plot_height = HEIGHT - TOP - BOTTOM;
    let first = day_number(&days[0].date).unwrap_or(0);
    let last = day_number(&days[days.len() - 1].date).unwrap_or(first);
    let top = days.iter().filter_map(value).max().unwrap_or(1).max(1);
    let marks: Vec<u64> = if top <= 5 {
        (0..=top).collect()
    } else {
        (0..=4).map(|i| top * i / 4).collect()
    };
    let x_of = |date: &str| -> usize {
        let day = day_number(date).unwrap_or(first);
        if last == first {
            LEFT + plot_width / 2
        } else {
            LEFT + (day - first) * plot_width / (last - first)
        }
    };
    let y_of = |value: u64| -> usize {
        let scaled = u64::try_from(plot_height)
            .ok()
            .map_or(0, |height| (value * height / top) as usize);
        TOP + plot_height - scaled.min(plot_height)
    };
    let grid: Html = marks
        .iter()
        .rev()
        .map(|mark| {
            let y = y_of(*mark);
            html!(
                "<line class=\"grid-line\" x1=\"{}\" x2=\"{}\" y1=\"{}\" y2=\"{}\"/>
                 <text class=\"axis-text\" x=\"{}\" y=\"{}\">{}{}</text>",
                LEFT,
                WIDTH - RIGHT,
                y,
                y,
                LEFT - 8,
                y + 4,
                mark,
                unit
            )
        })
        .collect();
    let step = days.len().div_ceil(5).max(1);
    let labels: Html = days
        .iter()
        .enumerate()
        .filter(|(at, _)| *at == 0 || at + 1 == days.len() || at % step == 0)
        .map(|(_, day)| {
            let short = day.date.get(5..).unwrap_or(&day.date);
            html!(
                "<text class=\"axis-text\" x=\"{}\" y=\"{}\" text-anchor=\"middle\">{}</text>",
                x_of(&day.date),
                HEIGHT - 10,
                short
            )
        })
        .collect();
    let points: Vec<(String, usize, usize)> = days
        .iter()
        .filter_map(|day| {
            let value = value(day)?;
            Some((day.date.clone(), x_of(&day.date), y_of(value)))
        })
        .collect();
    let line = points
        .iter()
        .map(|(_, x, y)| format!("{x},{y}"))
        .collect::<Vec<_>>()
        .join(" ");
    let markers: Html = days
        .iter()
        .filter(|day| value(day).is_some())
        .map(|day| {
            let value = value(day).unwrap_or_default();
            html!(
                "<circle class=\"dot-unconfirmed\" cx=\"{}\" cy=\"{}\" r=\"3.5\">
                 <title>{}</title></circle>",
                x_of(&day.date),
                y_of(value),
                detail(day)
            )
        })
        .collect();
    html!(
        "<figure class=\"rate-figure\"><svg class=\"rate-chart\" viewBox=\"0 0 {} {}\" \
         role=\"img\" aria-label=\"{}\">{}{}<polyline class=\"line-unconfirmed\" \
         points=\"{}\"/>{}</svg><figcaption>{}</figcaption></figure>",
        WIDTH,
        HEIGHT,
        label,
        grid,
        labels,
        line,
        markers,
        label
    )
}

fn server_table(days: &[ServerDay]) -> Html {
    let rows: Html = days
        .iter()
        .map(|day| {
            let peak = day.peak_players.map_or_else(|| "—".to_owned(), |value| value.to_string());
            let avg_micros = day.tick_avg_us.map_or_else(|| "—".to_owned(), |value| value.to_string());
            let avg_millis = day.tick_avg_us.map_or_else(|| "—".to_owned(), millis);
            let max_millis = day.tick_max_us.map_or_else(|| "—".to_owned(), millis);
            let overruns = day.overruns_max.map_or_else(|| "—".to_owned(), |value| value.to_string());
            html!(
                "<tr><th scope=\"row\">{}</th><td class=\"number\">{}</td><td class=\"number\">{}</td>
                 <td class=\"number\">{}</td><td class=\"number\">{}</td><td class=\"number\">{}</td>
                 <td class=\"number\">{}</td><td class=\"number\">{}</td><td class=\"number\">{}</td></tr>",
                day.date,
                peak,
                day.peer_samples,
                day.tick_samples,
                avg_micros,
                avg_millis,
                max_millis,
                overruns,
                day.log_files
            )
        })
        .collect();
    html!(
        "<div class=\"table\"><table><thead><tr><th scope=\"col\">Date (UTC)</th>
         <th scope=\"col\">Peak players</th><th scope=\"col\">Peer samples</th>
         <th scope=\"col\">Tick summaries</th><th scope=\"col\">Avg tick (µs)</th>
         <th scope=\"col\">Avg tick (ms)</th><th scope=\"col\">Slowest tick (ms)</th>
         <th scope=\"col\">Overruns seen</th><th scope=\"col\">Logs</th></tr></thead>
         <tbody>{}</tbody></table></div>",
        rows
    )
}

fn server_section(days: &[ServerDay]) -> Html {
    if days.is_empty() {
        return html!(
            "<section class=\"rate server\" id=\"server\"><h2>Server health over time</h2>
             <p>No daily server metrics are recorded yet. Run <code>server_history</code> to
             write <code>research/progress/server-history.jsonl</code> from the world logs.</p></section>"
        );
    }
    let totals = server_totals(days);
    let peak = totals.peak_players.map_or_else(
        || "—".to_owned(),
        |value| thousands(usize::try_from(value).unwrap_or(usize::MAX)),
    );
    let peak_note = match (&totals.peak_players_date, totals.peak_players) {
        (Some(date), Some(_)) => format!("highest concurrent peers seen · {date}"),
        _ => "no peer sample recorded".to_owned(),
    };
    let latest_avg = totals
        .latest_tick_avg_us
        .map_or_else(|| "—".to_owned(), |avg| format!("{} ms", millis(avg)));
    let latest_note = match &totals.latest_date {
        Some(date) => format!("average tick duration · {date}"),
        None => "no tick summary recorded".to_owned(),
    };
    let slowest = totals
        .max_tick_us
        .map_or_else(|| "—".to_owned(), |us| format!("{} ms", millis(us)));
    let slowest_note = match &totals.max_tick_date {
        Some(date) => format!("slowest single tick observed · {date}"),
        None => "no tick summary recorded".to_owned(),
    };
    let keys = html!(
        "<dl class=\"keys\"><div class=\"key\"><dt>Peak players</dt><dd>{} <small>{}</small></dd></div>
         <div class=\"key\"><dt>Days recorded</dt><dd>{} <small>daily UTC aggregates from {} world logs</small></dd></div>
         <div class=\"key\"><dt>Latest average tick</dt><dd>{} <small>{}</small></dd></div>
         <div class=\"key\"><dt>Slowest tick</dt><dd>{} <small>{}</small></dd></div></dl>",
        peak,
        peak_note,
        thousands(totals.days),
        totals.log_files,
        latest_avg,
        latest_note,
        slowest,
        slowest_note
    );
    let table = server_table(days);
    html!(
        "<section class=\"rate server\" id=\"server\"><h2>Server health over time <small>from the world
         server summaries</small></h2>{}
         <h3>Peak players per day</h3>{}
         <h3>Average server tick over time</h3>{}
         {}<p class=\"source\">Daily aggregates from
         <code>research/progress/server-history.jsonl</code>. Peak players is the highest
         <code>world-state: peers=</code> sample of the day; average and slowest tick come from
         <code>world tick summary</code> lines; one tick budget is 20 ms. The raw logs stay
         local and are never read or served by this site.</p></section>",
        keys,
        server_chart(
            days,
            peak_value,
            peak_detail,
            "",
            "Peak concurrent players per day"
        ),
        server_chart(
            days,
            tick_value,
            tick_detail,
            " µs",
            "Average server tick duration per day in microseconds"
        ),
        table
    )
}

fn rate_section(model: &Model<'_>) -> Html {
    if model.points.is_empty() {
        return html!(
            "<section class=\"rate\" id=\"rate\"><h2>Error rate over time</h2>\
             <p>No readable run is in <code>research/runs/</code> yet, so there is no rate.</p></section>"
        );
    }
    let recent_rate =
        rate(model.recent.unconfirmed(), model.recent.runs).unwrap_or_else(|| "—".to_owned());
    let recent_note = if model.recent.is_small() {
        " Small sample (fewer than 10 runs)."
    } else {
        ""
    };
    let dates = match (&model.recent_from, &model.recent_to) {
        (Some(from), Some(to)) => format!(" ({from} to {to})"),
        _ => String::new(),
    };
    let recent = format!(
        "Latest {} runs{}: {} of {} not confirmed ({recent_rate}).{recent_note}",
        model.recent_runs,
        dates,
        model.recent.unconfirmed(),
        model.recent.runs
    );
    let bucket_rows: Html = model
        .buckets
        .iter()
        .map(|(name, counts)| {
            let unconfirmed = rate(counts.unconfirmed(), counts.runs).map_or_else(
                || "—".to_owned(),
                |value| format!("{} ({value})", counts.unconfirmed()),
            );
            let failed = rate(counts.failed, counts.runs).unwrap_or_else(|| "—".to_owned());
            html!(
                "<tr><th scope=\"row\">{}</th><td class=\"number\">{}</td><td class=\"number\">{}</td>\
                 <td class=\"number\">{}</td><td class=\"number\">{}</td><td class=\"number\">{}</td>\
                 <td class=\"number\">{}</td><td class=\"number\">{}</td><td class=\"note\">{}</td></tr>",
                month_title(name),
                counts.runs,
                counts.confirmed,
                counts.refuted,
                counts.inconclusive,
                counts.failed,
                unconfirmed,
                failed,
                small_note(*counts)
            )
        })
        .collect();
    let point_rows: Html = model
        .points
        .iter()
        .map(|(date, counts)| {
            let unconfirmed = rate(counts.unconfirmed(), counts.runs).unwrap_or_default();
            let failed = rate(counts.failed, counts.runs).unwrap_or_default();
            html!(
                "<tr><th scope=\"row\">{}</th><td class=\"number\">{}</td><td class=\"number\">{}</td>\
                 <td class=\"number\">{}</td><td class=\"number\">{}</td><td class=\"number\">{}</td>\
                 <td class=\"number\">{}</td><td class=\"number\">{}</td><td class=\"number\">{}</td>\
                 <td class=\"note\">{}</td></tr>",
                date,
                counts.runs,
                counts.confirmed,
                counts.refuted,
                counts.inconclusive,
                counts.failed,
                counts.unconfirmed(),
                unconfirmed,
                failed,
                small_note(*counts)
            )
        })
        .collect();
    html!(
        "<section class=\"rate\" id=\"rate\"><h2>Error rate over time <small>cumulative, from \
         research/runs/*.md</small></h2>{}\
         <p class=\"rolling\">{}</p>\
         <h3>Raw counts by month</h3>{}\
         <details><summary class=\"ef-disclosure\">Cumulative counts at every run date \
         <small>{}</small></summary>{}</details>\
         <p class=\"source\">A run that answered yes is confirmed; no is refuted; a failed run \
         could not answer (crash, bad setup); an inconclusive run did not answer. The lines count \
         runs from the first date to each date, so days without a run keep the previous value.</p>\
         </section>",
        rate_chart(&model.points),
        recent,
        buckets_table(&bucket_rows),
        counted(model.points.len(), "point", "points"),
        points_table(&point_rows)
    )
}

fn buckets_table(rows: &Html) -> Html {
    html!(
        "<div class=\"table\"><table><thead><tr><th scope=\"col\">Month</th>\
         <th scope=\"col\">Runs</th><th scope=\"col\">Confirmed</th><th scope=\"col\">Refuted</th>\
         <th scope=\"col\">Inconclusive</th><th scope=\"col\">Failed</th>\
         <th scope=\"col\">Not confirmed</th><th scope=\"col\">Failed rate</th>\
         <th scope=\"col\">Sample</th></tr></thead><tbody>{}</tbody></table></div>",
        rows
    )
}

fn points_table(rows: &Html) -> Html {
    html!(
        "<div class=\"table\"><table><thead><tr><th scope=\"col\">Date</th>\
         <th scope=\"col\">Runs</th><th scope=\"col\">Confirmed</th><th scope=\"col\">Refuted</th>\
         <th scope=\"col\">Inconclusive</th><th scope=\"col\">Failed</th>\
         <th scope=\"col\">Not confirmed</th><th scope=\"col\">Not confirmed rate</th>\
         <th scope=\"col\">Failed rate</th><th scope=\"col\">Sample</th></tr></thead>\
         <tbody>{}</tbody></table></div>",
        rows
    )
}

/// The cumulative lines and the points they join. Drawn at a fixed scale so the decline can
/// be compared across dates; the tables beside it carry every value.
fn rate_chart(points: &[(String, Counts)]) -> Html {
    const WIDTH: usize = 720;
    const HEIGHT: usize = 240;
    const LEFT: usize = 46;
    const RIGHT: usize = 18;
    const TOP: usize = 18;
    const BOTTOM: usize = 34;
    let plot_width = WIDTH - LEFT - RIGHT;
    let plot_height = HEIGHT - TOP - BOTTOM;
    let first = day_number(&points[0].0).unwrap_or(0);
    let last = day_number(&points[points.len() - 1].0).unwrap_or(first);
    let x_of = |date: &str| -> usize {
        let day = day_number(date).unwrap_or(first);
        if last == first {
            LEFT + plot_width / 2
        } else {
            LEFT + (day - first) * plot_width / (last - first)
        }
    };
    let y_of = |part: usize, total: usize| -> usize {
        let share = (part * 1000).checked_div(total).unwrap_or(0);
        TOP + plot_height - share * plot_height / 1000
    };
    let grid: Html = [0usize, 25, 50, 75, 100]
        .iter()
        .map(|mark| {
            let y = TOP + plot_height - *mark * plot_height / 100;
            html!(
                "<line class=\"grid-line\" x1=\"{}\" x2=\"{}\" y1=\"{}\" y2=\"{}\"/>\
                 <text class=\"axis-text\" x=\"{}\" y=\"{}\">{}</text>",
                LEFT,
                WIDTH - RIGHT,
                y,
                y,
                LEFT - 8,
                y + 4,
                format!("{mark}%")
            )
        })
        .collect();
    let line = |part: fn(&Counts) -> usize| -> String {
        points
            .iter()
            .map(|(date, counts)| format!("{},{}", x_of(date), y_of(part(counts), counts.runs)))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let step = points.len().div_ceil(5).max(1);
    let labels: Html = points
        .iter()
        .enumerate()
        .filter(|(at, _)| *at == 0 || at + 1 == points.len() || at % step == 0)
        .map(|(_, (date, _))| {
            let short = date.get(5..).unwrap_or(date);
            html!(
                "<text class=\"axis-text\" x=\"{}\" y=\"{}\" text-anchor=\"middle\">{}</text>",
                x_of(date),
                HEIGHT - 10,
                short
            )
        })
        .collect();
    let markers: Html = points
        .iter()
        .map(|(date, counts)| {
            let share = rate(counts.unconfirmed(), counts.runs).unwrap_or_default();
            html!(
                "<circle class=\"dot-unconfirmed\" cx=\"{}\" cy=\"{}\" r=\"3.5\">\
                 <title>{}: {} of {} runs not confirmed ({})</title></circle>",
                x_of(date),
                y_of(counts.unconfirmed(), counts.runs),
                date,
                counts.unconfirmed(),
                counts.runs,
                share
            )
        })
        .collect();
    html!(
        "<figure class=\"rate-figure\"><svg class=\"rate-chart\" viewBox=\"0 0 {} {}\" \
         role=\"img\" aria-label=\"Cumulative run error rate by date\">{}{}<polyline \
         class=\"line-unconfirmed\" points=\"{}\"/><polyline class=\"line-failed\" points=\"{}\"/>\
         {}</svg><figcaption><span class=\"legend-item\"><span class=\"swatch \
         line-unconfirmed\"></span>Not confirmed: refuted + inconclusive + failed</span>\
         <span class=\"legend-item\"><span class=\"swatch line-failed\"></span>Failed \
         only</span></figcaption></figure>",
        WIDTH,
        HEIGHT,
        grid,
        labels,
        line(Counts::unconfirmed),
        line(|counts| counts.failed),
        markers
    )
}

fn method_section(model: &Model<'_>) -> Html {
    html!(
        "<section class=\"method ef-panel\" id=\"method\"><h2>How this is counted</h2><ul>\
         <li>One unit is one readable run in <code>research/runs/*.md</code>. It counts on its \
         <code>date</code>, with its <code>result</code>. There are {} now.</li>\
         <li>Not confirmed = refuted + inconclusive + failed. A rate is that part over all \
         runs. The lines are cumulative: every run on or before a date is added, and a day \
         without a run keeps the previous value, not zero.</li>\
         <li>Monthly rows run from the first run to the last; a month with no run stays at zero. \
         Fewer than {} runs at a point or in a bucket is marked small sample.</li>\
         <li>Documented crashes are findings whose title contains <code>crash</code> (case-insensitive: \
         <code>crash</code>, <code>crashes</code> or <code>crashed</code>). Findings have no crash \
         field, so a crash mentioned only in body text is not counted.</li>\
         <li>Open blockers are pending items with state <code>blocked</code>, as of now. Pending \
         records carry no date, so they are not drawn over time.</li>\
         <li>Server health is aggregated by UTC day in \
         <code>research/progress/server-history.jsonl</code>, written by the \
         <code>server_history</code> tool from world server logs. Peak players is the highest \
         <code>world-state: peers=</code> sample of a day; average tick is the mean of the \
         <code>world tick summary</code> averages; the slowest tick is the highest \
         <code>max_us</code>; overruns seen is the highest cumulative <code>overruns</code> \
         value in a summary. Raw logs are never served.</li>
         <li>Decisions are the architecture decision records, newest first.</li></ul>\
         <p class=\"source\">Machine-readable: <a href=\"/api/stability.json\">/api/stability.json</a> \
         carries the same counts, rates and method.</p></section>",
        counted(model.total.runs, "run", "runs"),
        SMALL_SAMPLE
    )
}

fn not_confirmed_section(archive: &Archive, model: &Model<'_>) -> Html {
    let entries: Vec<&Entry> = model
        .runs
        .iter()
        .rev()
        .filter(|run| run.result != RunResult::Confirmed)
        .filter_map(|run| entry(archive, Kind::Run, &run.id))
        .collect();
    let list = if entries.is_empty() {
        html!("<p>Every run so far confirmed its question.</p>")
    } else {
        rows(&archive.index, entries.into_iter())
    };
    html!(
        "<section id=\"runs-not-confirmed\"><h2>Runs that did not confirm <small>{}</small></h2>\
         <p>Newest first: refuted, inconclusive and failed runs. Each opens its question, setup, \
         result and what was not tested.</p>{}</section>",
        counted(model.total.unconfirmed(), "run", "runs"),
        list
    )
}

fn crash_section(archive: &Archive, model: &Model<'_>) -> Html {
    let entries: Vec<&Entry> = model
        .crashes
        .iter()
        .filter_map(|(name, _)| entry(archive, Kind::Finding, name))
        .collect();
    let list = if entries.is_empty() {
        html!("<p>No finding has <code>crash</code> in its title.</p>")
    } else {
        rows(&archive.index, entries.into_iter())
    };
    html!(
        "<section id=\"crashes\"><h2>Documented crashes <small>{}</small></h2>\
         <p>Findings whose title contains <code>crash</code> (case-insensitive: also \
         <code>crashes</code> or <code>crashed</code>). This title filter is the only clean \
         derivation from the records; a crash has no field of its own.</p>{}</section>",
        counted(model.crashes.len(), "finding", "findings"),
        list
    )
}

fn blocker_section(archive: &Archive, model: &Model<'_>) -> Html {
    let list: Html = model
        .blockers
        .iter()
        .filter_map(|(name, item)| {
            let found = entry(archive, Kind::Pending, name)?;
            let note = item
                .blocked_by
                .as_deref()
                .map_or_else(|| item.area.clone(), |block| format!("blocked by {block}"));
            Some(row(&archive.index, found, &note, &Html::default()))
        })
        .collect();
    let list = if list.is_empty() {
        html!("<p>No pending item is blocked now.</p>")
    } else {
        html!("<ul class=\"rows\">{}</ul>", list)
    };
    html!(
        "<section id=\"blockers\"><h2>Open blockers <small>{}</small></h2>\
         <p>Pending items with state <code>blocked</code>, as of now. Pending records carry no \
         date, so they are listed and not drawn over time.</p>{}</section>",
        counted(model.blockers.len(), "item", "items"),
        list
    )
}

fn closed_section(archive: &Archive, model: &Model<'_>) -> Html {
    let entries: Vec<&Entry> = model
        .closed
        .iter()
        .filter_map(|(name, _)| entry(archive, Kind::Pending, name))
        .collect();
    let list = if entries.is_empty() {
        html!("<p>No pending item is closed yet.</p>")
    } else {
        rows(&archive.index, entries.into_iter())
    };
    html!(
        "<details id=\"closed\"><summary class=\"ef-disclosure\">Closed and dropped pending items \
         <small>{}</small></summary><p>Pending records carry no date; these are listed in \
         alphabetical order.</p>{}</details>",
        counted(model.closed.len(), "item", "items"),
        list
    )
}

fn decision_section(archive: &Archive, model: &Model<'_>) -> Html {
    let entries: Vec<&Entry> = model
        .decisions
        .iter()
        .take(RECENT_DECISIONS)
        .filter_map(|(number, _)| entry(archive, Kind::Decision, number))
        .collect();
    let list = if entries.is_empty() {
        html!("<p>No decision is recorded.</p>")
    } else {
        rows(&archive.index, entries.into_iter())
    };
    let all = counted_link(model.decisions.len(), "decision", "decisions", "/decisions");
    html!(
        "<section id=\"decisions\"><h2>Recent decisions <small>newest first</small></h2>\
         <p>What was decided and why. Showing {} of {}.</p>{}</section>",
        RECENT_DECISIONS.min(model.decisions.len()),
        all,
        list
    )
}

fn not_confirmed_json(model: &Model<'_>) -> Vec<Value> {
    model
        .runs
        .iter()
        .rev()
        .filter(|run| run.result != RunResult::Confirmed)
        .map(|run| {
            json!({
                "id": run.id,
                "date": run.date,
                "title": run.title,
                "result": run.result.key(),
                "url": Kind::Run.url(&run.id),
            })
        })
        .collect()
}

fn crashes_json(model: &Model<'_>) -> Vec<Value> {
    model
        .crashes
        .iter()
        .map(|(name, finding)| {
            json!({
                "id": finding.id,
                "date": finding.date,
                "title": finding.title,
                "status": finding.status.state().label.to_ascii_lowercase(),
                "url": Kind::Finding.url(name),
            })
        })
        .collect()
}

fn blockers_json(model: &Model<'_>) -> Vec<Value> {
    model
        .blockers
        .iter()
        .map(|(name, item)| {
            json!({
                "id": item.id,
                "title": item.title,
                "area": item.area,
                "priority": item.priority.label().to_ascii_lowercase(),
                "blocked_by": item.blocked_by,
                "url": Kind::Pending.url(name),
            })
        })
        .collect()
}

fn closed_json(model: &Model<'_>) -> Vec<Value> {
    model
        .closed
        .iter()
        .map(|(name, item)| {
            json!({
                "id": item.id,
                "title": item.title,
                "state": item.state.key(),
                "area": item.area,
                "url": Kind::Pending.url(name),
            })
        })
        .collect()
}

fn decisions_json(model: &Model<'_>) -> Vec<Value> {
    model
        .decisions
        .iter()
        .map(|(number, decision)| {
            json!({
                "number": number,
                "date": decision.date,
                "title": decision.title,
                "status": decision.status,
                "state": decision.state().label,
                "url": Kind::Decision.url(number),
            })
        })
        .collect()
}

fn method_json() -> Value {
    json!({
        "runs": "One unit is one readable record in research/runs/*.md, placed on its date with its result.",
        "unconfirmed_rate": "(refuted + inconclusive + failed) / all runs. Cumulative points add every run on or before each date.",
        "failure_rate": "failed / all runs. Cumulative points add every run on or before each date.",
        "buckets": "Calendar months from the first run to the last; months with no runs are kept at zero.",
        "small_sample": format!("Points and buckets with fewer than {SMALL_SAMPLE} runs have small_sample true. Days without runs are not zero."),
        "recent": format!("The last {RECENT_WINDOW} runs in date order, with name as the tie-breaker."),
        "crash_findings": "Findings whose title contains 'crash' (case-insensitive, so also 'crashes' or 'crashed'). Findings have no crash field.",
        "open_blockers": "Pending items with state blocked, as of now. Pending records have no date.",
        "decisions": "Architecture decision records, newest date first.",
        "server_history": "Daily aggregates from research/progress/server-history.jsonl, written by the server_history tool from local world server logs. peak_players is the highest world-state peers sample of a UTC day; tick_avg_us is the mean of the world tick summary cumulative averages; tick_max_us is the highest max_us; overruns_max is the highest cumulative overruns count seen; raw logs are never served.",
    })
}

pub(crate) fn data(archive: &Archive) -> Value {
    let model = model(archive);
    let total = model.total;
    let recent = json!({
        "window": RECENT_WINDOW,
        "runs": model.recent.runs,
        "confirmed": model.recent.confirmed,
        "refuted": model.recent.refuted,
        "inconclusive": model.recent.inconclusive,
        "failed": model.recent.failed,
        "unconfirmed": model.recent.unconfirmed(),
        "unconfirmed_percent": rate(model.recent.unconfirmed(), model.recent.runs),
        "failure_percent": rate(model.recent.failed, model.recent.runs),
        "small_sample": model.recent.is_small(),
        "from": model.recent_from,
        "to": model.recent_to,
    });
    let buckets: Vec<Value> = model
        .buckets
        .iter()
        .map(|(month, counts)| {
            let mut value = state_cell(*counts);
            value["month"] = json!(month);
            value
        })
        .collect();
    let cumulative: Vec<Value> = model
        .points
        .iter()
        .map(|(date, counts)| {
            let mut value = state_cell(*counts);
            value["date"] = json!(date);
            value
        })
        .collect();
    let not_confirmed = not_confirmed_json(&model);
    let crashes = crashes_json(&model);
    let blockers = blockers_json(&model);
    let closed = closed_json(&model);
    let decisions = decisions_json(&model);
    let open_blockers = blockers.len();
    let server_totals = server_totals(&archive.server_history);
    let server_summary = server_summary_json(&server_totals);
    let server_history = server_history_json(&archive.server_history);
    json!({
        "method": method_json(),
        "summary": {
            "runs": total.runs,
            "confirmed": total.confirmed,
            "refuted": total.refuted,
            "inconclusive": total.inconclusive,
            "failed": total.failed,
            "unconfirmed": total.unconfirmed(),
            "unconfirmed_percent": rate(total.unconfirmed(), total.runs),
            "failure_percent": rate(total.failed, total.runs),
            "small_sample": total.is_small(),
            "small_sample_threshold": SMALL_SAMPLE,
            "recent": recent,
            "open_blockers": open_blockers,
            "crash_findings": crashes.len(),
            "closed_pending": closed.len(),
            "decisions": decisions.len(),
        },
        "buckets": buckets,
        "cumulative": cumulative,
        "runs_not_confirmed": not_confirmed,
        "crash_findings": crashes,
        "open_blockers": blockers,
        "closed_pending": closed,
        "decisions": decisions,
        "server_summary": server_summary,
        "server_history": server_history,
    })
}

fn server_summary_json(totals: &ServerTotals) -> Value {
    json!({
        "days": totals.days,
        "peak_players": totals.peak_players,
        "peak_players_date": totals.peak_players_date,
        "latest_date": totals.latest_date,
        "latest_tick_avg_us": totals.latest_tick_avg_us,
        "max_tick_us": totals.max_tick_us,
        "max_tick_date": totals.max_tick_date,
        "tick_summaries": totals.tick_samples,
        "peer_samples": totals.peer_samples,
        "overruns_max": totals.overruns_max,
        "log_files": totals.log_files,
    })
}

fn server_history_json(days: &[ServerDay]) -> Vec<Value> {
    days.iter()
        .map(|day| {
            json!({
                "date": day.date,
                "peak_players": day.peak_players,
                "frozen_peak": day.frozen_peak,
                "peer_samples": day.peer_samples,
                "tick_samples": day.tick_samples,
                "tick_avg_us": day.tick_avg_us,
                "tick_max_us": day.tick_max_us,
                "overruns_max": day.overruns_max,
                "ticks_max": day.ticks_max,
                "log_files": day.log_files,
                "first_at": day.first_at,
                "last_at": day.last_at,
            })
        })
        .collect()
}

/// One set of counts as JSON, without its date or month.
fn state_cell(counts: Counts) -> Value {
    json!({
        "runs": counts.runs,
        "confirmed": counts.confirmed,
        "refuted": counts.refuted,
        "inconclusive": counts.inconclusive,
        "failed": counts.failed,
        "unconfirmed": counts.unconfirmed(),
        "unconfirmed_percent": rate(counts.unconfirmed(), counts.runs),
        "failure_percent": rate(counts.failed, counts.runs),
        "small_sample": counts.is_small(),
    })
}
#[cfg(test)]
mod tests {
    use super::*;

    fn line(date: &str, result: RunResult) -> RunLine {
        RunLine {
            id: format!("run-{date}"),
            date: date.to_owned(),
            title: "A question".to_owned(),
            result,
        }
    }

    #[test]
    fn a_rate_needs_runs_and_small_samples_are_marked() {
        assert_eq!(rate(1, 3), Some("33.3%".to_owned()));
        assert_eq!(millis(48), "0.048");
        assert_eq!(millis(63_159), "63.159");
        assert_eq!(rate(0, 0), None);
        assert!(
            !Counts::default().is_small(),
            "a month without runs is not a sample"
        );
        let mut counts = Counts::default();
        counts.add(RunResult::Failed);
        assert!(counts.is_small());
        for result in [
            RunResult::Confirmed,
            RunResult::Refuted,
            RunResult::Inconclusive,
            RunResult::Failed,
        ] {
            counts.add(result);
        }
        assert_eq!(counts.runs, 5);
        // Two failed, one refuted and one inconclusive.
        assert_eq!(counts.unconfirmed(), 4);
        assert!(counts.is_small());
        for _ in 0..5 {
            counts.add(RunResult::Confirmed);
        }
        assert!(!counts.is_small());
    }

    #[test]
    fn buckets_keep_a_month_without_runs_and_points_add_up() {
        let runs = vec![
            line("2026-10-14", RunResult::Confirmed),
            line("2026-10-14", RunResult::Refuted),
            line("2026-12-24", RunResult::Failed),
        ];
        let mut by_month: BTreeMap<String, Counts> = BTreeMap::new();
        for run in &runs {
            by_month
                .entry(month(&run.date).to_owned())
                .or_default()
                .add(run.result);
        }
        assert_eq!(by_month["2026-10"].runs, 2);
        assert_eq!(by_month["2026-12"].failed, 1);
        assert!(!by_month.contains_key("2026-11"));
        let gap = next_month("2026-10");
        assert_eq!(gap, "2026-11");
    }

    #[test]
    fn only_a_title_with_the_word_crash_counts() {
        assert!(crash_title("A crashes with RegisterEntity assertion"));
        assert!(crash_title("The client CRASH on join"));
        assert!(crash_title("Crash reporting disabled in the build"));
        assert!(!crash_title("A long soak"));
    }

    #[test]
    fn an_empty_archive_has_no_rates() {
        let archive = Archive::default();
        let model = model(&archive);
        assert_eq!(model.total.runs, 0);
        assert!(model.points.is_empty());
        assert!(model.buckets.is_empty());
        let value = data(&archive);
        assert_eq!(value["summary"]["runs"], 0);
        assert!(value["buckets"].as_array().unwrap().is_empty());
        assert_eq!(value["summary"]["unconfirmed_percent"], Value::Null);
    }
}
