//! The Items pages: every piece of equipment a player can wear or wield, read from the
//! equipment catalogue (equipment.rs). The grid, the filters and the JSON answer the same
//! question with the same words, so one shared address means the same thing everywhere.

use crate::{
    equipment::{Appearance, Catalog, GearScore, Item, PerkDetail},
    html::{Html, counted, html, thousands, url_part},
    http::{Keep, Request, Response},
    page::{PAGE_SIZE, Page, Section, code, heading, paged},
};
use serde_json::{Map, Value, json};
use std::{cmp::Ordering, collections::BTreeMap, fs};

const HIDE_FLAGGED_PARAM: &str = "hide_flagged";
/// How many items the site search shows before pointing at `/items?q=`.
const SEARCH_LIMIT: usize = 8;

/// How many items a page of `/api/items.json` shows, the same as the grid's own page.
pub(crate) fn is_endpoint(path: &[&str]) -> bool {
    path == ["api", "items.json"]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sort {
    Name,
    Tier,
    Weight,
}

impl Sort {
    fn parse(text: &str) -> Self {
        match text {
            "tier" => Self::Tier,
            "weight" => Self::Weight,
            _ => Self::Name,
        }
    }

    const fn key(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Tier => "tier",
            Self::Weight => "weight",
        }
    }
}

/// What the query string of `/items` or `/api/items.json` asks for.
struct Filter<'a> {
    category: &'a str,
    slot: &'a str,
    kind: &'a str,
    tier: &'a str,
    weight_class: &'a str,
    weight_min: Option<f64>,
    weight_max: Option<f64>,
    number: Option<i64>,
    hide_flagged: bool,
    words: Vec<String>,
    sort: Sort,
}

fn parse_weight(text: &str) -> Option<f64> {
    (!text.is_empty()).then(|| text.parse().ok()).flatten()
}

impl<'a> Filter<'a> {
    fn parse(request: &'a Request) -> Self {
        let words = request
            .value("q")
            .to_ascii_lowercase()
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        Self {
            category: request.value("category"),
            slot: request.value("slot"),
            kind: request.value("type"),
            tier: request.value("tier"),
            weight_class: request.value("weight_class"),
            weight_min: parse_weight(request.value("weight_min")),
            weight_max: parse_weight(request.value("weight_max")),
            number: request.value("number").parse().ok(),
            // Absent (a fresh `/items` visit) defaults to hidden, like the checkbox starting
            // checked; only an explicit `0` (the checkbox's own hidden off-value) turns it off.
            hide_flagged: request.value(HIDE_FLAGGED_PARAM) != "0",
            words,
            sort: Sort::parse(request.value("sort")),
        }
    }

    fn matches(&self, item: &Item) -> bool {
        (self.category.is_empty() || item.category.as_deref() == Some(self.category))
            && (self.slot.is_empty() || item.slots.iter().any(|slot| slot == self.slot))
            && (self.kind.is_empty() || item.kind.as_deref() == Some(self.kind))
            && (self.tier.is_empty() || item.tier.as_deref() == Some(self.tier))
            && (self.weight_class.is_empty()
                || item.weight_class.as_deref() == Some(self.weight_class))
            && self
                .weight_min
                .is_none_or(|min| item.weight.is_some_and(|weight| weight >= min))
            && self
                .weight_max
                .is_none_or(|max| item.weight.is_some_and(|weight| weight <= max))
            && self.number.is_none_or(|number| item.number == Some(number))
            && (!self.hide_flagged || !item.is_test_or_deprecated())
            && item.matches_words(&self.words)
    }

    /// The current filters as a query string, without `page`, to build other addresses from.
    fn query(&self) -> String {
        let mut parts = Vec::new();
        let mut add = |name: &str, value: &str| {
            if !value.is_empty() {
                parts.push(format!("{name}={}", url_part(value)));
            }
        };
        add("category", self.category);
        add("slot", self.slot);
        add("type", self.kind);
        add("tier", self.tier);
        add("weight_class", self.weight_class);
        if let Some(min) = self.weight_min {
            add("weight_min", &format_number(min));
        }
        if let Some(max) = self.weight_max {
            add("weight_max", &format_number(max));
        }
        if let Some(number) = self.number {
            add("number", &number.to_string());
        }
        if !self.hide_flagged {
            add(HIDE_FLAGGED_PARAM, "0");
        }
        let words = self.words.join(" ");
        add("q", &words);
        if self.sort != Sort::Name {
            add("sort", self.sort.key());
        }
        parts.join("&")
    }

    fn url(&self) -> String {
        let query = self.query();
        if query.is_empty() {
            "/items".to_owned()
        } else {
            format!("/items?{query}")
        }
    }
}

/// A number for people: trailing zeros and float noise are cut, so `0.07000000029802322`
/// reads as `0.07` and `640.0` reads as `640`. A magnitude of 1 or more keeps two decimal
/// places; under 1, it keeps two significant digits instead, so a scaling factor like
/// `0.0085` is not rounded away to `0.01`.
fn format_number(value: f64) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    let decimals = if value.abs() < 1.0 {
        (1 - value.abs().log10().floor() as i32).max(0)
    } else {
        2
    };
    let factor = 10f64.powi(decimals);
    let rounded = (value * factor).round() / factor;
    let text = format!("{rounded:.*}", decimals as usize);
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text.is_empty() || text == "-" {
        "0".to_owned()
    } else {
        text.to_owned()
    }
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().collect::<String>() + chars.as_str()
    })
}

/// Splits a `PascalCase` or camelCase name into words, keeping a run of capitals (an acronym
/// like `DEF` or `ID`) together: `DEFStandard` becomes `DEF Standard`, not `D E F Standard`.
fn split_words(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len() + 4);
    for (at, &letter) in chars.iter().enumerate() {
        let previous = at.checked_sub(1).map(|before| chars[before]);
        let next = chars.get(at + 1).copied();
        let starts_a_word = letter.is_uppercase()
            && previous.is_some_and(|letter| !letter.is_whitespace())
            && (previous.is_some_and(|letter| letter.is_lowercase() || letter.is_ascii_digit())
                || next.is_some_and(char::is_lowercase));
        if starts_a_word {
            out.push(' ');
        }
        out.push(letter);
    }
    out
}

