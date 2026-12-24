//! Every launch of every client, with its pictures and what was logged about it.
use super::kit::{
    self, CONTROL, Entry, GAP, Look, Mark, PAD, SIDE, VELLUM_100, VELLUM_300, VELLUM_500, act,
    body, caption, card, clock, day_and_time, empty, headline, label, title,
};
use crate::{
    app::{self, Action, CAPTURES, Run, State},
    client,
};
use rune::{El, ScrollSpec, col, row, spacer};

/// The least width of a capture in the strip, so a row shows whole pictures.
const PICTURE: f32 = 160.;

/// The width of each picture in a strip of this much room, so no picture is cut at the edge.
#[expect(
    clippy::cast_precision_loss,
    reason = "counts of pictures, far below 2^23"
)]
fn picture_width(available: f32, count: usize) -> f32 {
    if count == 0 {
        return 0.;
    }
    let fit = ((available + GAP) / (PICTURE + GAP)).floor().max(1.);
    let columns = (count as f32).min(fit);
    ((available - GAP * (columns - 1.)) / columns).max(80.)
}

pub(super) fn page(s: &State, [w, _]: [f32; 2]) -> El {
    let text = match s.runs.as_deref() {
        None => "Reading the launches".into(),
        Some([]) => "No launches yet".into(),
        Some([_]) => "1 launch".into(),
        Some(runs) => format!("{} launches, newest first", runs.len()),
    };
    let folder = act(
        s,
        "open-all",
        "Open the folder",
        Look::Plain,
        None,
        Action::Open(client::sessions()),
    );
    let shown = match s.runs.as_deref() {
        None => card().w_full().grow(1.).child(empty(
            Mark::Unknown,
            "Reading the launches",
            "Each launch of a client keeps its pictures and its log.",
        )),
        Some([]) => card().w_full().grow(1.).child(empty(
            Mark::Off,
            "No launches yet",
            "Launch a client and its pictures and activity are kept here.",
        )),
        Some(runs) => row()
            .w_full()
            .grow(1.)
            .min_h(0.)
            .gap(GAP)
            .child(list(s, runs))
            .children(
                runs.get(s.run)
                    .map(|run| details(s, run, w - SIDE - GAP - 2. * PAD)),
            ),
    };
    col()
        .w_full()
        .h_full()
        .gap(GAP)
        .child(
            row()
                .w_full()
                .h(CONTROL)
                .gap(GAP)
                .center_y()
                .child(headline("Sessions"))
                .child(label(text, VELLUM_300))
                .child(spacer())
                .child(folder),
        )
        .child(shown)
}

fn list(s: &State, runs: &[Run]) -> El {
    let rows = runs.iter().enumerate().map(|(at, run)| {
        let when = day_and_time(run.created_ms, s.now());
        let pictures = match run.captures.len() {
            0 => String::new(),
            1 => "1 picture".into(),
            n => format!("{n} pictures"),
        };
        let name = format!("Client {}, {when}. {pictures}", run.slot);
        let row = kit::choice(format!("run-{at}"), name, 40., move |s| {
            app::open_run(s, at);
        })
        .child(label(format!("Client {}", run.slot), VELLUM_100))
        .child(kit::meta(when, VELLUM_300))
        .child(spacer())
        .child(caption(pictures, VELLUM_500));
        if at == s.run { kit::chosen(row) } else { row }
    });
    kit::choices("Launches")
        .key("runs")
        .w(SIDE)
        .h_full()
        .children(rows)
        .scroll(ScrollSpec::default())
}

fn details(s: &State, run: &Run, width: f32) -> El {
    let last = run.events.last().map_or_else(
        || "Nothing was logged".into(),
        |event| format!("Last entry at {}", clock(event.at_ms)),
    );
    let newest = &run.captures[..run.captures.len().min(CAPTURES)];
    let pictures = if newest.is_empty() {
        body("No pictures in this session", VELLUM_500)
    } else {
        let each = picture_width(width, newest.len());
        let shown = newest.iter().map(|path| kit::capture(s, path, each));
        row()
            .key(format!("strip-{}", s.run))
            .w_full()
            .gap(GAP)
            .children(shown)
            .scroll_x()
    };
    let events = run.events.iter().rev().take(200);
    card()
        .grow(1.)
        .min_w(0.)
        .h_full()
        .child(
            row()
                .w_full()
                .h(CONTROL)
                .gap(GAP)
                .center_y()
                .child(title(format!(
                    "Client {}, {}",
                    run.slot,
                    day_and_time(run.created_ms, s.now())
                )))
                .child(spacer())
                .child(label(last, VELLUM_300))
                .child(act(
                    s,
                    "open-run",
                    "Open its folder",
                    Look::Plain,
                    None,
                    Action::Open(run.path.clone()),
                )),
        )
        .child(pictures)
        .child(kit::log(
            &format!("run-events-{}", s.run),
            "Nothing was logged in this session.",
            events.map(Entry::event).collect(),
        ))
}

#[test]
fn capture_strips_show_whole_columns() {
    let close = |got: f32, want: f32| (got - want).abs() < 0.01;
    // Four pictures fill the card at the smallest window, with no card cut at the edge.
    assert!(close(picture_width(676., 4), 160.));
    // Five leave the fifth to scroll: the first four still fill the card exactly.
    let four = 4. * picture_width(676., 5) + 3. * GAP;
    assert!(close(four, 676.), "{four}");
    // At the large window four bigger pictures fill the card.
    assert!(close(picture_width(1196., 4), 290.));
    assert_eq!(picture_width(676., 0), 0.);
}
