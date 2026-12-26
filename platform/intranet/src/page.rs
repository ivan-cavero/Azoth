//! The frame around every page, and the pieces that pages share.

use crate::{
    html::{Html, counted, html, thousands},
    index::{Entry, Index, Kind},
    markdown::Reader,
    record::{Mark, State},
};
use std::collections::{BTreeMap, BTreeSet};

const SEAL: &str = include_str!("../../../docs/design/assets/everfall-seal.svg");
const WORDMARK: &str = include_str!("../../../docs/design/assets/everfall-wordmark.svg");

/// The status marks (DESIGN.md, "Signature"): the shape says the state without colour. The
/// filled parts say so themselves, because the stylesheet does not reach inside a `use`.
const MARKS: &str = r#"<svg class="symbols" aria-hidden="true">
<symbol id="mark-empty" viewBox="0 0 16 16"><circle cx="8" cy="8" r="6" stroke-dasharray="2.2 2.51"/></symbol>
<symbol id="mark-dot" viewBox="0 0 16 16"><circle cx="8" cy="8" r="6"/><circle fill="currentColor" stroke="none" cx="8" cy="8" r="2"/></symbol>
<symbol id="mark-half" viewBox="0 0 16 16"><circle cx="8" cy="8" r="6"/><path fill="currentColor" stroke="none" d="M8 2a6 6 0 0 0 0 12z"/></symbol>
<symbol id="mark-full" viewBox="0 0 16 16"><circle fill="currentColor" stroke="none" cx="8" cy="8" r="6"/></symbol>
<symbol id="mark-bar" viewBox="0 0 16 16"><circle cx="8" cy="8" r="6"/><path d="M4.8 8h6.4"/></symbol>
<symbol id="mark-cross" viewBox="0 0 16 16"><circle cx="8" cy="8" r="6"/><path d="m5.7 5.7 4.6 4.6m0-4.6-4.6 4.6"/></symbol>
</svg>"#;

/// How many things one page of a long list shows.
pub(crate) const PAGE_SIZE: usize = 200;
/// A longer list of links starts closed.
const OPEN_LINKS: usize = 6;

/// The tabs at the top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Section {
    Progress,
    Stability,
    Activity,
    Dictionary,
    Records,
    Items,
    Map,
}

impl Section {
    const ALL: [Self; 7] = [
        Self::Progress,
        Self::Stability,
        Self::Activity,
        Self::Dictionary,
        Self::Records,
        Self::Items,
        Self::Map,
    ];

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Progress => "Progress",
            Self::Stability => "Stability",
            Self::Activity => "Activity",
            Self::Dictionary => "Dictionary",
            Self::Records => "Records",
            Self::Items => "Items",
            Self::Map => "Map",
        }
    }

    pub(crate) const fn url(self) -> &'static str {
        match self {
            Self::Progress => "/",
            Self::Stability => "/stability",
            Self::Activity => "/activity",
            Self::Dictionary => "/dictionary",
            Self::Records => "/records",
            Self::Items => "/items",
            Self::Map => "/map",
        }
    }

    /// Where the pages of a kind belong.
    pub(crate) const fn of(kind: Kind) -> Self {
        match kind {
            Kind::System => Self::Progress,
            Kind::Commit => Self::Activity,
            Kind::Card
            | Kind::Field
            | Kind::Wire
            | Kind::Component
            | Kind::Function
            | Kind::Type => Self::Dictionary,
            Kind::Finding | Kind::Run | Kind::Pending | Kind::Decision | Kind::Document => {
                Self::Records
            }
        }
    }
}

/// One page, without its frame.
#[derive(Debug)]
pub(crate) struct Page {
    pub(crate) title: String,
    /// The tab it belongs to. A search belongs to none.
    pub(crate) section: Option<Section>,
    pub(crate) body: Html,
}

impl Page {
    /// The whole document. `query` fills the search box.
    pub(crate) fn document(&self, query: &str) -> String {
        let tabs: Html = Section::ALL
            .iter()
            .map(|section| {
                let current = if self.section == Some(*section) {
                    html!(" aria-current=\"page\"")
                } else {
                    Html::default()
                };
                html!(
                    "<a href=\"{}\"{}>{}</a>",
                    section.url(),
                    current,
                    section.name()
                )
            })
            .collect();
        let drawing = |markup: &str| Html::trusted(markup.to_owned());
        let page = html!(
            r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{} · Everfall</title>
<link rel="icon" type="image/svg+xml" href="/icon.svg">
<link rel="stylesheet" href="/design/controls.css">
<link rel="stylesheet" href="/site.css">
<script src="/site.js"></script>
</head>
<body>
<a class="skip" href="#content">Skip to content</a>
{}
<div class="stamp" aria-hidden="true">{}</div>
<header>
<a class="brand" href="/" aria-label="Everfall">{}{}</a>
<nav class="ef-tabs" aria-label="Sections">{}</nav>
<form action="/search" role="search">
<input class="ef-input" id="search" type="search" name="q" value="{}" placeholder="Search a name, 0x8a, FUN_146e65660" aria-label="Search everything" autocomplete="off" spellcheck="false">
</form>
<button id="theme" type="button" aria-pressed="false" hidden>Dark mode</button>
</header>
<main id="content" tabindex="-1">{}</main>
<footer>Read only: this site shows what the repository holds now. Unofficial fan project. Not affiliated with Amazon or Amazon Games.</footer>
</body>
</html>
"##,
            self.title,
            drawing(MARKS),
            drawing(SEAL),
            drawing(SEAL),
            drawing(WORDMARK),
            tabs,
            query,
            self.body,
        );
        page.as_str().to_owned()
    }
}