/// A slot the game writes as `EquippableMainHand`, read as `Main hand`. The game's own
/// word stays as the `title` wherever this is shown.
fn slot_label(slot: &str) -> String {
    match slot {
        "EquippableTwoHand" => return "Two hands".to_owned(),
        "EquippableToken" => return "Earring".to_owned(),
        _ => {}
    }
    let bare = slot
        .strip_prefix("Equippable")
        .unwrap_or(slot)
        .replace('_', " ");
    capitalize(&split_words(&bare).to_ascii_lowercase())
}

fn slot_span(slot: &str) -> Html {
    html!("<span title=\"{}\">{}</span>", slot, slot_label(slot))
}

fn value_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => "—".to_owned(),
        other => other.to_string(),
    }
}

/// A stat's value for people: a number is cleaned up the same way a fact is, and shown as
/// a percentage only when its name says `chance`. Bytes and text are shown as they are.
fn stat_text(key: &str, value: &Value) -> String {
    match value {
        Value::Bool(flag) => if *flag { "Yes" } else { "No" }.to_owned(),
        _ => match value.as_f64() {
            Some(number) if key.to_ascii_lowercase().contains("chance") => {
                format!("{}%", format_number(number * 100.0))
            }
            Some(number) => format_number(number),
            None => value_text(value),
        },
    }
}

fn tier_key(item: &Item) -> f64 {
    item.tier
        .as_deref()
        .and_then(|text| text.parse().ok())
        .unwrap_or(f64::MAX)
}

fn sort_order(a: &Item, b: &Item, sort: Sort) -> Ordering {
    let primary = match sort {
        Sort::Name => Ordering::Equal,
        Sort::Tier => tier_key(a)
            .partial_cmp(&tier_key(b))
            .unwrap_or(Ordering::Equal),
        Sort::Weight => {
            let (one, other) = (a.weight.unwrap_or(f64::MAX), b.weight.unwrap_or(f64::MAX));
            one.partial_cmp(&other).unwrap_or(Ordering::Equal)
        }
    };
    primary
        .then_with(|| a.display_name().cmp(b.display_name()))
        .then_with(|| a.id.cmp(&b.id))
}

/// Matching items in the chosen order, an item with no real name or no icon moved after the
/// rest. Whether an item is a placeholder is found once per item, not on every comparison.
fn sort_matched<'a>(catalog: &Catalog, matched: Vec<&'a Item>, sort: Sort) -> Vec<&'a Item> {
    let mut keyed: Vec<(bool, &Item)> = matched
        .into_iter()
        .map(|item| (is_placeholder(catalog, item), item))
        .collect();
    keyed.sort_by(|(a_placeholder, a), (b_placeholder, b)| {
        a_placeholder
            .cmp(b_placeholder)
            .then_with(|| sort_order(a, b, sort))
    });
    keyed.into_iter().map(|(_, item)| item).collect()
}

/// How many items carry each value of one field, in the order they were met.
fn facet<'a>(
    items: impl Iterator<Item = &'a Item>,
    key: impl Fn(&'a Item) -> Option<&'a str>,
) -> Vec<(&'a str, usize)> {
    let mut counts: BTreeMap<&'a str, usize> = BTreeMap::new();
    for item in items {
        if let Some(value) = key(item) {
            *counts.entry(value).or_default() += 1;
        }
    }
    counts.into_iter().collect()
}

fn facet_slots(items: &[Item]) -> Vec<(&str, usize)> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for item in items {
        for slot in &item.slots {
            *counts.entry(slot.as_str()).or_default() += 1;
        }
    }
    counts.into_iter().collect()
}

fn category_counts(items: &[Item]) -> Vec<(&str, usize)> {
    let mut counts = facet(items.iter(), |item| item.category.as_deref());
    counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    counts
}

fn option(value: &str, label: &Html, current: &str, title: Option<&str>) -> Html {
    let selected = if value == current {
        html!(" selected")
    } else {
        Html::default()
    };
    let title = title.map_or(Html::default(), |title| html!(" title=\"{}\"", title));
    html!(
        "<option value=\"{}\"{}{}>{}</option>",
        value,
        title,
        selected,
        label
    )
}

fn select(name: &str, current: &str, options: &[(&str, usize)], all_label: &str) -> Html {
    let all = option("", &html!("{}", all_label), current, None);
    let rest: Html = options
        .iter()
        .map(|(value, count)| {
            option(
                value,
                &html!("{} ({})", capitalize(value), thousands(*count)),
                current,
                None,
            )
        })
        .collect();
    html!(
        "<select class=\"ef-select\" name=\"{}\">{}{}</select>",
        name,
        all,
        rest
    )
}

/// Like `select`, but for slots: the option reads the player's word and keeps the game's
/// own word as its `title`.
fn select_slot(current: &str, options: &[(&str, usize)]) -> Html {
    let all = option("", &html!("All slots"), current, None);
    let rest: Html = options
        .iter()
        .map(|(value, count)| {
            option(
                value,
                &html!("{} ({})", slot_label(value), thousands(*count)),
                current,
                Some(value),
            )
        })
        .collect();
    html!(
        "<select class=\"ef-select\" name=\"slot\">{}{}</select>",
        all,
        rest
    )
}

fn select_sort(current: Sort) -> Html {
    let entries = [
        ("name", "Name", Sort::Name),
        ("tier", "Tier", Sort::Tier),
        ("weight", "Weight", Sort::Weight),
    ];
    let options: Html = entries
        .into_iter()
        .map(|(value, label, sort)| {
            let selected = if sort == current {
                html!(" selected")
            } else {
                Html::default()
            };
            html!("<option value=\"{}\"{}>{}</option>", value, selected, label)
        })
        .collect();
    html!(
        "<select class=\"ef-select\" name=\"sort\">{}</select>",
        options
    )
}

fn category_chips(categories: &[(&str, usize)], total: usize, current: &str) -> Html {
    let chip = |value: &str, label: Html, count: usize| {
        let url = if value.is_empty() {
            "/items".to_owned()
        } else {
            format!("/items?category={}", url_part(value))
        };
        let current_attr = if value == current {
            html!(" aria-current=\"page\"")
        } else {
            Html::default()
        };
        html!(
            "<a href=\"{}\"{}>{} <small>{}</small></a>",
            url,
            current_attr,
            label,
            thousands(count)
        )
    };
    let all = chip("", html!("All"), total);
    let rest: Html = categories
        .iter()
        .map(|(value, count)| chip(value, html!("{}", capitalize(value)), *count))
        .collect();
    html!(
        "<nav class=\"choices\" aria-label=\"Categories\">{}{}</nav>",
        all,
        rest
    )
}

