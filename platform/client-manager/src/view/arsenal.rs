//! The live arsenal: named places and routes, scenarios and recent verdicts, as one read page.
use super::kit::{
    self, GAP, LACRE, Look, Mark, SIDE, VELLUM_100, VELLUM_300, VELLUM_500, VERDIGRIS, act, body,
    caption, card, empty, hairline, label, mark, meta, page_header, title,
};
use crate::{
    app::{self, Action, State},
    arsenal::Arsenal,
};
use rune::{El, ScrollSpec, col, el, row, spacer};

fn count_word(n: usize, one: &str, many: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    }
}

fn summary(arsenal: &Arsenal) -> String {
    format!(
        "{}, {}, {}, {}",
        count_word(arsenal.places.len(), "place", "places"),
        count_word(arsenal.routes.len(), "route", "routes"),
        count_word(arsenal.scenarios.len(), "scenario", "scenarios"),
        count_word(arsenal.runs.len(), "result", "results"),
    )
}

pub(super) fn page(s: &State, [_, _]: [f32; 2]) -> El {
    let text = match &s.arsenal {
        None => "Reading the arsenal".to_owned(),
        Some(Err(_)) => "Cannot read the arsenal".to_owned(),
        Some(Ok(arsenal)) => summary(arsenal),
    };
    let shown = match &s.arsenal {
        None => card().w_full().grow(1.).child(empty(
            Mark::Unknown,
            "Reading the arsenal",
            "Places, routes, scenarios and recent results load from the repository.",
        )),
        Some(Err(e)) => card()
            .w_full()
            .grow(1.)
            .child(body(e.clone(), LACRE).wrap()),
        Some(Ok(arsenal)) => content(s, arsenal),
    };
    col()
        .key("arsenal")
        .w_full()
        .h_full()
        .gap(GAP)
        .child(page_header("Arsenal", &text).w_full())
        .child(shown)
}

fn card_list(key: &str, title_text: &str, count: String, rows: Vec<El>) -> El {
    let list = if rows.is_empty() {
        col().w_full().child(body("Nothing yet", VELLUM_500))
    } else {
        col()
            .w_full()
            .min_h(0.)
            .gap(8.)
            .children(rows)
            .scroll(ScrollSpec::default())
    };
    card()
        .key(key)
        .h(178.)
        .grow(1.)
        .min_w(0.)
        .gap(10.)
        .child(
            row()
                .w_full()
                .center_y()
                .child(title(title_text))
                .child(spacer())
                .child(caption(count, VELLUM_500)),
        )
        .child(el().w_full().h(1.).fill(hairline()))
        .child(list)
}

fn content(s: &State, arsenal: &Arsenal) -> El {
    let places = arsenal
        .places
        .iter()
        .map(|place| {
            let yaw = place
                .yaw
                .map_or_else(String::new, |yaw| format!(", yaw {yaw:.2}"));
            col()
                .gap(2.)
                .child(label(place.name.clone(), VELLUM_100))
                .child(
                    row()
                        .w_full()
                        .gap(8.)
                        .child(meta(format!("{}, {}{yaw}", place.x, place.y), VELLUM_300))
                        .child(spacer())
                        .child(caption(place.source.clone(), VELLUM_500).truncate()),
                )
        })
        .collect();
    let routes = arsenal
        .routes
        .iter()
        .map(|route| {
            col()
                .gap(2.)
                .child(label(route.name.clone(), VELLUM_100))
                .child(
                    row()
                        .w_full()
                        .gap(8.)
                        .child(meta(format!("{} waypoints", route.points), VELLUM_300))
                        .child(spacer()),
                )
                .child(caption(route.source.clone(), VELLUM_500).truncate())
        })
        .collect();
    let scenarios = arsenal
        .scenarios
        .iter()
        .map(|scenario| {
            let tag = if scenario.record {
                "recorded"
            } else {
                "actions only"
            };
            col()
                .gap(2.)
                .child(
                    row()
                        .w_full()
                        .gap(8.)
                        .center_y()
                        .child(label(scenario.name.clone(), VELLUM_100))
                        .child(spacer())
                        .child(caption(
                            format!("{} steps · {tag} · {}", scenario.steps, scenario.actor),
                            VELLUM_500,
                        )),
                )
                .child(body(scenario.description.clone(), VELLUM_300).max_lines(2))
        })
        .collect();
    let top = row()
        .w_full()
        .h(178.)
        .gap(GAP)
        .child(card_list(
            "arsenal-places",
            "Places",
            count_word(arsenal.places.len(), "place", "places"),
            places,
        ))
        .child(card_list(
            "arsenal-routes",
            "Routes",
            count_word(arsenal.routes.len(), "route", "routes"),
            routes,
        ))
        .child(card_list(
            "arsenal-scenarios",
            "Scenarios",
            count_word(arsenal.scenarios.len(), "scenario", "scenarios"),
            scenarios,
        ));
    let bottom = row()
        .w_full()
        .grow(1.)
        .min_h(0.)
        .gap(GAP)
        .child(runs(s, arsenal).w(SIDE).h_full())
        .child(details(s, arsenal).grow(1.).min_w(0.).h_full());
    col()
        .w_full()
        .grow(1.)
        .min_h(0.)
        .gap(GAP)
        .child(top)
        .child(bottom)
}

