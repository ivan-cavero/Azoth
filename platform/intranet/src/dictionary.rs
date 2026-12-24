//! What the client's own things are called and mean: messages, fields, addresses,
//! components and types, and what nobody has named yet.

use crate::{
    archive::{Archive, percent},
    entries::document_url,
    html::{Html, counted, html, thousands},
    index::{Entry, Kind, address_text},
    library::UNNAMED,
    markdown::{Reader, cells},
    names::{Landmark, Side, Wire, address, component_of},
    page::{
        Page, Section, code, counted_link, detail, fact, facts, heading, links, mark, rows, spread,
        state, trail_of,
    },
    record::{Card, State},
};
use std::collections::BTreeMap;

/// The kinds of the dictionary, in the order the overview shows them.
const KINDS: [Kind; 6] = [
    Kind::Card,
    Kind::Field,
    Kind::Wire,
    Kind::Component,
    Kind::Function,
    Kind::Type,
];

/// How many of the entries of a kind are in each state, the best state first.
pub(crate) fn states<'a>(entries: impl Iterator<Item = &'a Entry>) -> Vec<(State, usize)> {
    let mut counts: Vec<(State, usize)> = Vec::new();
    for state in entries.filter_map(|entry| entry.state) {
        match counts.iter_mut().find(|(known, _)| *known == state) {
            Some((_, count)) => *count += 1,
            None => counts.push((state, 1)),
        }
    }
    counts.sort_by_key(|(state, _)| state.mark);
    counts
}

/// The state as a URL writes it: `layout-only`.
pub(crate) fn state_name(state: State) -> String {
    state.label.to_ascii_lowercase().replace(' ', "-")
}

pub(crate) fn overview(archive: &Archive) -> Page {
    let index = &archive.index;
    let kinds: Html = KINDS
        .into_iter()
        .map(|kind| {
            let total = index.of_kind(kind).count();
            let states = states(index.of_kind(kind));
            let worst_first: Vec<_> = states.iter().rev().copied().collect();
            let bar = if states.is_empty() {
                Html::default()
            } else {
                spread(&worst_first)
            };
            let counts: Html = states
                .iter()
                .map(|(found, count)| {
                    html!(
                        "<li><a href=\"/{}?state={}\">{}{} <b>{}</b></a></li>",
                        kind.folder(),
                        state_name(*found),
                        mark(found.mark),
                        found.label,
                        thousands(*count)
                    )
                })
                .collect();
            html!(
                "<section class=\"kind\"><h2><a href=\"/{}\">{}</a> <small>{}</small></h2>\
                 <p>{}</p>{}<ul class=\"counts\">{}</ul></section>",
                kind.folder(),
                kind.plural(),
                thousands(total),
                kind.about(),
                bar,
                counts
            )
        })
        .collect();
    Page {
        title: "Dictionary".to_owned(),
        section: Some(Section::Dictionary),
        body: html!(
            "{}<div class=\"kinds\">{}</div>{}",
            heading(&[], &html!("Dictionary")),
            kinds,
            unnamed(archive)
        ),
    }
}