fn filter_form(catalog: &Catalog, filter: &Filter<'_>, categories: &[(&str, usize)]) -> Html {
    let slots = facet_slots(&catalog.items);
    let types = facet(catalog.items.iter(), |item| item.kind.as_deref());
    let tiers = facet(catalog.items.iter(), |item| item.tier.as_deref());
    let weight_classes = facet(catalog.items.iter(), |item| item.weight_class.as_deref());
    let field = |label: &str, control: Html| {
        html!(
            "<label class=\"item-field\"><span>{}</span>{}</label>",
            label,
            control
        )
    };
    let number_input = |name: &str, value: Option<f64>| {
        html!(
            "<input class=\"ef-input\" type=\"number\" step=\"any\" min=\"0\" name=\"{}\" value=\"{}\">",
            name,
            value.map_or_else(String::new, format_number)
        )
    };
    let text_row = field(
        "Name, id or item number",
        html!(
            "<input class=\"ef-input\" type=\"search\" name=\"q\" value=\"{}\" placeholder=\"light chest, 17893…\">",
            filter.words.join(" ")
        ),
    );
    let main_row: [Html; 6] = [
        field(
            "Category",
            select("category", filter.category, categories, "All categories"),
        ),
        field("Slot", select_slot(filter.slot, &slots)),
        field("Type", select("type", filter.kind, &types, "All types")),
        field("Tier", select("tier", filter.tier, &tiers, "All tiers")),
        field(
            "Weight class",
            select(
                "weight_class",
                filter.weight_class,
                &weight_classes,
                "All weight classes",
            ),
        ),
        field("Sort by", select_sort(filter.sort)),
    ];
    let main_row: Html = main_row.into_iter().collect();
    let flag_checked = if filter.hide_flagged {
        html!(" checked")
    } else {
        Html::default()
    };
    let actions_row: [Html; 2] = [
        field("Weight from", number_input("weight_min", filter.weight_min)),
        field("Weight to", number_input("weight_max", filter.weight_max)),
    ];
    let actions_row: Html = actions_row.into_iter().collect();
    html!(
        "<details class=\"item-filters-fold\"><summary class=\"ef-disclosure\">Filters</summary>         <form class=\"ef-panel item-filters\" method=\"get\" action=\"/items\">         {}<div class=\"item-filter-grid\">{}</div>         <div class=\"item-filter-actions\">{}         <label class=\"item-filter-flag\"><input class=\"ef-check\" type=\"checkbox\"          name=\"{}\" value=\"1\"{}><input type=\"hidden\" name=\"{}\" value=\"0\"> Hide deprecated and test items</label>         <button class=\"ef-quiet\" type=\"submit\">Apply filters</button>         <a href=\"/items\">Clear filters</a>         </div></form></details>",
        text_row,
        main_row,
        actions_row,
        HIDE_FLAGGED_PARAM,
        flag_checked,
        HIDE_FLAGGED_PARAM
    )
}

/// The rarity a numeric code names, when it is one the game's five ranks use. `None` for
/// anything else, so an unknown value shows no tint rather than a wrong one.
fn rarity_of(rarity: Option<&str>) -> Option<(&'static str, &'static str)> {
    match rarity? {
        "0" => Some(("rarity-0", "Common")),
        "1" => Some(("rarity-1", "Uncommon")),
        "2" => Some(("rarity-2", "Rare")),
        "3" => Some(("rarity-3", "Epic")),
        "4" => Some(("rarity-4", "Legendary")),
        _ => None,
    }
}

/// True once a name beyond the bare id is on record, not just the fallback `display_name`
/// uses when nothing else is there.
fn has_real_name(item: &Item) -> bool {
    [item.name_es.as_deref(), item.name_en.as_deref()]
        .into_iter()
        .flatten()
        .any(|text| !text.is_empty())
}

/// Cheap enough to call on every comparison while sorting: whether some item declares this
/// icon name, without the disk check `catalog.icon_path` does for serving one real file.
fn has_icon(catalog: &Catalog, item: &Item) -> bool {
    item.icon
        .as_deref()
        .is_some_and(|icon| catalog.has_icon_name(icon))
}

/// An item with no real name or no working icon: still real data, but not ready to be the
/// face of a list, so it sorts after the rest instead of leading with a wall of blanks.
fn is_placeholder(catalog: &Catalog, item: &Item) -> bool {
    !has_real_name(item) || !has_icon(catalog, item)
}

/// A quiet stand-in for an item with no icon: the category's first letter, not an empty box.
fn category_glyph(item: &Item) -> Html {
    let letter = item
        .category
        .as_deref()
        .and_then(|category| category.chars().next())
        .map_or('?', |letter| letter.to_ascii_uppercase())
        .to_string();
    html!(
        "<span class=\"item-icon placeholder\" aria-hidden=\"true\">{}</span>",
        letter
    )
}

fn icon_frame(catalog: &Catalog, item: &Item, size: &str) -> Html {
    let rarity_class =
        rarity_of(item.rarity.as_deref()).map_or(Html::default(), |(class, _)| html!(" {}", class));
    let found = item
        .icon
        .as_deref()
        .filter(|icon| catalog.icon_path(icon).is_some());
    let pixels = if size == "large" { "128" } else { "56" };
    let inner = if let Some(icon) = found {
        html!(
            "<img class=\"item-icon\" src=\"/items/icon/{}\" width=\"{}\" height=\"{}\" alt=\"\" loading=\"lazy\">",
            url_part(icon),
            pixels,
            pixels
        )
    } else {
        category_glyph(item)
    };
    html!(
        "<span class=\"item-icon-frame {}{}\">{}</span>",
        size,
        rarity_class,
        inner
    )
}

fn card_meta(item: &Item) -> Html {
    let non_empty = |text: Option<&str>| text.filter(|text| !text.is_empty()).map(str::to_owned);
    let parts = [
        non_empty(item.kind.as_deref()),
        (!item.slots.is_empty()).then(|| {
            item.slots
                .iter()
                .map(|slot| slot_label(slot))
                .collect::<Vec<_>>()
                .join(", ")
        }),
        non_empty(item.tier.as_deref()).map(|tier| format!("Tier {tier}")),
        item.weight
            .map(|weight| format!("Weight {}", format_number(weight))),
    ];
    let text = parts.into_iter().flatten().collect::<Vec<_>>().join(" · ");
    html!("{}", text)
}

