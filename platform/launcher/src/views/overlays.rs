//! The two overlays: the world list (a drawer on the right) and the install sheet.

use rune::{Color, El, col, el, row, spacer, text};

use super::play::status_mark;
use crate::components::{
    Emphasis, Icon, Mark, Size, button, button_disabled, corner_ticks, icon, icon_button, mark,
    segmented, switch,
};
use crate::data::{self, Region, SERVERS, Server, Status, game};
use crate::state::{Overlay, Source, State, time_left};
use crate::tokens::{self, radius, space, type_};

fn close(s: &mut State) {
    s.overlay = Overlay::None;
}

// --- World list ---------------------------------------------------------------------------

const REGIONS: [&str; 4] = ["All", "Europe", "Americas", "Asia Pacific"];

fn pick_region(s: &mut State, i: usize) {
    s.region = i.checked_sub(1).map(|i| Region::ALL[i]);
}

pub(super) fn servers(s: &State, width: f32, height: f32) -> El {
    let drawer_width = space::DRAWER.min(width);
    let chosen = s.region.map_or(0, |region| {
        1 + Region::ALL.iter().position(|r| *r == region).unwrap_or(0)
    });
    let header = col()
        .px(24.0)
        .pt(24.0)
        .pb(16.0)
        .gap(16.0)
        .child(
            row()
                .gap(12.0)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(4.0)
                        .child(
                            text("Choose a world")
                                .font(type_::HEADLINE)
                                .color(tokens::VELLUM_100.color()),
                        )
                        .child(
                            text(format!(
                                "{} worlds · your choice is saved on this PC",
                                SERVERS.len()
                            ))
                            .font(type_::META)
                            .color(tokens::VELLUM_500.color()),
                        ),
                )
                .child(icon_button("servers/close", "Close", Icon::Close).on_press(close)),
        )
        .child(segmented(
            "servers/region",
            "Region",
            &REGIONS,
            chosen,
            pick_region,
        ));

    let mut list = col()
        .key("servers/list")
        .role("radiogroup")
        .label("Worlds")
        .px(12.0)
        .pb(24.0)
        .gap(2.0);
    match s.region {
        None => {
            let favorites: Vec<&Server> = s
                .favorites
                .iter()
                .filter_map(|id| data::server(id))
                .collect();
            let recent: Vec<&Server> = s
                .recent
                .iter()
                .filter(|id| !s.favorites.contains(id))
                .filter_map(|id| data::server(id))
                .collect();
            let rest: Vec<&Server> = SERVERS
                .iter()
                .filter(|server| {
                    !s.favorites.contains(&server.id) && !s.recent.contains(&server.id)
                })
                .collect();
            for (title, group) in [
                ("Favorites", favorites),
                ("Recent", recent),
                ("All worlds", rest),
            ] {
                if group.is_empty() {
                    continue;
                }
                list = list.child(section(title));
                for server in group {
                    list = list.child(server_row(s, server));
                }
            }
        }
        Some(region) => {
            list = list.child(section(region.name()));
            for server in SERVERS.iter().filter(|server| server.region == region) {
                list = list.child(server_row(s, server));
            }
        }
    }

    let drawer = col()
        .key("servers")
        .role("dialog")
        .label("Choose a world")
        .w(drawer_width)
        .h(height)
        .fill(tokens::INK_900.color())
        .border(1.0, tokens::hairline())
        .shadow(0.0, 32.0, tokens::INK_950.color().alpha(0.6))
        .child(header)
        .child(el().h(1.0).w_full().fill(tokens::hairline()))
        .child(
            col()
                .grow(1.0)
                .min_h(0.0)
                .scroll(rune::ScrollSpec::default())
                .child(list),
        );
    row()
        .key("servers/layer")
        .size(width, height)
        .child(
            el().key("servers/scrim")
                .grow(1.0)
                .h_full()
                .fill(tokens::INK_950.color().alpha(0.62))
                .on_press(close),
        )
        .child(drawer)
}

fn section(title: &'static str) -> El {
    row().h(36.0).px(12.0).pt(12.0).center_y().child(
        text(title)
            .font(type_::CAPTION)
            .color(tokens::VELLUM_500.color()),
    )
}