/// What nobody has named or explained yet, from the largest hole to the smallest.
fn unnamed(archive: &Archive) -> Html {
    let index = &archive.index;
    let count = |kind: Kind, name: &str| {
        let entries = index.of_kind(kind);
        entries
            .filter(|entry| entry.state.is_some_and(|state| state_name(state) == name))
            .count()
    };
    let written = index
        .of_kind(Kind::Function)
        .filter(|entry| entry.range.is_some())
        .count();
    let functions: Html = archive
        .inventory
        .builds
        .iter()
        .map(|build| {
            html!(
                "<li>Client {} (<code>{}</code>) has {} functions in {} MB of code, counted on \
                 {}. We wrote something about {}, {} of them.<p class=\"source\">{}</p></li>",
                build.version,
                build.build.get(..8).unwrap_or_default().to_owned(),
                thousands(build.functions),
                thousands(build.code_bytes / 1_000_000),
                build.measured,
                counted_link(written, "address", "addresses", "/functions"),
                percent(written, build.functions),
                build.method
            )
        })
        .collect();
    let mut cards: BTreeMap<&str, (&str, usize)> = BTreeMap::new();
    for (uid, text) in &archive.cards {
        let fields = text.record.fields.iter();
        let unexplained = fields.filter(|field| !field.is_explained()).count();
        if unexplained > 0 {
            cards.insert(uid, (&text.record.name, unexplained));
        }
    }
    let mut cards: Vec<_> = cards.into_iter().collect();
    cards.sort_by_key(|(uid, (_, unexplained))| (std::cmp::Reverse(*unexplained), *uid));
    let fields: Html = cards
        .iter()
        .map(|(uid, (name, unexplained))| {
            html!(
                "<li><a href=\"{}\">{}</a><span class=\"note\">{}</span></li>",
                Kind::Card.url(uid),
                name,
                counted(*unexplained, "field", "fields")
            )
        })
        .collect();
    let components = index.of_kind(Kind::Component).filter(|entry| {
        entry
            .state
            .is_some_and(|state| state.label == "No system yet")
    });
    html!(
        "<section id=\"unnamed\"><h2>Not named yet</h2>\
         <ul>{}<li>{} have no name at all, and {} have one that no code \
         confirms.</li></ul>\
         <details><summary class=\"ef-disclosure\">Cards with fields nobody can explain \
         <small>{}</small></summary><ul class=\"rows\">{}</ul></details>\
         <details><summary class=\"ef-disclosure\">Client components without a system \
         <small>{}</small></summary>{}</details>{}</section>",
        functions,
        counted_link(
            count(Kind::Wire, "no-name"),
            "wire id",
            "wire ids",
            "/wires?state=no-name"
        ),
        counted_link(
            count(Kind::Wire, "name-not-confirmed"),
            "wire id",
            "wire ids",
            "/wires?state=name-not-confirmed"
        ),
        cards.len(),
        fields,
        count(Kind::Component, "no-system-yet"),
        rows(index, components),
        unnamed_ids(archive)
    )
}

/// The first table of UNNAMED.md: every piece of data that has only an id.
fn unnamed_ids(archive: &Archive) -> Html {
    let Some(file) = archive.documents.get(UNNAMED) else {
        return Html::default();
    };
    let reader = Reader::new(&archive.index, UNNAMED);
    let ids: Vec<Html> = file
        .text
        .lines()
        .filter(|line| line.starts_with("| `"))
        .filter_map(|line| {
            let cells = cells(line);
            let (id, rest) = cells.split_first()?;
            Some(html!(
                "<li>{}<span class=\"note\">{}</span></li>",
                reader.line(id),
                reader.line(rest.last()?)
            ))
        })
        .collect();
    let count = ids.len();
    let ids: Html = ids.into_iter().collect();
    html!(
        "<details><summary class=\"ef-disclosure\">Data that has only an id <small>{}</small>\
         </summary><p>Everything known about each one is in <a href=\"{}\">UNNAMED.md</a>.</p>\
         <ul class=\"rows\">{}</ul></details>",
        count,
        document_url(UNNAMED),
        ids
    )
}

/// The frame of a page about one entry of the dictionary.
fn entry_page(archive: &Archive, at: usize, title: &Html, about: &Html, text: &Html) -> Page {
    let index = &archive.index;
    let entry = &index.entries[at];
    Page {
        title: format!("{} {}", entry.key, entry.title),
        section: Some(Section::Dictionary),
        body: html!(
            "{}{}",
            heading(&trail_of(entry.kind), title),
            detail(about, text, &links(index, at))
        ),
    }
}