fn card(catalog: &Catalog, item: &Item) -> Html {
    let en = item
        .name_en
        .as_deref()
        .filter(|text| !text.is_empty() && Some(*text) != item.name_es.as_deref());
    let en = en.map_or(Html::default(), |text| {
        html!("<span class=\"item-name-en\">{}</span>", text)
    });
    let rarity_class =
        rarity_of(item.rarity.as_deref()).map_or(Html::default(), |(class, _)| html!(" {}", class));
    html!(
        "<li><a class=\"item-card{}\" href=\"/items/{}\">{}<span class=\"item-names\">         <span class=\"item-name-es\">{}</span>{}</span><span class=\"item-meta\">{}</span>         <code class=\"item-id\" title=\"{}\">{}</code></a></li>",
        rarity_class,
        url_part(&item.id),
        icon_frame(catalog, item, "small"),
        item.display_name(),
        en,
        card_meta(item),
        item.id,
        item.id
    )
}

fn summary_line(catalog: &Catalog, matched: usize) -> Html {
    let total = catalog.items.len();
    if matched == total {
        html!("{} in this catalogue.", counted(total, "item", "items"))
    } else {
        html!(
            "{} of {} in this catalogue.",
            thousands(matched),
            counted(total, "item", "items")
        )
    }
}

fn join_html(parts: &[Html], separator: &str) -> Html {
    let mut out = Html::default();
    for (at, part) in parts.iter().enumerate() {
        if at > 0 {
            out.push(&html!("{}", separator));
        }
        out.push(part);
    }
    out
}

fn summary_facts(catalog: &Catalog) -> Html {
    let Some(summary) = &catalog.summary else {
        return Html::default();
    };
    // Only the plain facts: a nested table (totals, missing ids, equip load tuning) belongs
    // in the source file, not in a one-line summary strip.
    let parts: Vec<Html> = summary
        .iter()
        .filter(|(_, value)| !matches!(value, Value::Array(_) | Value::Object(_)))
        .map(|(key, value)| {
            html!(
                "{}: {}",
                capitalize(&key.replace('_', " ")),
                value_text(value)
            )
        })
        .collect();
    if parts.is_empty() {
        return Html::default();
    }
    html!("<p class=\"source\">{}</p>", join_html(&parts, " · "))
}

fn broken_lines_note(catalog: &Catalog) -> Html {
    if catalog.broken_lines == 0 {
        Html::default()
    } else {
        html!(
            "<p class=\"note\">{} could not be read and are not shown.</p>",
            counted(catalog.broken_lines, "line", "lines")
        )
    }
}

fn missing_data_page() -> Page {
    Page {
        title: "Items".to_owned(),
        section: Some(Section::Items),
        body: html!(
            "{}<p class=\"lead\">There is no equipment data on this computer yet.</p>             <p>Run <code>everfall-pak equipment</code> from <code>reverse/everfall-pak</code> to              write <code>.azoth/items/equipment.jsonl</code>, then reload this page.</p>",
            heading(&[], &html!("Items"))
        ),
    }
}

/// The `/items` page: categories with counts, the filters, and a page of the matching grid.
pub(crate) fn list(catalog: &Catalog, request: &Request) -> Page {
    if !catalog.has_data() {
        return missing_data_page();
    }
    let filter = Filter::parse(request);
    let categories = category_counts(&catalog.items);
    let matched: Vec<&Item> = catalog
        .items
        .iter()
        .filter(|item| filter.matches(item))
        .collect();
    let matched = sort_matched(catalog, matched, filter.sort);
    let (shown, pager) = paged(&matched, request.value("page"), &filter.url());
    let grid = if shown.is_empty() {
        html!("<p>No item matches these filters.</p>")
    } else {
        let cards: Html = shown.iter().map(|item| card(catalog, item)).collect();
        html!("<ul class=\"item-grid\">{}</ul>", cards)
    };
    Page {
        title: "Items".to_owned(),
        section: Some(Section::Items),
        body: html!(
            "{}<p class=\"lead\">{}</p>{}{}{}{}{}",
            heading(&[], &html!("Items")),
            summary_line(catalog, matched.len()),
            category_chips(&categories, catalog.items.len(), filter.category),
            filter_form(catalog, &filter, &categories),
            grid,
            pager,
            html!(
                "<div class=\"foot\">{}{}</div>",
                summary_facts(catalog),
                broken_lines_note(catalog)
            )
        ),
    }
}

/// A single number, or a range when the minimum and maximum differ: `640`, or `500 - 600`.
fn gear_score_text(gear: &GearScore) -> Html {
    if let Some(fixed) = gear.fixed {
        return html!("{}", format_number(fixed));
    }
    match (gear.min, gear.max) {
        (Some(min), Some(max)) if (max - min).abs() > f64::EPSILON => {
            html!("{} - {}", format_number(min), format_number(max))
        }
        (Some(value), _) | (_, Some(value)) => html!("{}", format_number(value)),
        (None, None) => Html::default(),
    }
}

fn appearance_text(appearance: &Appearance) -> Html {
    if appearance.is_empty() {
        return Html::default();
    }
    let parts: Vec<String> = [
        appearance.male.as_ref().map(|mesh| format!("male {mesh}")),
        appearance
            .female
            .as_ref()
            .map(|mesh| format!("female {mesh}")),
        appearance
            .weapon
            .as_ref()
            .map(|mesh| format!("weapon {mesh}")),
    ]
    .into_iter()
    .flatten()
    .collect();
    html!("{}", parts.join(", "))
}

/// The item's number on the wire, with a copy button, or nothing when the field has not
/// arrived yet. Not certain is said plainly rather than shown as if it were confirmed.
fn item_number_fact(item: &Item) -> Html {
    let Some(number) = item.number else {
        return Html::default();
    };
    let not_checked = if item.number_certain == Some(true) {
        Html::default()
    } else {
        html!(" <small>(not checked)</small>")
    };
    html!(
        "<code>{}</code> <button class=\"ef-quiet copy\" type=\"button\" data-copy=\"{}\">Copy</button>{}",
        number,
        number,
        not_checked
    )
}

/// Names and values in a dense grid, rather than one per line down the page.
fn fact_grid(class: &str, facts: &[(&str, Html)]) -> Html {
    let rows: Html = facts
        .iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(name, value)| html!("<div><dt>{}</dt><dd>{}</dd></div>", name, value))
        .collect();
    html!("<dl class=\"facts {}\">{}</dl>", class, rows)
}