fn population(server: &Server) -> El {
    let mut bars = row().gap(2.0).items_end().h(12.0);
    for i in 0..4 {
        let lit = server.status == Status::Online && i < server.population.bars();
        bars = bars.child(
            el().w(3.0)
                .h(4.0 + 2.5 * i as f32)
                .radius(1.0)
                .fill(if lit {
                    tokens::VELLUM_300.color()
                } else {
                    tokens::INK_700.color()
                }),
        );
    }
    let word = match server.status {
        Status::Online if server.queue > 0 => format!("Queue {}", server.queue),
        Status::Online => server.population.word().to_owned(),
        other => other.word().to_owned(),
    };
    row().w(104.0).gap(8.0).center_y().child(bars).child(
        text(word)
            .font(type_::META)
            .color(tokens::VELLUM_300.color()),
    )
}

fn server_row(s: &State, server: &'static Server) -> El {
    let on = s.server == server.id;
    let favorite = s.favorites.contains(&server.id);
    let id = server.id;
    let star = el()
        .key(format!("star/{id}"))
        .role("switch")
        .label(format!("Favorite {}", server.name))
        .help(if favorite {
            "Remove from favorites"
        } else {
            "Add to favorites"
        })
        .checked(favorite)
        .focusable(true)
        .size(28.0, 28.0)
        .radius(radius::CONTROL)
        .center()
        .hover_fill(tokens::VELLUM_100.color().alpha(0.08))
        .focus_ring(2.0, 0.0, tokens::BRASS_300.color())
        .on_press(move |s: &mut State| s.toggle_favorite(id))
        .child(icon(
            if favorite {
                Icon::StarFilled
            } else {
                Icon::Star
            },
            if favorite {
                tokens::BRASS_400.color()
            } else {
                tokens::VELLUM_500.color()
            },
        ));
    let ping_ink = if server.status == Status::Online {
        tokens::VELLUM_100.color()
    } else {
        tokens::VELLUM_500.color()
    };
    row()
        .key(format!("server/{id}"))
        .role("radio")
        .label(format!(
            "{}, {}, {}, {}",
            server.name,
            server.zone,
            server.status.word(),
            server.ping()
        ))
        .checked(on)
        .focusable(true)
        .h(space::ROW)
        .pl(12.0)
        .pr(8.0)
        .gap(12.0)
        .radius(radius::CONTROL)
        .center_y()
        .fill(if on {
            tokens::INK_800.color()
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(if on {
            tokens::INK_800.color()
        } else {
            tokens::INK_850.color()
        })
        .press_scale(0.995)
        .focus_ring(2.0, 0.0, tokens::BRASS_300.color())
        .motion(tokens::motion::STATE_CHANGE)
        .on_press(move |s: &mut State| s.select_server(id))
        .child(
            el().w(2.0)
                .h(24.0)
                .radius(1.0)
                .absolute(0.0, (space::ROW - 24.0) / 2.0)
                .fill(if on {
                    tokens::BRASS_400.color()
                } else {
                    Color::TRANSPARENT
                }),
        )
        .child(mark(status_mark(server.status), 14.0))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(server.name)
                        .font(type_::LABEL)
                        .color(tokens::VELLUM_100.color()),
                )
                .child(
                    text(format!("{} · {}", server.zone, server.kind))
                        .font(type_::META)
                        .color(tokens::VELLUM_500.color())
                        .truncate(),
                ),
        )
        .child(population(server))
        .child(
            row()
                .w(48.0)
                .justify_end()
                .child(text(server.ping()).font(type_::META).color(ping_ink)),
        )
        .child(star)
}

// --- Install sheet ------------------------------------------------------------------------

/// Free space on each sample folder's drive, in GB; C: is too small on purpose.
const FREE_GB: [f32; 3] = [118.0, 41.0, 236.0];
const NEEDED_GB: f32 = 64.0;