pub(crate) fn card(archive: &Archive, uid: &str) -> Option<Page> {
    let index = &archive.index;
    let card = &archive.cards.get(uid)?.record;
    let at = index.position(uid)?;
    let path = format!("{}/{uid}.json", crate::archive::CARDS);
    let reader = Reader::new(index, &path);
    let wires: Html = card
        .wires()
        .into_iter()
        .map(|id| {
            html!(
                "<a href=\"/wires/{}\">{}</a> ",
                address_text(id.into()),
                address_text(id.into())
            )
        })
        .collect();
    let direction = card.wire.direction.as_deref().unwrap_or_default();
    let owner = [&card.owners.package, &card.owners.module];
    let owner: Vec<_> = owner.into_iter().flatten().map(String::as_str).collect();
    let about = facts(&[
        ("State", state(card.state())),
        ("We know", fact(depth_name(&card.confidence))),
        ("Id", code(uid)),
        ("Wire id", wires),
        ("Sent by", fact(direction_name(direction))),
        (
            "Over",
            fact(card.wire.transport.as_deref().unwrap_or_default()),
        ),
        ("Decided by", fact(&card.authority)),
        ("Server code", code(&owner.join("::"))),
        (
            "Client build",
            code(card.build.as_deref().unwrap_or_default()),
        ),
        ("File", code(&path)),
    ]);
    let aliases = if card.aliases.is_empty() {
        Html::default()
    } else {
        html!(
            "<p class=\"also\">Also called {}</p>",
            card.aliases.join(", ")
        )
    };
    let part = |title: &str, text: &str| {
        if text.is_empty() {
            Html::default()
        } else {
            html!("<h2>{}</h2><p>{}</p>", title, reader.plain(text))
        }
    };
    let text = html!(
        "<p class=\"lead\">{}</p>{}{}{}{}{}{}{}",
        reader.plain(&card.summary),
        aliases,
        part("What it is for", &card.purpose),
        fields(card, reader),
        lifecycle(card, reader),
        part("Around it on the wire", &card.envelope),
        relations(archive, card),
        evidence(card, reader)
    );
    Some(entry_page(archive, at, &fact(&card.name), &about, &text))
}

/// How deep the knowledge of a card goes, in words.
fn depth_name(confidence: &str) -> &str {
    match confidence {
        "bytes" => "its bytes",
        "layout" => "its layout",
        "semantics" => "what it means",
        other => other,
    }
}

/// C2S and S2C in words.
fn direction_name(direction: &str) -> &str {
    match direction {
        "C2S" => "the client",
        "S2C" => "the server",
        other => other,
    }
}

fn fields(card: &Card, reader: Reader<'_>) -> Html {
    if card.fields.is_empty() {
        return Html::default();
    }
    let rows: Html = card
        .fields
        .iter()
        .map(|field| {
            let place = |value: &Option<serde_json::Value>| {
                let text = value.as_ref().map(ToString::to_string);
                fact(text.unwrap_or_default().trim_matches('"'))
            };
            let source = field.provenance.as_deref().unwrap_or_default();
            let source = if source.is_empty() {
                Html::default()
            } else {
                html!("<p class=\"source\">{}</p>", reader.plain(source))
            };
            html!(
                "<tr id=\"field-{}\"><th scope=\"row\"><code>{}</code>{}</th>\
                 <td><code>{}</code></td><td class=\"number\">{}</td><td class=\"number\">{}</td>\
                 <td>{}{}<p class=\"how\">{}</p></td></tr>",
                field.name,
                field.name,
                state(field.state()),
                field.codec,
                place(&field.offset),
                place(&field.size),
                reader.plain(&field.note),
                source,
                field.evidence
            )
        })
        .collect();
    let explained = card.fields.iter().filter(|field| field.is_explained());
    html!(
        "<h2 id=\"fields\">Fields <small>{} of {} explained</small></h2>\
         <div class=\"table\"><table class=\"fields\"><thead><tr><th scope=\"col\">Name</th>\
         <th scope=\"col\">Type</th><th scope=\"col\">Offset</th><th scope=\"col\">Size</th>\
         <th scope=\"col\">What we know</th></tr></thead><tbody>{}</tbody></table></div>",
        explained.count(),
        card.fields.len(),
        rows
    )
}

