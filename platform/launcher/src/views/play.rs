//! The Play page: the key art with the season's headline and the news, over the dock that
//! holds the world, the progress and the Play button.

use rune::{Color, El, col, el, row, spacer, text};

use crate::art;
use crate::components::{
    Emphasis, Icon, Mark, Size, button_with, corner_ticks, icon, mark, play_button, progress,
};
use crate::data::{self, NEWS, Status};
use crate::state::{Install, Launch, Overlay, Page, Patch, Session, Source, State, time_left};
use crate::tokens::{self, radius, space, type_};

pub(super) fn page(s: &State, width: f32, height: f32, margin: f32) -> El {
    let hero_height = (height - space::DOCK - 1.0).max(0.0);
    col()
        .key("play")
        .w_full()
        .child(hero(s, width, hero_height, margin))
        .child(el().h(1.0).w_full().fill(tokens::hairline()))
        .child(dock(s, margin))
}

/// The sky behind the art: deep at the top, warming at the horizon.
pub(super) fn sky() -> [(f32, Color); 3] {
    [
        (0.0, tokens::SKY_900.color()),
        (0.36, tokens::SKY_700.color()),
        (art::HORIZON, tokens::HORIZON_500.color()),
    ]
}

fn hero(s: &State, width: f32, height: f32, margin: f32) -> El {
    let scrim_left = [
        (0.0, tokens::INK_950.color().alpha(0.72)),
        (0.34, tokens::INK_950.color().alpha(0.4)),
        (0.58, tokens::INK_950.color().alpha(0.0)),
    ];
    let scrim_bottom = [
        (0.0, tokens::INK_900.color().alpha(0.0)),
        (1.0, tokens::INK_900.color().alpha(0.94)),
    ];
    // 520 pt holds "The Shattered Coast" in display-xl on one line at the minimum window.
    let headline_width = (width * 0.5 - margin).clamp(520.0, 540.0);
    let headline = col()
        .key("hero/headline")
        .w(headline_width)
        .gap(12.0)
        .absolute(margin, 44.0)
        .child(text("Season of Embers · Update 1.4").font(type_::META).color(tokens::BRASS_400.color()))
        .child(text("The Shattered Coast").key("hero/title").font(type_::DISPLAY_XL).color(tokens::VELLUM_100.color()))
        .child(
            text("Storms have pulled a new coast out of the fog. Chart it with your company before the tide takes it back.")
                .wrap()
                .font(type_::BODY)
                .color(tokens::VELLUM_300.color()),
        )
        .child(
            row().pt(8.0).child(
                button_with("hero/notes", "Read the update notes", Some(Icon::ChevronRight), Emphasis::Secondary, Size::Regular).on_press(
                    |s: &mut State| {
                        s.page = Page::News;
                        s.article = 0;
                    },
                ),
            ),
        );
    let strip_height = 24.0 + 12.0 + 88.0;
    el().key("hero")
        .role("img")
        .label("Key art: a coast at dusk, a ruined watchtower on the cliff with one lit window")
        .w(width)
        .h(height)
        .clip_rounded(0.0)
        .linear_gradient(std::f32::consts::PI, sky())
        .shape_with(|size, _| art::landscape(size[0], size[1]))
        .child(
            el().size(width, height)
                .absolute(0.0, 0.0)
                .linear_gradient(std::f32::consts::FRAC_PI_2, scrim_left),
        )
        .child(
            el().size(width, height * 0.45)
                .absolute(0.0, height * 0.55)
                .linear_gradient(std::f32::consts::PI, scrim_bottom),
        )
        .child(
            el().size(width, height)
                .absolute(0.0, 0.0)
                .shape_with(|size, _| {
                    corner_ticks(size, 14.0, 14.0, tokens::BRASS_400.color().alpha(0.45))
                }),
        )
        .child(headline)
        .child(
            news_strip(s)
                .w(width - 2.0 * margin)
                .absolute(margin, height - 24.0 - strip_height),
        )
}