fn source_card(s: &State, source: Source) -> El {
    let on = s.source == source;
    let available = source == Source::Download || s.original_linked;
    let (title, detail, figure) = match source {
        Source::Original => (
            "Copy from New World",
            "Uses the copy you own on this PC. That folder is read, never changed.",
            format!(
                "0 GB to download · about {}",
                time_left(game::SIZE_GB * 1024.0 / game::COPY_MB_S).trim_end_matches(" left")
            ),
        ),
        Source::Download => (
            "Download",
            "Fetches every file from the Everfall mirror instead.",
            format!(
                "{:.1} GB · about {}",
                game::SIZE_GB,
                time_left(game::SIZE_GB * 1024.0 / game::DOWNLOAD_MB_S).trim_end_matches(" left")
            ),
        ),
    };
    let dot = el()
        .size(16.0, 16.0)
        .radius(8.0)
        .border(
            1.5,
            if on {
                tokens::BRASS_400.color()
            } else {
                tokens::VELLUM_500.color()
            },
        )
        .center()
        .child(el().size(8.0, 8.0).radius(4.0).fill(if on {
            tokens::BRASS_400.color()
        } else {
            Color::TRANSPARENT
        }));
    let key = match source {
        Source::Original => "install/source-original",
        Source::Download => "install/source-download",
    };
    let mut card = col()
        .key(key)
        .role("radio")
        .label(title)
        .checked(on)
        .grow(1.0)
        .min_w(0.0)
        .padding(16.0)
        .gap(8.0)
        .radius(radius::CARD)
        .fill(if on {
            tokens::INK_800.color()
        } else {
            tokens::INK_850.color()
        })
        .border(
            1.0,
            if on {
                tokens::BRASS_400.color().alpha(0.7)
            } else {
                tokens::hairline()
            },
        )
        .motion(tokens::motion::STATE_CHANGE);
    if available {
        card = card
            .focusable(true)
            .hover_border(tokens::BRASS_400.color().alpha(0.45))
            .focus_ring(2.0, 2.0, tokens::BRASS_300.color())
            .on_press(move |s: &mut State| s.source = source);
    } else {
        card = card.disabled(true);
    }
    card.child(
        row().gap(10.0).center_y().child(dot).child(
            text(title)
                .font(type_::TITLE)
                .color(tokens::VELLUM_100.color()),
        ),
    )
    .child(
        text(detail)
            .wrap()
            .font(type_::BODY_SM)
            .color(tokens::VELLUM_300.color()),
    )
    .child(
        text(figure)
            .font(type_::META)
            .color(tokens::VELLUM_500.color()),
    )
}

fn requirement(name: &'static str, value: String, ok: bool) -> El {
    row()
        .h(28.0)
        .gap(10.0)
        .center_y()
        .child(mark(if ok { Mark::Ok } else { Mark::Fault }, 12.0))
        .child(
            text(name)
                .w(88.0)
                .font(type_::LABEL)
                .color(tokens::VELLUM_100.color()),
        )
        .child(
            text(value)
                .font(type_::META)
                .color(if ok {
                    tokens::VELLUM_300.color()
                } else {
                    tokens::LACRE_400.color()
                })
                .truncate(),
        )
}

