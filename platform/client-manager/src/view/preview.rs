//! All running clients side by side: a live picture, where each one is and who has it.
use super::{
    clients::{holder, live_picture, state},
    kit::{
        CONTROL, GAP, LACRE, Look, Mark, PAD, VELLUM_100, VELLUM_300, VELLUM_500, body, button,
        caption, card, empty, headline, label, mark, meta, point, title,
    },
    map::whereabouts,
};
use crate::{
    app::{self, Page, State},
    metrics::Client,
};
use rune::{El, ScrollSpec, col, row, spacer};

/// A card is never narrower than this: its picture and labels stay readable.
const NARROWEST: f32 = 320.;
/// A single card stops growing here, so one client does not fill the whole window with a poster.
const WIDEST: f32 = 560.;

/// How many cards go side by side and how wide each one is for any number of running clients.
#[expect(
    clippy::cast_precision_loss,
    reason = "counts of cards, far below 2^23"
)]
fn columns(count: usize, width: f32) -> (usize, f32) {
    if count == 0 {
        return (0, 0.);
    }
    let fit = ((width + GAP) / (NARROWEST + GAP)).floor() as usize;
    let columns = count.min(fit.max(1));
    let share = (width - GAP * (columns - 1) as f32) / columns as f32;
    (columns, share.clamp(0., WIDEST))
}

pub(super) fn page(s: &State, [w, _]: [f32; 2]) -> El {
    let running = s.clients();
    let text = match (s.sample.is_none(), running.len()) {
        (true, _) => "Looking for clients".to_owned(),
        (false, 0) => "No client is running".to_owned(),
        (false, 1) => "1 client is running".to_owned(),
        (false, n) => format!("{n} clients are running"),
    };
    let header = row()
        .w_full()
        .h(CONTROL)
        .gap(GAP)
        .center_y()
        .child(headline("Preview"))
        .child(label(text, VELLUM_300));
    let shown = match &s.sample {
        None => empty(
            Mark::Unknown,
            "Looking for clients",
            "The first answer from Windows takes a moment.",
        ),
        Some(_) if running.is_empty() => empty(
            Mark::Off,
            "No client is running",
            "Start a client from the Clients page, or with efm start, and its live picture appears here.",
        ),
        Some(_) => {
            let (count, width) = columns(running.len(), w);
            let rows = running.chunks(count).map(|chunk| {
                row()
                    .w_full()
                    .gap(GAP)
                    .justify_center()
                    .children(chunk.iter().map(|client| client_card(s, client, width)))
            });
            col()
                .key("preview-grid")
                .w_full()
                .grow(1.)
                .min_h(0.)
                .gap(GAP)
                .children(rows)
                .scroll(ScrollSpec::default())
        }
    };
    col().w_full().h_full().gap(GAP).child(header).child(shown)
}

fn detail(name: &str, value: El, height: f32) -> El {
    row()
        .w_full()
        .h(height)
        .gap(GAP)
        .center_y()
        .child(row().w(84.).child(caption(name, VELLUM_500)))
        .child(row().grow(1.).min_w(0.).gap(8.).center_y().child(value))
}

fn position(s: &State, client: &Client) -> El {
    let now = s.now();
    let Some(player) = s.player(client.slot) else {
        return row().gap(8.).center_y().child(mark(Mark::Off)).child(
            caption("Not connected to the server", VELLUM_500)
                .truncate()
                .help("Not connected to the world server"),
        );
    };
    let Some(place) = player.place else {
        return row()
            .gap(8.)
            .center_y()
            .child(mark(Mark::Unknown))
            .child(body("No position yet", VELLUM_500));
    };
    let (sign, words) = whereabouts(player, now);
    let ink = if place.is_old(now) {
        VELLUM_500
    } else {
        VELLUM_100
    };
    row()
        .gap(8.)
        .center_y()
        .child(mark(sign))
        .child(meta(point(place.position), ink).selectable(true))
        .child(
            caption(words.clone(), VELLUM_300)
                .truncate()
                .help_when_truncated(words),
        )
}

fn client_card(s: &State, client: &Client, width: f32) -> El {
    let slot = client.slot;
    let (sign, words) = state(client);
    let ink = if sign == Mark::Bad { LACRE } else { VELLUM_300 };
    let mut who = holder(&client.holder);
    if let Some(probe) = &client.probe {
        who = format!("{who} · probe {}", probe.label);
    }
    let open = move |s: &mut State| app::go(s, Page::Client(slot));
    let inner = (width - 2. * PAD - 2.).max(0.);
    let picture = (inner * 9. / 16.).floor().max(72.);
    let held = label("Held by", VELLUM_500);
    let full_who = who.clone();
    let value_width = (width - 2. * PAD - 2. - 84. - GAP).max(80.);
    card()
        .key(format!("preview-{slot}"))
        .w(width)
        .child(
            row()
                .w_full()
                .gap(8.)
                .center_y()
                .child(mark(sign))
                .child(title(format!("Client {slot}")))
                .child(spacer())
                .child(
                    caption(words.clone(), ink)
                        .truncate()
                        .help_when_truncated(words),
                ),
        )
        .child(live_picture(s, client).h(picture).on_press(open))
        .child(
            col()
                .w_full()
                .gap(4.)
                .child(detail("Position", position(s, client), 24.))
                .child(
                    row()
                        .key(format!("preview-holder-{slot}"))
                        .w_full()
                        .h(40.)
                        .gap(GAP)
                        .center_y()
                        .child(row().w(84.).child(held))
                        .child(
                            body(who, VELLUM_100)
                                .w(value_width)
                                .wrap()
                                .max_lines(2)
                                .help(full_who),
                        ),
                ),
        )
        .child(row().w_full().gap(8.).child(spacer()).child(button(
            format!("open-{slot}"),
            "Details",
            Look::Quiet,
            None,
            open,
        )))
}

#[test]
fn any_number_of_clients_fits_the_grid() {
    let close = |got: f32, want: f32| (got - want).abs() < 0.01;
    assert_eq!(columns(0, 1080.), (0, 0.));
    assert_eq!(columns(1, 1600.), (1, WIDEST));
    assert!(close(columns(1, 1080.).1, WIDEST));
    // Two side by side fill the width at the smallest window.
    let (count, width) = columns(2, 1080.);
    assert_eq!(count, 2);
    assert!(close(width, 534.));
    // Four make three columns, so the last one starts a second row and the grid scrolls.
    let (count, width) = columns(4, 1080.);
    assert_eq!(count, 3);
    assert!(close(width, 352.));
    // Nine are laid out four across at the large size, whatever the count.
    for many in [5, 9, 20, 100] {
        let (count, width) = columns(many, 1600.);
        assert_eq!(count, 4, "{many}");
        assert!((NARROWEST..=WIDEST).contains(&width), "{many}: {width}");
    }
}