/// The facts a player asks first: shown as a dense grid right under the header, not one
/// fact per line down the page.
fn quick_facts(item: &Item) -> Html {
    fact_grid(
        "item-quickfacts",
        &[
            (
                "Type",
                item.kind
                    .as_deref()
                    .map_or(Html::default(), |text| html!("{}", text)),
            ),
            (
                "Slot",
                if item.slots.is_empty() {
                    Html::default()
                } else {
                    item.slots.iter().map(|slot| slot_span(slot)).collect()
                },
            ),
            (
                "Weight",
                item.weight
                    .map_or(Html::default(), |value| html!("{}", format_number(value))),
            ),
            (
                "Tier",
                item.tier
                    .as_deref()
                    .map_or(Html::default(), |text| html!("{}", text)),
            ),
            ("Gear score", gear_score_text(&item.gear_score)),
            (
                "Durability",
                item.durability
                    .map_or(Html::default(), |value| html!("{}", format_number(value))),
            ),
            (
                "Weight class",
                item.weight_class
                    .as_deref()
                    .map_or(Html::default(), |text| html!("{}", text)),
            ),
            ("Item number", item_number_fact(item)),
        ],
    )
}

/// What is left once Category (the Type quickfact) and Rarity (the badge by its name) are
/// already shown above: small, game-internal facts, not needed to read the item at a glance.
fn game_data_facts(item: &Item) -> Html {
    let facts: [(&str, Html); 4] = [
        ("Appearance", appearance_text(&item.appearance)),
        (
            "Flags",
            if item.flags.is_empty() {
                Html::default()
            } else {
                html!("{}", item.flags.join(", "))
            },
        ),
        (
            "Table",
            item.table
                .as_deref()
                .map_or(Html::default(), |text| html!("{}", text)),
        ),
        (
            "Name key",
            item.name_key.as_deref().map_or_else(Html::default, code),
        ),
    ];
    if facts.iter().all(|(_, value)| value.is_empty()) {
        return Html::default();
    }
    html!(
        "<section class=\"item-game-data\"><h2>Game data</h2>{}</section>",
        fact_grid("item-game-data-grid", &facts)
    )
}

/// The nested object `item.stats` carries under `weapon`, `armor` or whichever category
/// applies: the one key whose value is a real, non-empty object.
fn active_stat_group(stats: &Map<String, Value>) -> Option<&Map<String, Value>> {
    stats.values().find_map(|value| match value {
        Value::Object(fields) if !fields.is_empty() => Some(fields),
        _ => None,
    })
}

/// A stat a player reads first: base damage, crit, stagger, block, the armour values and
/// how it scales with attributes. Only a number or a flag counts; a reference like
/// `DamageStatMultiplier` (a column name, not a value) stays in "All stats".
fn is_priority_stat(key: &str, value: &Value) -> bool {
    if !matches!(value, Value::Number(_) | Value::Bool(_)) {
        return false;
    }
    let key = key.to_ascii_lowercase();
    const NEEDLES: [&str; 5] = ["damage", "crit", "stagger", "block", "scaling"];
    key.starts_with("def")
        || key.starts_with("abs")
        || key.starts_with("res")
        || key.contains("armor")
        || key.contains("grit")
        || NEEDLES.iter().any(|needle| key.contains(needle))
}

fn stat_row(key: &str, value: &Value) -> Html {
    html!(
        "<div><dt>{}</dt><dd>{}</dd></div>",
        split_words(key),
        stat_text(key, value)
    )
}

/// The stats a player knows first, as a dense grid; the rest under a closed "All stats".
fn stats_section(item: &Item) -> Html {
    let Some(fields) = active_stat_group(&item.stats) else {
        return Html::default();
    };
    let mut priority = Vec::new();
    let mut rest = Vec::new();
    for (key, value) in fields {
        if value.is_null() {
            continue;
        }
        if is_priority_stat(key, value) {
            priority.push((key, value));
        } else {
            rest.push((key, value));
        }
    }
    if priority.is_empty() && rest.is_empty() {
        return Html::default();
    }
    let grid: Html = priority
        .iter()
        .map(|(key, value)| stat_row(key, value))
        .collect();
    let grid = if grid.is_empty() {
        Html::default()
    } else {
        html!("<dl class=\"facts stat-grid\">{}</dl>", grid)
    };
    let more = if rest.is_empty() {
        Html::default()
    } else {
        let rows: Html = rest
            .iter()
            .map(|(key, value)| stat_row(key, value))
            .collect();
        html!(
            "<details><summary class=\"ef-disclosure\">All stats <small>{}</small></summary>             <dl class=\"facts stat-grid\">{}</dl></details>",
            thousands(rest.len()),
            rows
        )
    };
    html!("<section><h2>Stats</h2>{}{}</section>", grid, more)
}

fn value_row(key: &str, value: &Value) -> Html {
    if let Value::Object(fields) = value
        && !fields.is_empty()
    {
        let nested: Html = fields
            .iter()
            .filter(|(_, value)| !value.is_null())
            .map(|(key, value)| html!("<div><dt>{}</dt><dd>{}</dd></div>", key, value_text(value)))
            .collect();
        return html!(
            "<div><dt>{}</dt><dd><dl class=\"facts nested\">{}</dl></dd></div>",
            key,
            nested
        );
    }
    html!("<div><dt>{}</dt><dd>{}</dd></div>", key, value_text(value))
}

fn value_list(title: &str, map: &Map<String, Value>) -> Html {
    let rows: Html = map
        .iter()
        .filter(|(_, value)| !value.is_null())
        .map(|(key, value)| value_row(key, value))
        .collect();
    if rows.is_empty() {
        return Html::default();
    }
    html!(
        "<section><h2>{}</h2><dl class=\"facts\">{}</dl></section>",
        title,
        rows
    )
}

fn perk_label(perk: &Value) -> String {
    match perk {
        Value::String(text) => text.clone(),
        Value::Object(map) => map
            .get("name")
            .or_else(|| map.get("id"))
            .map_or_else(|| perk.to_string(), value_text),
        other => value_text(other),
    }
}