/// The title of a page, with the way back above it.
pub(crate) fn heading(trail: &[(&str, &str)], title: &Html) -> Html {
    let trail: Html = trail
        .iter()
        .map(|(name, url)| html!("<a href=\"{}\">{}</a> <span>/</span> ", url, name))
        .collect();
    let trail = if trail.is_empty() {
        trail
    } else {
        html!(
            "<nav class=\"trail\" aria-label=\"Where this page is\">{}</nav>",
            trail
        )
    };
    html!(
        "<div class=\"head\">{}<h1>{}</h1><div class=\"ef-divider\" aria-hidden=\"true\"></div></div>",
        trail,
        title
    )
}

/// The way back from a page about one thing of this kind.
pub(crate) fn trail_of(kind: Kind) -> [(&'static str, &'static str); 2] {
    let section = Section::of(kind);
    let list = match kind {
        Kind::System => "/#systems",
        Kind::Card => "/cards",
        Kind::Field => "/fields",
        Kind::Finding => "/findings",
        Kind::Run => "/runs",
        Kind::Pending => "/pending",
        Kind::Decision => "/decisions",
        Kind::Wire => "/wires",
        Kind::Component => "/components",
        Kind::Function => "/functions",
        Kind::Type => "/types",
        Kind::Document => "/documents",
        Kind::Commit => "/commits",
    };
    [(section.name(), section.url()), (kind.plural(), list)]
}

pub(crate) const fn mark_name(mark: Mark) -> &'static str {
    match mark {
        Mark::Empty => "empty",
        Mark::Dot => "dot",
        Mark::Half => "half",
        Mark::Full => "full",
        Mark::Bar => "bar",
        Mark::Cross => "cross",
    }
}

pub(crate) fn mark(mark: Mark) -> Html {
    let name = mark_name(mark);
    html!(
        "<svg class=\"mark {}\" aria-hidden=\"true\"><use href=\"#mark-{}\"/></svg>",
        name,
        name
    )
}

pub(crate) fn state(state: State) -> Html {
    html!(
        "<span class=\"state\">{}{}</span>",
        mark(state.mark),
        state.label
    )
}

/// One thing in a list: its state, its title, a note at the end, and what goes below.
pub(crate) fn row(index: &Index, entry: &Entry, note: &str, more: &Html) -> Html {
    let title = Reader::new(index, "").title(&entry.title);
    let key = if entry.kind.shows_key() && entry.key != entry.title {
        html!("<code>{}</code> ", entry.key)
    } else {
        Html::default()
    };
    let note = if note.is_empty() {
        Html::default()
    } else {
        html!("<span class=\"note\">{}</span>", note)
    };
    html!(
        "<li>{}<a href=\"{}\">{}{}</a>{}{}</li>",
        entry.state.map_or_else(Html::default, state),
        entry.url,
        key,
        title,
        note,
        more
    )
}

pub(crate) fn rows<'a>(index: &Index, entries: impl Iterator<Item = &'a Entry>) -> Html {
    let rows: Html = entries
        .map(|entry| row(index, entry, &entry.note, &Html::default()))
        .collect();
    html!("<ul class=\"rows\">{}</ul>", rows)
}

/// Names and values. A name without a value is left out.
pub(crate) fn facts(facts: &[(&str, Html)]) -> Html {
    let facts: Html = facts
        .iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(name, value)| html!("<div><dt>{}</dt><dd>{}</dd></div>", name, value))
        .collect();
    html!("<dl class=\"facts\">{}</dl>", facts)
}

/// Text that a fact shows as it is, or nothing when it is empty.
pub(crate) fn fact(text: &str) -> Html {
    html!("{}", text)
}

/// An id, a hash or a path. The browser may break it anywhere.
pub(crate) fn code(text: &str) -> Html {
    if text.is_empty() {
        Html::default()
    } else {
        html!("<code>{}</code>", text)
    }
}

/// A page about one thing: what it is at the side, its text, and what it is linked to.
pub(crate) fn detail(facts: &Html, text: &Html, links: &Html) -> Html {
    html!(
        "<div class=\"detail\"><section class=\"about ef-panel\" aria-label=\"About it\">{}</section>\
         <article class=\"text\">{}</article>{}</div>",
        facts,
        text,
        links
    )
}

/// What names a thing, and what it names, in groups that open and close.
pub(crate) fn links(index: &Index, at: usize) -> Html {
    let named_by = link_groups(index, index.linked_from(at));
    let names = link_groups(index, index.links(at));
    if named_by.is_empty() && names.is_empty() {
        return Html::default();
    }
    let part = |title: &str, groups: Html| {
        if groups.is_empty() {
            Html::default()
        } else {
            html!("<h2>{}</h2>{}", title, groups)
        }
    };
    html!(
        "<section class=\"links\" aria-label=\"Links\">{}{}</section>",
        part("Linked from", named_by),
        part("Links to", names)
    )
}