fn runs(s: &State, arsenal: &Arsenal) -> El {
    let rows = arsenal.runs.iter().enumerate().map(|(at, run)| {
        let (sign, ink) = match run.ok {
            Some(true) => (Mark::Good, VERDIGRIS),
            Some(false) => (Mark::Bad, LACRE),
            None => (Mark::Unknown, VELLUM_300),
        };
        let row = kit::choice(
            format!("arsenal-run-{at}"),
            format!(
                "{}, result {}",
                run.name,
                run.verdict.clone().unwrap_or_default()
            ),
            44.,
            move |s| app::open_arsenal(s, at),
        )
        .child(mark(sign))
        .child(
            col()
                .grow(1.)
                .min_w(0.)
                .gap(2.)
                .child(label(run.name.clone(), VELLUM_100).truncate())
                .child(caption(
                    format!(
                        "{} · {} ms",
                        run.verdict.clone().unwrap_or_else(|| "result".into()),
                        run.ms
                    ),
                    ink,
                )),
        );
        if at == s.arsenal_run {
            kit::chosen(row)
        } else {
            row
        }
    });
    kit::choices("Recent results")
        .key("arsenal-runs")
        .w_full()
        .h_full()
        .children(rows)
        .scroll(ScrollSpec::default())
}

fn details(s: &State, arsenal: &Arsenal) -> El {
    let Some(run) = arsenal.runs.get(s.arsenal_run) else {
        return card().child(empty(
            Mark::Off,
            "No recent result",
            "Run a scenario with efm run; its result and verdict appear here.",
        ));
    };
    let (sign, ink) = match run.ok {
        Some(true) => (Mark::Good, VERDIGRIS),
        Some(false) => (Mark::Bad, LACRE),
        None => (Mark::Unknown, VELLUM_300),
    };
    let facts = [
        (
            "Scenario",
            run.scenario.clone().unwrap_or_else(|| "-".into()),
        ),
        ("Verdict", run.verdict.clone().unwrap_or_else(|| "-".into())),
        ("Actions", run.actions.to_string()),
        ("Time", format!("{} ms", run.ms)),
        (
            "Result",
            match run.ok {
                Some(true) => "ok".into(),
                Some(false) => "failed".into(),
                None => "no verdict".into(),
            },
        ),
    ];
    let folder = Action::Open(run.folder.clone());
    let open = act(s, "arsenal-open", "Open folder", Look::Plain, None, folder);
    let text = run
        .text
        .clone()
        .or_else(|| run.error.clone())
        .unwrap_or_else(|| "No details were written".into());
    card()
        .key("arsenal-details")
        .gap(12.)
        .child(
            row()
                .w_full()
                .gap(10.)
                .center_y()
                .child(mark(sign))
                .child(title(run.name.clone()))
                .child(spacer())
                .child(open),
        )
        .child(el().w_full().h(1.).fill(hairline()))
        .child(col().w_full().gap(8.).children(facts.map(|(name, value)| {
            row()
                .w_full()
                .gap(GAP)
                .child(row().w(84.).child(caption(name, VELLUM_500)))
                .child(row().grow(1.).min_w(0.).child(meta(value, ink)))
        })))
        .child(body(text, VELLUM_100).wrap().selectable(true))
        .child(caption("Folder", VELLUM_500))
        .child(
            meta(run.folder.display().to_string(), VELLUM_300)
                .wrap()
                .selectable(true),
        )
        .child(spacer())
}