fn news_strip(s: &State) -> El {
    let header = row()
        .h(24.0)
        .center_y()
        .child(
            text("News")
                .font(type_::TITLE)
                .color(tokens::VELLUM_100.color()),
        )
        .child(spacer())
        .child(
            button_with(
                "hero/all-news",
                "All news",
                Some(Icon::ChevronRight),
                Emphasis::Quiet,
                Size::Small,
            )
            .on_press(|s: &mut State| s.page = Page::News),
        );
    let mut cards = row().key("hero/news").role("list").label("News").gap(16.0);
    for (i, article) in NEWS.iter().take(3).enumerate() {
        let hovered = s.hovered_news == Some(i);
        cards = cards.child(
            row()
                .key(format!("news/card-{i}"))
                .role("link")
                .label(article.title)
                .focusable(true)
                .grow(1.0)
                .min_w(0.0)
                .h(88.0)
                .padding(8.0)
                .gap(12.0)
                .radius(radius::CARD)
                .fill(tokens::INK_950.color().alpha(0.78))
                .border(
                    1.0,
                    if hovered {
                        tokens::BRASS_400.color().alpha(0.5)
                    } else {
                        tokens::hairline()
                    },
                )
                .hover_fill(tokens::INK_850.color().alpha(0.92))
                .press_scale(0.99)
                .focus_ring(2.0, 2.0, tokens::BRASS_300.color())
                .motion(tokens::motion::STATE_CHANGE)
                .on_hover_change(move |s: &mut State, on, _| {
                    s.hovered_news = if on { Some(i) } else { None }
                })
                .on_press(move |s: &mut State| {
                    s.page = Page::News;
                    s.article = i;
                })
                .child(thumb(article.art, 104.0, 72.0))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .h_full()
                        .gap(4.0)
                        .child(
                            text(article.kind)
                                .font(type_::CAPTION)
                                .color(tokens::BRASS_400.color())
                                .truncate(),
                        )
                        .child(
                            text(article.title)
                                .wrap()
                                .max_lines(2)
                                .font(type_::LABEL)
                                .color(tokens::VELLUM_100.color()),
                        )
                        .child(spacer())
                        .child(
                            text(article.date)
                                .font(type_::META)
                                .color(tokens::VELLUM_500.color()),
                        ),
                ),
        );
    }
    col()
        .key("hero/news-strip")
        .gap(12.0)
        .child(header)
        .child(cards)
}

/// A news picture: the sky gradient with the article's drawing over it.
pub(super) fn thumb(kind: data::Art, width: f32, height: f32) -> El {
    el().size(width, height)
        .radius(4.0)
        .clip_rounded(4.0)
        .linear_gradient(std::f32::consts::PI, sky())
        .shape_with(move |size, _| art::thumbnail(kind, size[0], size[1]))
        .border(1.0, tokens::hairline())
}

// --- Dock ---------------------------------------------------------------------------------

fn dock(s: &State, margin: f32) -> El {
    row()
        .key("dock")
        .h(space::DOCK)
        .w_full()
        .px(margin)
        .gap(32.0)
        .center_y()
        .fill(tokens::INK_950.color())
        .child(world_button(s))
        .child(status(s).grow(1.0).min_w(0.0))
        .child(action(s))
}

pub(super) fn status_mark(status: Status) -> Mark {
    match status {
        Status::Online => Mark::Ok,
        Status::Maintenance => Mark::Held,
        Status::Offline => Mark::Fault,
    }
}

fn world_button(s: &State) -> El {
    let server = s.selected();
    row()
        .key("dock/world")
        .role("button")
        .label(format!(
            "World: {}, {}. Change world",
            server.name,
            server.summary()
        ))
        .help("Choose a world")
        .focusable(true)
        .w(288.0)
        .h(56.0)
        .pl(16.0)
        .pr(12.0)
        .gap(12.0)
        .radius(radius::CONTROL)
        .center_y()
        .fill(tokens::INK_850.color())
        .border(1.0, tokens::hairline())
        .hover_fill(tokens::INK_800.color())
        .hover_border(tokens::BRASS_400.color().alpha(0.45))
        .press_scale(0.99)
        .focus_ring(2.0, 2.0, tokens::BRASS_300.color())
        .motion(tokens::motion::STATE_CHANGE)
        .on_press(|s: &mut State| s.overlay = Overlay::Servers)
        .child(mark(status_mark(server.status), 14.0))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(server.name)
                        .key("dock/world-name")
                        .font(type_::TITLE)
                        .color(tokens::VELLUM_100.color()),
                )
                .child(
                    text(server.summary())
                        .font(type_::META)
                        .color(tokens::VELLUM_300.color())
                        .truncate(),
                ),
        )
        .child(icon(Icon::ChevronDown, tokens::VELLUM_300.color()))
}