fn lifecycle(card: &Card, reader: Reader<'_>) -> Html {
    let steps: Vec<(&str, Html)> = card
        .lifecycle
        .iter()
        .map(|(name, value)| {
            let text = match value {
                serde_json::Value::String(text) => text.clone(),
                serde_json::Value::Array(items) => {
                    let items = items.iter().filter_map(serde_json::Value::as_str);
                    items.collect::<Vec<_>>().join("; ")
                }
                other => other.to_string(),
            };
            (name.as_str(), reader.plain(&text))
        })
        .collect();
    let steps: Html = steps
        .iter()
        .map(|(name, text)| {
            let name = match *name {
                "created_when" => "Sent when".to_owned(),
                "if_absent" => "Without it".to_owned(),
                other => other.replace('_', " "),
            };
            html!("<dt>{}</dt><dd>{}</dd>", name, text)
        })
        .collect();
    if steps.is_empty() {
        steps
    } else {
        html!("<h2>When it matters</h2><dl class=\"steps\">{}</dl>", steps)
    }
}

fn relations(archive: &Archive, card: &Card) -> Html {
    let relations: Html = card
        .relations
        .iter()
        .map(|relation| {
            let target = if let Some(card) = archive.cards.get(&relation.to) {
                html!(
                    "<a href=\"{}\">{}</a>",
                    Kind::Card.url(&relation.to),
                    card.record.name
                )
            } else {
                code(&relation.to)
            };
            html!("<li>{} {}</li>", relation.op.replace('_', " "), target)
        })
        .collect();
    if relations.is_empty() {
        relations
    } else {
        html!("<h2>Relations</h2><ul>{}</ul>", relations)
    }
}

fn evidence(card: &Card, reader: Reader<'_>) -> Html {
    let evidence: Html = card
        .evidence
        .iter()
        .map(|evidence| {
            html!(
                "<li><b>{}</b> {}</li>",
                evidence.kind,
                reader.plain(&evidence.reference)
            )
        })
        .collect();
    if evidence.is_empty() {
        html!("<h2>Evidence</h2><p>None is written down.</p>")
    } else {
        html!("<h2>Evidence</h2><ul>{}</ul>", evidence)
    }
}

pub(crate) fn wire(archive: &Archive, name: &str) -> Option<Page> {
    let digits = name
        .strip_prefix("0x")
        .or_else(|| name.strip_prefix("0X"))?;
    let id = u32::from_str_radix(digits, 16).ok()?;
    let wire = archive.names.wire(id)?;
    let at = archive.index.wire_position(id)?;
    let component = wire.name().and_then(component_of).map(|(name, side)| {
        let receiver = match side {
            Side::Server => "the server",
            Side::Client => "the client",
        };
        html!(
            "<a href=\"{}\">{}</a>, received by {}",
            Kind::Component.url(name),
            name,
            receiver
        )
    });
    let found = wire.registration.as_ref();
    let place = |place: Option<&String>| {
        place.map_or_else(Html::default, |text| {
            Reader::new(&archive.index, "").plain(text)
        })
    };
    let about = facts(&[
        ("State", state(archive.wire_state(id))),
        ("Wire id", code(&wire.key())),
        ("As a number", html!("{}", id.to_string())),
        ("Component", component.unwrap_or_default()),
        (
            "Owner in the client",
            fact(found.map_or("", |found| &found.owner)),
        ),
        ("GUID", code(&wire.guid)),
        (
            "Registered at",
            place(found.and_then(|found| found.record_fn.as_ref())),
        ),
        ("Thunk", place(found.and_then(|found| found.thunk.as_ref()))),
        (
            "Type descriptor",
            place(found.and_then(|found| found.type_descriptor.as_ref())),
        ),
        ("Client build", code(&archive.names.build)),
    ]);
    let title = html!("<code>{}</code> {}", wire.key(), wire.title());
    let text = html!("{}{}", wire_name(wire), wire_cards(archive, id));
    Some(entry_page(archive, at, &title, &about, &text))
}