/// A perk by its Spanish name, the English one beside it, the number and the bare id
/// smaller still; with no name on record, the id stands in for all of it.
fn perk_detail_label(perk: &PerkDetail) -> Html {
    let es = perk.name_es.as_deref().filter(|text| !text.is_empty());
    let en = perk
        .name_en
        .as_deref()
        .filter(|text| !text.is_empty() && Some(*text) != es);
    let Some(name) = es.or(en) else {
        return html!(
            r#"<code>{}</code> <small class="perk-meta">{}</small>"#,
            perk.id,
            perk.number
        );
    };
    let en = if es.is_some() {
        en.map_or(Html::default(), |text| {
            html!(r#" <span class="perk-name-en">{}</span>"#, text)
        })
    } else {
        Html::default()
    };
    html!(
        r#"{}{} <small class="perk-meta">{} · <code>{}</code></small>"#,
        name,
        en,
        perk.number,
        perk.id
    )
}

fn perks_list(item: &Item) -> Html {
    if !item.perk_details.is_empty() {
        let rows: Html = item
            .perk_details
            .iter()
            .map(|perk| html!("<li>{}</li>", perk_detail_label(perk)))
            .collect();
        return html!(
            r#"<section><h2>Perks</h2><ul class="perk-list">{}</ul></section>"#,
            rows
        );
    }
    if item.perks.is_empty() {
        return Html::default();
    }
    let rows: Html = item
        .perks
        .iter()
        .map(|perk| html!("<li>{}</li>", perk_label(perk)))
        .collect();
    html!("<section><h2>Perks</h2><ul>{}</ul></section>", rows)
}

fn raw_columns(item: &Item) -> Html {
    if item.source.is_empty() {
        return Html::default();
    }
    let rows: Html = item
        .source
        .iter()
        .map(|(key, value)| html!("<tr><th>{}</th><td>{}</td></tr>", key, value_text(value)))
        .collect();
    html!(
        "<details class=\"item-raw\"><summary class=\"ef-disclosure\">Raw source columns          <small>{}</small></summary><div class=\"table\"><table>{}</table></div></details>",
        thousands(item.source.len()),
        rows
    )
}

fn similar_items(catalog: &Catalog, item: &Item) -> Html {
    let matches: Vec<&Item> = catalog
        .items
        .iter()
        .filter(|other| {
            other.id != item.id
                && other.kind.is_some()
                && other.kind == item.kind
                && other.slots.iter().any(|slot| item.slots.contains(slot))
        })
        .take(12)
        .collect();
    if matches.is_empty() {
        return Html::default();
    }
    let cards: Html = matches.iter().map(|other| card(catalog, other)).collect();
    html!(
        "<section class=\"item-similar\"><h2>Similar items</h2><ul class=\"item-grid\">{}</ul></section>",
        cards
    )
}

/// The `/items/<id>` page. `None` when there is no item with this id.
pub(crate) fn detail(catalog: &Catalog, id: &str) -> Option<Page> {
    let item = catalog.item(id)?;
    let en = item
        .name_en
        .as_deref()
        .filter(|text| !text.is_empty() && Some(*text) != item.name_es.as_deref());
    let en = en.map_or(Html::default(), |text| {
        html!("<p class=\"item-name-en\">{}</p>", text)
    });
    let rarity_badge = rarity_of(item.rarity.as_deref())
        .map_or(Html::default(), |(class, name)| {
            html!("<p class=\"rarity-badge {}\">{}</p>", class, name)
        });
    let intro = html!(
        "<div class=\"item-intro\">{}{}<p class=\"item-id-copy\"><code>{}</code>          <button class=\"ef-quiet copy\" type=\"button\" data-copy=\"{}\">Copy id</button></p></div>",
        en,
        rarity_badge,
        item.id,
        item.id
    );
    Some(Page {
        title: item.display_name().to_owned(),
        section: Some(Section::Items),
        body: html!(
            "{}<div class=\"item-header\">{}{}</div>{}{}{}{}{}{}{}",
            heading(&[("Items", "/items")], &html!("{}", item.display_name())),
            icon_frame(catalog, item, "large"),
            intro,
            quick_facts(item),
            game_data_facts(item),
            stats_section(item),
            perks_list(item),
            value_list("Numeric ids", &item.numeric_ids),
            raw_columns(item),
            similar_items(catalog, item)
        ),
    })
}

/// The disk bytes of an icon a loaded item carries, or `None` for anything else.
pub(crate) fn icon_response(catalog: &Catalog, name: &str) -> Option<Response> {
    let path = catalog.icon_path(name)?;
    let bytes = fs::read(path).ok()?;
    Some(Response::owned_file("image/png", Keep::Week, bytes))
}

fn item_json(catalog: &Catalog, item: &Item) -> Value {
    let mut value = serde_json::to_value(item).unwrap_or_default();
    if let Some(map) = value.as_object_mut() {
        map.insert(
            "url".to_owned(),
            json!(format!("/items/{}", url_part(&item.id))),
        );
        let icon_url = item
            .icon
            .as_deref()
            .filter(|icon| catalog.icon_path(icon).is_some())
            .map(|icon| format!("/items/icon/{}", url_part(icon)));
        map.insert("icon_url".to_owned(), json!(icon_url));
    }
    value
}

/// The same filters and paging as `/items`, as JSON for an AI or a script.
pub(crate) fn data(catalog: &Catalog, request: &Request) -> Value {
    if !catalog.has_data() {
        return json!({ "total": 0, "page": 1, "pages": 1, "items": [] });
    }
    let filter = Filter::parse(request);
    let matched: Vec<&Item> = catalog
        .items
        .iter()
        .filter(|item| filter.matches(item))
        .collect();
    let matched = sort_matched(catalog, matched, filter.sort);
    let pages = matched.len().div_ceil(PAGE_SIZE).max(1);
    let page_number = request
        .value("page")
        .parse::<usize>()
        .unwrap_or(1)
        .clamp(1, pages);
    let start = (page_number - 1) * PAGE_SIZE;
    let end = (start + PAGE_SIZE).min(matched.len());
    let items: Vec<Value> = matched[start..end]
        .iter()
        .map(|item| item_json(catalog, item))
        .collect();
    json!({
        "total": matched.len(),
        "page": page_number,
        "pages": pages,
        "items": items,
    })
}

/// Every item whose id, name or item number matches every word of a free-text query.
fn search_matches<'a>(catalog: &'a Catalog, query: &str) -> Vec<&'a Item> {
    let words: Vec<String> = query
        .to_ascii_lowercase()
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    if words.is_empty() {
        return Vec::new();
    }
    catalog
        .items
        .iter()
        .filter(|item| item.matches_words(&words))
        .collect()
}