/// What the dock says: a title, the figures on the right, and a bar while something runs.
struct Line {
    title: String,
    figures: String,
    detail: String,
    bar: Option<(f32, Color)>,
    fault: bool,
}

fn transfer_line(s: &State, title: &str, paused_title: &str, bar_ink: Color) -> Line {
    let Some(t) = s.transfer() else {
        return Line {
            title: title.to_owned(),
            figures: String::new(),
            detail: String::new(),
            bar: None,
            fault: false,
        };
    };
    let figures = format!("{:.1} of {:.1} GB", t.done_gb, t.total_gb);
    let detail = if t.paused {
        format!("Paused · {:.1} GB left", t.total_gb - t.done_gb)
    } else {
        format!("{:.1} MB/s · {}", t.mb_s, time_left(t.seconds_left))
    };
    let ink = if t.paused {
        tokens::VELLUM_500.color()
    } else {
        bar_ink
    };
    Line {
        title: if t.paused {
            paused_title.to_owned()
        } else {
            title.to_owned()
        },
        figures,
        detail,
        bar: Some((t.done_gb / t.total_gb, ink)),
        fault: false,
    }
}

fn line(s: &State) -> Line {
    let brass = tokens::BRASS_400.color();
    let green = tokens::VERDIGRIS_400.color();
    let plain = |title: String, detail: String| Line {
        title,
        figures: String::new(),
        detail,
        bar: None,
        fault: false,
    };
    let server = s.selected();
    match (s.install, s.patch, s.launch) {
        (Install::Missing, ..) => plain(
            "Not installed".to_owned(),
            format!(
                "{:.1} GB · copy from New World or download",
                data::game::SIZE_GB
            ),
        ),
        (Install::Transferring { .. }, ..) => {
            let (title, paused) = match s.source {
                Source::Original => ("Copying from New World", "Copy paused"),
                Source::Download => ("Downloading Everfall", "Download paused"),
            };
            transfer_line(s, title, paused, brass)
        }
        (Install::Installing { done, repair }, ..) => {
            let files = (41_382.0 * done) as u32;
            let title = match (repair, done < 0.5) {
                (true, _) => "Verifying files",
                (false, true) => "Verifying the copy",
                (false, false) => "Installing",
            };
            Line {
                title: title.to_owned(),
                figures: format!("{:.0}%", done * 100.0),
                detail: format!("{} of 41,382 files checked", thousands(files)),
                bar: Some((done, green)),
                fault: false,
            }
        }
        (_, Patch::Downloading { .. }, _) => transfer_line(
            s,
            &format!("Downloading update {}", data::game::NEXT_VERSION),
            "Update paused",
            brass,
        ),
        (_, Patch::Applying { .. }, Launch::Playing) => plain(
            format!("In the world on {}", server.name),
            format!(
                "Update {} applies when the game closes",
                data::game::NEXT_VERSION
            ),
        ),
        (_, Patch::Applying { done }, _) => Line {
            title: format!("Applying update {}", data::game::NEXT_VERSION),
            figures: format!("{:.0}%", done * 100.0),
            detail: "Almost there; the files are being replaced in place".to_owned(),
            bar: Some((done, green)),
            fault: false,
        },
        (_, Patch::Available, _) => plain(
            format!("Update {} is available", data::game::NEXT_VERSION),
            format!(
                "{:.1} GB · {}",
                data::game::PATCH_GB,
                data::RELEASES[0].title
            ),
        ),
        (_, _, Launch::Starting { done }) => Line {
            title: "Starting Everfall".to_owned(),
            figures: String::new(),
            detail: "Prototype: no game will start".to_owned(),
            bar: Some((done, green)),
            fault: false,
        },
        (_, _, Launch::Playing) => plain(
            format!("In the world on {}", server.name),
            "Sample session · prototype: no game is running".to_owned(),
        ),
        _ if s.session == Session::SignedOut => Line {
            title: "Sign in to play".to_owned(),
            figures: String::new(),
            detail: "Your characters appear once you sign in".to_owned(),
            bar: None,
            fault: true,
        },
        _ if !server.playable() => Line {
            title: format!(
                "{} is {}",
                server.name,
                if server.status == Status::Maintenance {
                    "under maintenance"
                } else {
                    "offline"
                }
            ),
            figures: String::new(),
            detail: "Choose another world to play now".to_owned(),
            bar: None,
            fault: true,
        },
        (_, Patch::Checking { .. }, _) => plain(
            "Ready to play".to_owned(),
            "Checking for updates…".to_owned(),
        ),
        _ => plain(
            "Ready to play".to_owned(),
            format!("Version {} · up to date", s.version),
        ),
    }
}