/// Where the name comes from, because one of the two sources is weaker.
fn wire_name(wire: &Wire) -> Html {
    match (&wire.registration, &wire.registry_name) {
        (Some(_), None) => {
            html!("<p>The client's own registration code ties this name to the type.</p>")
        }
        (Some(_), Some(other)) => html!(
            "<p>The client's own registration code ties this name to the type. Its type registry \
             has another one: <code>{}</code>.</p>",
            other
        ),
        (None, Some(_)) => html!(
            "<p>The name comes from the client's type registry. No registration code confirms \
             it.</p>"
        ),
        (None, None) => html!("<p>Nothing in the client gives this type a name.</p>"),
    }
}

fn wire_cards(archive: &Archive, id: u32) -> Html {
    let cards: Html = archive
        .cards_of_wire(id)
        .map(|card| {
            let explained = card.fields.iter().filter(|field| field.is_explained());
            html!(
                "<section class=\"card\"><h2><a href=\"{}\">{}</a></h2><p>{}</p>\
                 <p class=\"source\">{} {} of {} fields explained</p></section>",
                Kind::Card.url(&card.uid),
                card.name,
                Reader::new(&archive.index, "").plain(&card.summary),
                state(card.state()),
                explained.count(),
                card.fields.len()
            )
        })
        .collect();
    if cards.is_empty() {
        html!("<p>It has no card yet, so nobody has said what it carries.</p>")
    } else {
        cards
    }
}

pub(crate) fn component(archive: &Archive, name: &str) -> Option<Page> {
    let index = &archive.index;
    let component = archive.names.components.get(name)?;
    let url = Kind::Component.url(name);
    let at = index.at_url(&url)?;
    let place = component.place.as_deref();
    let system = place.and_then(|id| Some((id, archive.systems.get(id)?)));
    let belongs = match (system, place) {
        (Some((id, system)), _) => {
            html!("<a href=\"{}\">{}</a>", Kind::System.url(id), system.title)
        }
        (None, Some("engine")) => html!("The engine, not the game"),
        (None, Some("test")) => html!("Test code of the client"),
        (None, Some(other)) => fact(other),
        (None, None) => html!("Nobody has placed it"),
    };
    let source = if component.is_registered {
        "The type registry"
    } else {
        "Only the names of its messages"
    };
    let entry = &index.entries[at];
    let about = facts(&[
        ("State", entry.state.map_or_else(Html::default, state)),
        ("System", belongs),
        ("Named by", fact(source)),
    ]);
    let side = |wanted: Side, title: &str| {
        let wires = component.wires.iter().filter_map(|id| {
            let wire = archive.names.wire(*id)?;
            let (_, side) = component_of(wire.name()?)?;
            (side == wanted).then(|| index.wire(*id))?
        });
        let wires: Vec<&Entry> = wires.collect();
        if wires.is_empty() {
            Html::default()
        } else {
            html!(
                "<h2>{} <small>{}</small></h2>{}",
                title,
                wires.len(),
                rows(index, wires.into_iter())
            )
        }
    };
    let text = if component.wires.is_empty() {
        html!("<p>No message in the type table names it.</p>")
    } else {
        html!(
            "{}{}",
            side(Side::Server, "Messages to the server"),
            side(Side::Client, "Messages to the client")
        )
    };
    Some(entry_page(archive, at, &fact(name), &about, &text))
}