fn link_groups(index: &Index, linked: &BTreeSet<usize>) -> Html {
    let mut groups: BTreeMap<Kind, Vec<&Entry>> = BTreeMap::new();
    for at in linked {
        let entry = &index.entries[*at];
        groups.entry(entry.kind).or_default().push(entry);
    }
    groups
        .into_iter()
        .map(|(kind, entries)| {
            let open = if entries.len() <= OPEN_LINKS {
                html!(" open")
            } else {
                Html::default()
            };
            html!(
                "<details{}><summary class=\"ef-disclosure\">{} <small>{}</small></summary>{}</details>",
                open,
                kind.plural(),
                entries.len(),
                rows(index, entries.into_iter())
            )
        })
        .collect()
}

/// One page of a list, and the links to the others.
pub(crate) fn paged<'a, T>(items: &'a [T], number: &str, url: &str) -> (&'a [T], Html) {
    let last = items.len().div_ceil(PAGE_SIZE).max(1);
    let number = number.parse::<usize>().unwrap_or(1).clamp(1, last);
    let start = (number - 1) * PAGE_SIZE;
    let end = (start + PAGE_SIZE).min(items.len());
    let shown = &items[start..end];
    if last == 1 {
        return (shown, Html::default());
    }
    let separator = if url.contains('?') { "&" } else { "?" };
    let step = |to: usize, relation: &str, name: &str| {
        if (1..=last).contains(&to) {
            html!(
                "<a rel=\"{}\" href=\"{}{}page={}\">{}</a>",
                relation,
                url,
                separator,
                to,
                name
            )
        } else {
            html!("<span>{}</span>", name)
        }
    };
    let pager = html!(
        "<nav class=\"pager\" aria-label=\"Pages\">{}<span>{} to {} of {}</span>{}</nav>",
        step(number - 1, "prev", "Previous"),
        thousands(start + 1),
        thousands(end),
        thousands(items.len()),
        step(number + 1, "next", "Next")
    );
    (shown, pager)
}

/// "110 findings", with a link to them.
pub(crate) fn counted_link(count: usize, one: &str, many: &str, url: &str) -> Html {
    html!("<a href=\"{}\">{}</a>", url, counted(count, one, many))
}

/// A bar cut into the states of one measure, best first. The numbers stand beside it.
pub(crate) fn spread(counts: &[(State, usize)]) -> Html {
    let total: usize = counts.iter().map(|(_, count)| count).sum();
    let mut before = 0;
    let parts: Html = counts
        .iter()
        .rev()
        .filter(|(_, count)| *count > 0)
        .map(|(state, count)| {
            let part = html!(
                "<rect class=\"{}\" x=\"{}\" width=\"{}\" height=\"100%\"><title>{}: {}</title></rect>",
                mark_name(state.mark),
                share(before, total),
                share(*count, total),
                state.label,
                *count
            );
            before += count;
            part
        })
        .collect();
    html!(
        "<svg class=\"spread\" width=\"100%\" height=\"12\" aria-hidden=\"true\">{}</svg>",
        parts
    )
}

/// A length inside a drawing that is as wide as its place: `12.500%`.
pub(crate) fn share(part: usize, whole: usize) -> String {
    let share = (part * 100_000).checked_div(whole).unwrap_or(0);
    format!("{}.{:03}%", share / 1000, share % 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_list_is_cut_into_pages_that_link_to_each_other() {
        let items: Vec<usize> = (0..450).collect();
        let (shown, pager) = paged(&items, "", "/wires");
        assert_eq!((shown[0], shown.len()), (0, 200));
        assert!(pager.as_str().contains("1 to 200 of 450"));
        assert!(pager.as_str().contains("href=\"/wires?page=2\""));
        assert!(!pager.as_str().contains("rel=\"prev\""));
        let (shown, pager) = paged(&items, "99", "/wires?state=named");
        assert_eq!((shown[0], shown.len()), (400, 50));
        assert!(
            pager
                .as_str()
                .contains("href=\"/wires?state=named&amp;page=2\"")
        );
        assert!(paged(&items[..200], "0", "/wires").1.is_empty());
    }

    #[test]
    fn the_search_box_keeps_its_query_as_text() {
        let page = Page {
            title: "<Search>".to_owned(),
            section: None,
            body: Html::default(),
        };
        let document = page.document("\"><script>");
        assert!(document.contains("value=\"&quot;&gt;&lt;script&gt;\""));
        assert!(document.contains("<title>&lt;Search&gt; · Everfall</title>"));
        assert!(!document.contains("aria-current"));
    }

    #[test]
    fn a_share_of_a_drawing_is_exact_enough() {
        assert_eq!(share(1, 8), "12.500%");
        assert_eq!(share(152, 152), "100.000%");
        assert_eq!(share(0, 0), "0.000%");
    }
}