pub(super) fn install(s: &State, width: f32, height: f32) -> El {
    let folder = game::FOLDERS[s.folder];
    let drive = &folder[..2];
    let free = FREE_GB[s.folder];
    let fits = free >= NEEDED_GB;
    let disk = format!("{free:.0} GB free on {drive}");
    let requirements = row()
        .key("install/requirements")
        .role("list")
        .label("System check")
        .gap(24.0)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(requirement("Disk space", disk, fits))
                .child(requirement(
                    "Windows",
                    "Windows 11 · 64-bit".to_owned(),
                    true,
                )),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(requirement(
                    "Graphics",
                    "DirectX 12 · 8 GB".to_owned(),
                    true,
                ))
                .child(requirement("Memory", "16 GB".to_owned(), true)),
        );
    let folder_row = row()
        .key("install/folder")
        .h(48.0)
        .pl(14.0)
        .pr(6.0)
        .gap(10.0)
        .radius(radius::CONTROL)
        .center_y()
        .fill(tokens::INK_950.color())
        .border(1.0, tokens::hairline())
        .child(icon(Icon::Folder, tokens::VELLUM_300.color()))
        .child(
            text(folder)
                .font(type_::META)
                .color(tokens::VELLUM_100.color())
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(
            button(
                "install/change-folder",
                "Change",
                Emphasis::Secondary,
                Size::Small,
            )
            .on_press(|s: &mut State| s.folder = (s.folder + 1) % game::FOLDERS.len()),
        );
    let confirm = if fits {
        button_with_default("install/confirm", "Install").on_press(State::begin_install)
    } else {
        button_disabled("install/confirm", "Install", Size::Regular)
    };
    let footer = row()
        .gap(12.0)
        .center_y()
        .child(
            text("Everfall never writes to your New World folder.")
                .wrap()
                .grow(1.0)
                .min_w(0.0)
                .font(type_::BODY_SM)
                .color(tokens::VELLUM_500.color()),
        )
        .child(
            button(
                "install/cancel",
                "Cancel",
                Emphasis::Secondary,
                Size::Regular,
            )
            .on_press(close),
        )
        .child(confirm);
    let sheet = col()
        .key("install")
        .role("dialog")
        .label("Install Everfall")
        .w(space::SHEET.min(width - 48.0))
        .padding(28.0)
        .gap(20.0)
        .radius(radius::SHEET)
        .fill(tokens::INK_900.color())
        .border(1.0, tokens::VELLUM_100.color().alpha(0.12))
        .shadow(16.0, 48.0, tokens::INK_950.color().alpha(0.7))
        .shape_with(|size, _| corner_ticks(size, 10.0, 12.0, tokens::BRASS_400.color().alpha(0.5)))
        .child(
            row()
                .gap(12.0)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(6.0)
                        .child(
                            text("Install Everfall")
                                .font(type_::HEADLINE)
                                .color(tokens::VELLUM_100.color()),
                        )
                        .child(
                            text(format!(
                                "Version {} · {:.1} GB on disk",
                                game::VERSION,
                                game::SIZE_GB
                            ))
                            .font(type_::META)
                            .color(tokens::VELLUM_500.color()),
                        ),
                )
                .child(icon_button("install/close", "Close", Icon::Close).on_press(close)),
        )
        .child(
            row()
                .key("install/source")
                .role("radiogroup")
                .label("Where the files come from")
                .gap(12.0)
                .child(source_card(s, Source::Original))
                .child(source_card(s, Source::Download)),
        )
        .child(
            col()
                .gap(8.0)
                .child(label("Install folder"))
                .child(folder_row),
        )
        .child({
            let mut check = col()
                .gap(4.0)
                .child(label("System check"))
                .child(requirements);
            if !fits {
                check = check.child(
                    text(format!(
                        "Choose a folder on a drive with {NEEDED_GB:.0} GB free to install."
                    ))
                    .key("install/space-reason")
                    .wrap()
                    .font(type_::BODY_SM)
                    .color(tokens::LACRE_400.color()),
                );
            }
            check
        })
        .child(
            row()
                .gap(12.0)
                .center_y()
                .child(
                    text("Create a desktop shortcut")
                        .font(type_::LABEL)
                        .color(tokens::VELLUM_100.color()),
                )
                .child(spacer())
                .child(
                    switch(
                        "install/shortcut",
                        "Create a desktop shortcut",
                        s.desktop_shortcut,
                    )
                    .on_press(|s: &mut State| s.desktop_shortcut = !s.desktop_shortcut),
                ),
        )
        .child(el().h(1.0).w_full().fill(tokens::hairline()))
        .child(footer);
    row()
        .key("install/layer")
        .size(width, height)
        .center()
        .fill(tokens::INK_950.color().alpha(0.72))
        .child(sheet)
}

fn label(title: &'static str) -> El {
    text(title)
        .font(type_::CAPTION)
        .color(tokens::VELLUM_500.color())
}

fn button_with_default(key: &'static str, title: &'static str) -> El {
    button(key, title, Emphasis::Primary, Size::Regular).default_button()
}