/// The site search's "Items" group: a few results and a link to the rest, shaped like the
/// generic record groups so the one page reads the same way for every kind of answer.
pub(crate) fn search_section(catalog: &Catalog, query: &str) -> Html {
    let matches = search_matches(catalog, query);
    if matches.is_empty() {
        return Html::default();
    }
    let rows: Html = matches
        .iter()
        .take(SEARCH_LIMIT)
        .map(|item| {
            html!(
                "<li><a href=\"/items/{}\">{}</a> <code>{}</code></li>",
                url_part(&item.id),
                item.display_name(),
                item.id
            )
        })
        .collect();
    let rest = if matches.len() > SEARCH_LIMIT {
        let url = format!("/items?q={}", url_part(query));
        html!(
            "<p>{}</p>",
            crate::page::counted_link(matches.len(), "item here", "items here", &url)
        )
    } else {
        Html::default()
    };
    html!(
        "<section id=\"items\"><h2>Items <small>{}</small></h2><ul class=\"rows\">{}</ul>{}</section>",
        thousands(matches.len()),
        rows,
        rest
    )
}

/// The same group, as JSON, shaped like a search answer so a script can treat it the same
/// way it treats every other kind.
pub(crate) fn search_group(catalog: &Catalog, query: &str) -> Option<Value> {
    let matches = search_matches(catalog, query);
    if matches.is_empty() {
        return None;
    }
    let shown: Vec<Value> = matches
        .iter()
        .take(SEARCH_LIMIT)
        .map(|item| {
            json!({
                "kind": "items",
                "key": item.id,
                "title": item.display_name(),
                "url": format!("/items/{}", url_part(&item.id)),
                "state": Value::Null,
                "note": Value::Null,
                "fit": "direct",
                "snippet": Value::Null,
            })
        })
        .collect();
    let shown_count = shown.len();
    Some(json!({
        "kind": "items",
        "name": "Items",
        "total": matches.len(),
        "shown": shown_count,
        "more": shown_count < matches.len(),
        "answers": shown,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::PathBuf};

    fn item(json: &str) -> Item {
        serde_json::from_str(json).unwrap()
    }

    fn filter(query: &str) -> Request {
        Request::parse(&format!("/items?{query}")).unwrap()
    }

    /// A `.azoth/items` folder that goes away with the test, with a real catalogue loaded.
    struct Scratch {
        root: PathBuf,
        catalog: Catalog,
    }

    impl Scratch {
        fn with_items(lines: &[&str]) -> Self {
            use std::sync::atomic::{AtomicU32, Ordering};
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let root = std::env::temp_dir().join(format!(
                "everfall-intranet-items-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let folder = root.join(".azoth/items");
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("equipment.jsonl"), lines.join("\n")).unwrap();
            let catalog = Catalog::load(&root);
            Self { root, catalog }
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.root).ok();
        }
    }

    #[test]
    fn a_filter_narrows_by_every_field_given() {
        let light_chest = item(
            r#"{"id":"a","category":"armor","type":"chest","slots":["chest"],
                "weight_class":"light","shown_weight":2.5}"#,
        );
        let heavy_chest = item(
            r#"{"id":"b","category":"armor","type":"chest","slots":["chest"],
                "weight_class":"heavy","shown_weight":9.0}"#,
        );
        let request = filter("category=armor&weight_class=light");
        let wanted = Filter::parse(&request);
        assert!(wanted.matches(&light_chest));
        assert!(!wanted.matches(&heavy_chest));

        let max_request = filter("weight_max=5");
        let by_weight = Filter::parse(&max_request);
        assert!(by_weight.matches(&light_chest));
        assert!(!by_weight.matches(&heavy_chest));
    }

    #[test]
    fn a_number_filter_matches_only_that_items_number() {
        let a = item(r#"{"id":"a","number":17893}"#);
        let b = item(r#"{"id":"b","number":200}"#);
        let request = filter("number=17893");
        let wanted = Filter::parse(&request);
        assert!(wanted.matches(&a));
        assert!(!wanted.matches(&b));
    }

    #[test]
    fn free_text_must_match_every_word_in_id_or_either_name() {
        let sword =
            item(r#"{"id":"iron-sword","name_es":"Espada de hierro","name_en":"Iron sword"}"#);
        assert!(Filter::parse(&filter("q=espada+hierro")).matches(&sword));
        assert!(Filter::parse(&filter("q=iron")).matches(&sword));
        assert!(!Filter::parse(&filter("q=shield")).matches(&sword));
    }

    #[test]
    fn hide_flagged_only_hides_a_deprecated_or_test_row() {
        let normal = item(r#"{"id":"a"}"#);
        let flagged = item(r#"{"id":"b","flags":["deprecated-test-only"]}"#);
        // A fresh visit, with no query at all, hides by default: the checkbox starts checked.
        let default_request = filter("");
        let default_filter = Filter::parse(&default_request);
        assert!(default_filter.matches(&normal));
        assert!(!default_filter.matches(&flagged));
        let hidden_request = filter("hide_flagged=1");
        let hidden = Filter::parse(&hidden_request);
        assert!(hidden.matches(&normal));
        assert!(!hidden.matches(&flagged));
        // The unchecked box's own hidden off-value is the only way to see it.
        let shown_request = filter("hide_flagged=0");
        let shown = Filter::parse(&shown_request);
        assert!(shown.matches(&flagged));
    }

    #[test]
    fn an_address_without_a_catalogue_shows_the_command_to_run() {
        let catalog = Catalog::load(&std::env::temp_dir().join("everfall-intranet-items-missing"));
        let page = list(&catalog, &Request::parse("/items").unwrap());
        assert!(page.body.as_str().contains("everfall-pak equipment"));
        assert!(detail(&catalog, "anything").is_none());
        assert_eq!(
            data(&catalog, &Request::parse("/api/items.json").unwrap())["total"],
            0
        );
    }

    #[test]
    fn an_icon_outside_the_catalogue_is_never_served() {
        let scratch = Scratch::with_items(&[r#"{"id":"a","icon":"a.png"}"#]);
        for name in ["../../.env", "b.png", "a.png/../x"] {
            assert!(icon_response(&scratch.catalog, name).is_none(), "{name}");
        }
        // The catalogue names it, but the file was never written: still nothing to serve.
        assert!(icon_response(&scratch.catalog, "a.png").is_none());
    }

    #[test]
    fn a_broken_line_does_not_stop_the_rest_from_loading() {
        let scratch = Scratch::with_items(&[r#"{"id":"a"}"#, "not json", r#"{"id":"b"}"#]);
        assert_eq!(scratch.catalog.items.len(), 2);
        assert_eq!(scratch.catalog.broken_lines, 1);
        let body = list(&scratch.catalog, &Request::parse("/items").unwrap()).body;
        assert!(body.as_str().contains("1 line"));
    }

    #[test]
    fn a_name_is_escaped_in_the_grid_and_in_the_detail_page() {
        let scratch = Scratch::with_items(&[r#"{"id":"x","name_es":"<script>alert(1)</script>"}"#]);
        let list_page = list(&scratch.catalog, &Request::parse("/items").unwrap()).body;
        assert!(!list_page.as_str().contains("<script>"));
        assert!(list_page.as_str().contains("&lt;script&gt;"));
        let detail_page = detail(&scratch.catalog, "x").unwrap().body;
        assert!(!detail_page.as_str().contains("<script>"));
    }

    #[test]
    fn paging_and_filters_round_trip_through_the_address() {
        let lines: Vec<String> = (0..5)
            .map(|at| format!(r#"{{"id":"a{at}","category":"weapon"}}"#))
            .collect();
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        let scratch = Scratch::with_items(&lines);
        let json = data(
            &scratch.catalog,
            &Request::parse("/api/items.json?category=weapon&page=1").unwrap(),
        );
        assert_eq!(json["total"], 5);
        assert_eq!(json["items"].as_array().unwrap().len(), 5);
        assert_eq!(json["items"][0]["url"], "/items/a0");
    }

    #[test]
    fn a_number_reads_without_float_noise_or_trailing_zeros() {
        assert_eq!(format_number(0.070_000_000_298_023_22), "0.07");
        assert_eq!(format_number(640.0), "640");
        assert_eq!(format_number(0.0), "0");
        assert_eq!(format_number(100.1), "100.1");
    }

    #[test]
    fn a_small_scaling_factor_keeps_two_significant_digits() {
        assert_eq!(format_number(0.0085), "0.0085");
        assert_eq!(format_number(0.008_500_000_461_935_997), "0.0085");
        assert_eq!(format_number(0.5), "0.5");
    }

    #[test]
    fn a_gear_score_is_one_number_or_a_range() {
        assert_eq!(
            gear_score_text(&GearScore {
                fixed: Some(640.0),
                min: Some(640.0),
                max: Some(640.0),
            })
            .as_str(),
            "640"
        );
        assert_eq!(
            gear_score_text(&GearScore {
                fixed: None,
                min: Some(500.0),
                max: Some(600.0),
            })
            .as_str(),
            "500 - 600"
        );
        assert!(gear_score_text(&GearScore::default()).is_empty());
    }

    #[test]
    fn a_slot_reads_as_a_player_word_and_keeps_the_games_word() {
        assert_eq!(slot_label("EquippableMainHand"), "Main hand");
        assert_eq!(slot_label("EquippableTwoHand"), "Two hands");
        assert_eq!(slot_label("EquippableToken"), "Earring");
        assert_eq!(slot_label("EquippableChest"), "Chest");
        assert_eq!(slot_label("Throwable_Object"), "Throwable object");
        let span = slot_span("EquippableMainHand");
        assert!(span.as_str().contains("title=\"EquippableMainHand\""));
        assert!(span.as_str().contains("Main hand"));
    }

    #[test]
    fn a_perk_is_shown_by_its_spanish_name_with_the_english_one_number_and_id_smaller() {
        let named = item(
            r#"{"id":"a","perk_details":[{"number":1435,"id":"PerkID_Stat_OneHandSoldier",
                "name_es":"Atributos de soldado","name_en":"Soldier Attributes"}]}"#,
        );
        let list = perks_list(&named);
        assert!(list.as_str().contains("Atributos de soldado"));
        assert!(
            list.as_str()
                .contains(r#"perk-name-en">Soldier Attributes"#)
        );
        assert!(list.as_str().contains("1435"));
        assert!(list.as_str().contains("PerkID_Stat_OneHandSoldier"));

        let unnamed =
            item(r#"{"id":"b","perk_details":[{"number":379,"id":"PerkID_Gem_EmptyGemSlot"}]}"#);
        let list = perks_list(&unnamed);
        assert!(list.as_str().contains("PerkID_Gem_EmptyGemSlot"));
        assert!(list.as_str().contains("379"));
    }

    #[test]
    fn a_chance_shows_as_a_percentage_and_other_stats_stay_plain() {
        assert_eq!(stat_text("CritChance", &json!(0.07)), "7%");
        assert_eq!(stat_text("BaseDamage", &json!(64.0)), "64");
        assert_eq!(stat_text("WeaponID", &json!("SwordT5")), "SwordT5");
    }

    #[test]
    fn the_stats_section_splits_known_stats_from_the_rest() {
        let weapon = item(
            r#"{"id":"a","stats":{"weapon":{"BaseDamage":64.0,"CritChance":0.07,
                "WeaponEffectId":"Sword","MaxStackSize":1.0}}}"#,
        );
        let section = stats_section(&weapon);
        let opens_before = section.as_str().find("stat-grid").unwrap();
        let details_at = section.as_str().find("<details>").unwrap();
        assert!(opens_before < details_at);
        assert!(section.as_str().contains("Base Damage"));
        assert!(section.as_str().contains("7%"));
        assert!(section.as_str().contains("All stats"));
        assert!(section.as_str().contains("Weapon Effect Id"));
    }

    #[test]
    fn an_item_number_shows_a_copy_button_and_says_when_it_is_not_checked() {
        let certain = item(r#"{"id":"a","number":17893,"number_certain":true}"#);
        let fact = item_number_fact(&certain);
        assert!(fact.as_str().contains("17893"));
        assert!(fact.as_str().contains("data-copy=\"17893\""));
        assert!(!fact.as_str().contains("not checked"));

        let unsure = item(r#"{"id":"b","number":5,"number_certain":false}"#);
        assert!(item_number_fact(&unsure).as_str().contains("not checked"));

        let absent = item(r#"{"id":"c"}"#);
        assert!(item_number_fact(&absent).is_empty());
    }

    #[test]
    fn the_search_group_finds_an_item_by_its_number() {
        let scratch = Scratch::with_items(&[
            r#"{"id":"a","name_en":"Iron sword","number":17893}"#,
            r#"{"id":"b","name_en":"Steel axe"}"#,
        ]);
        let by_name = search_section(&scratch.catalog, "iron");
        assert!(by_name.as_str().contains("/items/a"));
        let by_number = search_section(&scratch.catalog, "17893");
        assert!(by_number.as_str().contains("/items/a"));
        assert!(search_section(&scratch.catalog, "nothing-like-this").is_empty());

        let group = search_group(&scratch.catalog, "17893").unwrap();
        assert_eq!(group["total"], 1);
        assert_eq!(group["answers"][0]["key"], "a");
    }
}