/// An address, however it is written, or the name of a note that has none.
pub(crate) fn function(archive: &Archive, name: &str) -> Option<Page> {
    let index = &archive.index;
    let at = match address(name) {
        Some(address) => index.address_position(address)?,
        None => index.at_url(&Kind::Function.url(name))?,
    };
    let entry = &index.entries[at];
    let landmarks: Vec<(&String, &Landmark)> = archive
        .names
        .landmarks
        .iter()
        .filter(|(key, landmark)| match entry.range {
            Some((first, _)) => landmark.range.is_some_and(|(start, _)| start == first),
            None => **key == entry.key,
        })
        .collect();
    let place = match entry.range {
        Some((first, last)) if last > first => {
            html!("{} to {}", address_text(first), address_text(last))
        }
        Some((first, _)) => html!("{}", address_text(first)),
        None => html!("{}", entry.note),
    };
    let about = facts(&[
        ("State", entry.state.map_or_else(Html::default, state)),
        ("Where", place),
        (
            "Client build",
            code(
                landmarks
                    .first()
                    .and_then(|(_, landmark)| landmark.build.as_deref())
                    .unwrap_or_default(),
            ),
        ),
        ("File", code(crate::library::FUNCTIONS)),
    ]);
    let text: Html = landmarks
        .iter()
        .map(|(key, landmark)| landmark_text(archive, key, landmark))
        .collect();
    let text = if text.is_empty() {
        html!("<p>Nobody has written what is here. The findings below cite the address.</p>")
    } else {
        text
    };
    let title = if entry.range.is_some() {
        html!("<code>{}</code>", entry.key)
    } else {
        fact(&entry.title)
    };
    Some(entry_page(archive, at, &title, &about, &text))
}

fn landmark_text(archive: &Archive, key: &str, landmark: &Landmark) -> Html {
    let reader = Reader::new(&archive.index, crate::library::FUNCTIONS);
    let line = |name: &str, text: &str| {
        if text.is_empty() {
            Html::default()
        } else {
            html!("<dt>{}</dt><dd>{}</dd>", name, reader.plain(text))
        }
    };
    let notes: Html = landmark
        .notes
        .iter()
        .map(|(name, text)| line(&name.replace('_', " "), text))
        .collect();
    html!(
        "<section class=\"landmark\"><h2>{}</h2><p>{}</p><p>{}</p><dl class=\"steps\">{}{}{}{}</dl>\
         </section>",
        key,
        state(landmark.state(&archive.names.build)),
        reader.plain(&landmark.what),
        line("Written as", &landmark.place),
        line(
            "Replaced by",
            landmark.replaced_by.as_deref().unwrap_or_default()
        ),
        line("Found by", &landmark.found_by),
        notes
    )
}

/// The types with one name. The client registers a few names more than once.
pub(crate) fn registered_type(archive: &Archive, name: &str) -> Option<Page> {
    let at = archive.index.at_url(&Kind::Type.url(name))?;
    let guids: Html = archive
        .names
        .types
        .iter()
        .filter(|registered| registered.name == name && registered.wire_type.is_none())
        .map(|registered| html!("{}<br>", code(&registered.guid)))
        .collect();
    let about = facts(&[
        ("GUID", guids),
        ("Client build", code(&archive.names.build)),
    ]);
    let text = html!(
        "<p>The client registers this type and never gives it a wire id, so it does not travel \
         as a message of its own.</p>"
    );
    let title = html!("<code>{}</code>", name);
    Some(entry_page(archive, at, &title, &about, &text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::Mark;

    #[test]
    fn states_are_counted_the_best_first() {
        let entry = |mark, label| {
            let mut entry = Entry::new(Kind::Field, "x", "x");
            entry.state = Some(State { mark, label });
            entry
        };
        let entries = [
            entry(Mark::Half, "Layout only"),
            entry(Mark::Full, "Known"),
            entry(Mark::Half, "Layout only"),
        ];
        let counts = states(entries.iter());
        let names: Vec<_> = counts
            .iter()
            .map(|(state, count)| (state_name(*state), *count))
            .collect();
        assert_eq!(
            names,
            [("known".to_owned(), 1), ("layout-only".to_owned(), 2)]
        );
    }
}