/// "26,484": English digit grouping for counts.
fn thousands(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn status(s: &State) -> El {
    let line = line(s);
    let mut title = row()
        .h(20.0)
        .gap(8.0)
        .center_y()
        .child(
            text(line.title)
                .key("dock/status")
                .font(type_::TITLE)
                .color(tokens::VELLUM_100.color())
                .truncate(),
        )
        .child(spacer());
    if !line.figures.is_empty() {
        title = title.child(
            text(line.figures)
                .font(type_::META)
                .color(tokens::VELLUM_300.color()),
        );
    }
    let mut block = col()
        .key("dock/progress")
        .role("status")
        .gap(8.0)
        .child(title);
    if let Some((fraction, ink)) = line.bar {
        block = block.child(progress(
            "dock/bar",
            format!("{:.0}%", fraction * 100.0),
            fraction,
            ink,
        ));
    }
    let detail_ink = if line.fault {
        tokens::LACRE_400.color()
    } else {
        tokens::VELLUM_500.color()
    };
    block.child(
        text(line.detail)
            .font(type_::META)
            .color(detail_ink)
            .truncate(),
    )
}

fn action(s: &State) -> El {
    let quiet = |key: &'static str, label: &'static str, glyph: Icon, on: fn(&mut State)| {
        button_with(key, label, Some(glyph), Emphasis::Secondary, Size::Regular)
            .w(space::PLAY_W)
            .h(space::PLAY_H)
            .on_press(on)
    };
    match (s.install, s.patch, s.launch) {
        // The session comes first: an update under way never hides End session.
        (_, _, Launch::Playing) => {
            quiet("dock/play", "End session", Icon::Close, State::end_session)
        }
        (Install::Missing, ..) => play_button("dock/play", "Install", Some(Icon::Download), true)
            .on_press(|s: &mut State| s.overlay = Overlay::Install),
        (Install::Transferring { paused: false, .. }, ..)
        | (_, Patch::Downloading { paused: false, .. }, _) => {
            quiet("dock/play", "Pause", Icon::Pause, State::toggle_pause)
        }
        (Install::Transferring { paused: true, .. }, ..)
        | (_, Patch::Downloading { paused: true, .. }, _) => {
            play_button("dock/play", "Resume", Some(Icon::Download), true)
                .on_press(State::toggle_pause)
        }
        (Install::Installing { .. }, ..) => play_button("dock/play", "Installing", None, false),
        (_, Patch::Available, _) => play_button("dock/play", "Update", Some(Icon::Download), true)
            .on_press(State::begin_patch),
        (_, Patch::Applying { .. }, _) => play_button("dock/play", "Updating", None, false),
        (_, _, Launch::Starting { .. }) => play_button("dock/play", "Starting", None, false),
        _ if s.can_play() => play_button("dock/play", "Play", Some(Icon::Play), true)
            .default_button()
            .help("Prototype: Play shows the launch flow; it does not start the game")
            .on_press(State::play),
        _ => play_button("dock/play", "Play", Some(Icon::Play), false),
    }
}
