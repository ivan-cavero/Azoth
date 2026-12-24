//! One search over everything, with the rules of `tools/everfall-knowledge/search.blood`:
//! every word must appear, a number matches however it is written, and what is linked to
//! the best answers comes along as related.

use crate::{
    archive::Archive,
    equipment::Catalog,
    html::{Html, counted, html, thousands, url_part},
    http::Request,
    index::{Entry, Index, Kind},
    items,
    page::{Page, counted_link, heading, row, rows},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// How many answers of one kind a search shows before it offers the rest.
const DIRECT_LIMIT: usize = 10;
const OTHER_LIMIT: usize = 5;

/// How many answers of a kind a page shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Amount {
    First,
    All,
}

/// With more direct answers than this, related things would be most of the archive.
const EXPAND_LIMIT: usize = 20;

/// One part of a query.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Term {
    Word(String),
    /// The digits of a hex number, without zeros before them. `0xf37`, `0x0f37` and
    /// `FUN_00000f37` are the same one, and `0xf370` is not.
    Number(String),
}

fn is_lower_hex(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

impl Term {
    /// Reads one word of a query, already in lower case.
    fn parse(word: &str) -> Self {
        let digits = word
            .strip_prefix("0x")
            .or_else(|| word.strip_prefix("fun_"))
            // An address of the client, copied without its mark.
            .or_else(|| (word.starts_with("14") && word.len() == 9).then_some(word));
        match digits.filter(|digits| is_lower_hex(digits)) {
            Some(digits) => {
                let short = digits.trim_start_matches('0');
                Self::Number(if short.is_empty() { "0" } else { short }.to_owned())
            }
            None => Self::Word(word.to_owned()),
        }
    }

    /// Where it first appears in a text in lower case.
    fn find(&self, text: &str, from: usize) -> Option<(usize, usize)> {
        match self {
            Self::Word(word) => {
                let at = from + text.get(from..)?.find(word.as_str())?;
                Some((at, at + word.len()))
            }
            Self::Number(digits) => {
                let mut from = from;
                loop {
                    let at = from + text.get(from..)?.find(digits.as_str())?;
                    if let Some(start) = whole_number(text.as_bytes(), at, digits.len()) {
                        return Some((start, at + digits.len()));
                    }
                    from = at + 1;
                }
            }
        }
    }

    fn value(&self) -> Option<u64> {
        match self {
            Self::Number(digits) => u64::from_str_radix(digits, 16).ok(),
            Self::Word(_) => None,
        }
    }
}

/// Where the number with the digits at `at` starts, its `0x` or `fun_` included. Nothing
/// when the digits are part of a longer number or of a word.
fn whole_number(text: &[u8], at: usize, digits: usize) -> Option<usize> {
    let is_word = |byte: u8| byte.is_ascii_digit() || byte.is_ascii_lowercase();
    if text.get(at + digits).is_some_and(|byte| is_word(*byte)) {
        return None;
    }
    let zeros = text[..at].iter().rev().take_while(|byte| **byte == b'0');
    let start = at - zeros.count();
    let before = &text[..start];
    if before.ends_with(b"0x") {
        return Some(start - 2);
    }
    if digits < 7 || before.last().is_some_and(|byte| is_word(*byte)) {
        return None;
    }
    Some(if before.ends_with(b"fun_") {
        start - 4
    } else {
        start
    })
}

/// How an entry answers a query, best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Fit {
    /// The query is its id.
    Exact,
    /// Every word is in its id, title or aliases.
    Direct,
    /// It is linked to a direct answer.
    Related,
    /// Every word is in its text.
    Mention,
}

impl Fit {
    const fn key(self) -> &'static str {
        match self {
            Self::Exact => "exact",
            Self::Direct => "direct",
            Self::Related => "related",
            Self::Mention => "mention",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Answer {
    fit: Fit,
    entry: usize,
}

/// Where the first term of a query sits in an entry's text line.
struct SnippetSpan {
    start: usize,
    end: usize,
    line_start: usize,
    line_end: usize,
}

struct Query {
    /// As somebody wrote it.
    text: String,
    terms: Vec<Term>,
}

impl Query {
    fn new(text: &str) -> Self {
        let words = text.to_ascii_lowercase();
        Self {
            text: text.trim().to_owned(),
            terms: words.split_whitespace().map(Term::parse).collect(),
        }
    }

    /// The address or wire id that the whole query is.
    fn number(&self) -> Option<u64> {
        match self.terms.as_slice() {
            [term] => term.value(),
            _ => None,
        }
    }

    fn all_in(&self, texts: [&str; 2]) -> bool {
        self.terms
            .iter()
            .all(|term| texts.iter().any(|text| term.find(text, 0).is_some()))
    }

    fn fit(&self, index: &Index, at: usize) -> Option<Fit> {
        let entry = &index.entries[at];
        let searchable = &index.searchable[at];
        let number = self.number();
        let is_id = match entry.kind {
            Kind::Wire => number.is_some_and(|id| Term::parse(&entry.key).value() == Some(id)),
            _ => number
                .zip(entry.range)
                .is_some_and(|(address, (first, last))| (first..=last).contains(&address)),
        };
        if is_id || entry.key.eq_ignore_ascii_case(&self.text) {
            Some(Fit::Exact)
        } else if self.all_in([&searchable.identity, ""]) {
            Some(Fit::Direct)
        } else if self.all_in([&searchable.identity, &searchable.text]) {
            Some(Fit::Mention)
        } else {
            None
        }
    }

    /// Where the first term appears, on the line of the entry's text that holds it.
    fn snippet_span(&self, index: &Index, at: usize) -> Option<SnippetSpan> {
        let lower = &index.searchable[at].text;
        let text = &index.entries[at].text;
        let (found, _) = self.terms.iter().find_map(|term| term.find(lower, 0))?;
        let line_start = lower[..found].rfind('\n').map_or(0, |at| at + 1);
        let line_end = lower[found..]
            .find('\n')
            .map_or(lower.len(), |at| found + at);
        let start = text.floor_char_boundary(line_start.max(found.saturating_sub(70)));
        let end = text.floor_char_boundary(line_end.min(found + 160));
        Some(SnippetSpan {
            start,
            end,
            line_start,
            line_end,
        })
    }

    /// The line of an entry's text where the query appears, with the words marked.
    fn snippet(&self, index: &Index, at: usize) -> Html {
        let Some(span) = self.snippet_span(index, at) else {
            return Html::default();
        };
        let lower = &index.searchable[at].text;
        let text = &index.entries[at].text;
        let mut out = Html::default();
        if span.start > span.line_start {
            out.push(&html!("…"));
        }
        let mut at = span.start;
        while let Some((from, to)) = self
            .terms
            .iter()
            .filter_map(|term| term.find(lower, at))
            .min()
            .filter(|(_, to)| *to <= span.end)
        {
            let (before, word) = (&text[at..from], &text[from..to]);
            out.push(&html!("{}<mark>{}</mark>", before, word));
            at = to;
        }
        out.push(&html!("{}", &text[at..span.end]));
        if span.end < span.line_end {
            out.push(&html!("…"));
        }
        html!("<p class=\"snippet\">{}</p>", out)
    }

    /// The same line without markup, for the JSON answer.
    fn snippet_text(&self, index: &Index, at: usize) -> Option<String> {
        let span = self.snippet_span(index, at)?;
        let text = &index.entries[at].text;
        let mut out = String::new();
        if span.start > span.line_start {
            out.push('…');
        }
        out.push_str(&text[span.start..span.end]);
        if span.end < span.line_end {
            out.push('…');
        }
        Some(out)
    }
}

struct Found {
    /// Best first, and in the order of the index among equals.
    answers: Vec<Answer>,
    is_expanded: bool,
}

fn find(index: &Index, query: &Query) -> Found {
    let mut fits: Vec<Option<Fit>> = (0..index.entries.len())
        .map(|at| query.fit(index, at))
        .collect();
    let direct: Vec<usize> = (0..fits.len())
        .filter(|at| fits[*at].is_some_and(|fit| fit <= Fit::Direct))
        .collect();
    let is_expanded = direct.len() <= EXPAND_LIMIT;
    if is_expanded {
        let mut related = BTreeSet::new();
        for at in direct {
            related.extend(index.links(at).iter().chain(index.linked_from(at)));
        }
        relate(&mut fits, related.iter().copied());
        // The work left in the systems that use what was found.
        let systems = related
            .iter()
            .filter_map(|at| index.entries[*at].key.split_once('/'))
            .filter_map(|(system, _)| index.position(&format!("system:{system}")));
        let pending = systems
            .flat_map(|system| index.linked_from(system))
            .copied()
            .filter(|at| index.entries[*at].kind == Kind::Pending);
        relate(&mut fits, pending);
    }
    let mut answers: Vec<Answer> = fits
        .into_iter()
        .enumerate()
        .filter_map(|(entry, fit)| Some(Answer { fit: fit?, entry }))
        .collect();
    answers.sort_unstable();
    Found {
        answers,
        is_expanded,
    }
}

fn relate(fits: &mut [Option<Fit>], entries: impl Iterator<Item = usize>) {
    for at in entries {
        if fits[at].is_none_or(|fit| fit > Fit::Related) {
            fits[at] = Some(Fit::Related);
        }
    }
}

pub(crate) fn page(archive: &Archive, catalog: &Catalog, request: &Request) -> Page {
    let index = &archive.index;
    let query = Query::new(request.value("q"));
    if query.terms.is_empty() {
        return Page {
            title: "Search".to_owned(),
            section: None,
            body: html!("{}{}", heading(&[], &html!("Search")), help()),
        };
    }
    let found = find(index, &query);
    let item_results = items::search_section(catalog, &query.text);
    let only = Kind::of_folder(request.value("kind"));
    let exact: Vec<&Entry> = found
        .answers
        .iter()
        .filter(|answer| answer.fit == Fit::Exact)
        .map(|answer| &index.entries[answer.entry])
        .collect();
    let exact = if exact.is_empty() || only.is_some() {
        Html::default()
    } else {
        html!(
            "<section class=\"ef-panel\"><h2>Exactly this</h2>{}</section>",
            rows(index, exact.into_iter())
        )
    };
    let kinds: Html = match only {
        Some(kind) => answers_of(index, &query, &found, kind, Amount::All),
        None => Kind::ALL
            .into_iter()
            .map(|kind| answers_of(index, &query, &found, kind, Amount::First))
            .collect(),
    };
    let count = if let Some(kind) = only {
        html!(
            "<a href=\"/search?q={}\">Every kind of answer</a>, not only {}",
            url_part(&query.text),
            kind.plural().to_ascii_lowercase()
        )
    } else {
        html!("{}", counted(found.answers.len(), "answer", "answers"))
    };
    let note = if found.is_expanded || found.answers.is_empty() {
        Html::default()
    } else {
        html!(
            "<p>Too many direct answers to add what is related to them. Use a more exact text.</p>"
        )
    };
    let answers = if kinds.is_empty() && item_results.is_empty() {
        html!(
            "<p>Nothing is written about this. Every word must appear, so fewer words find \
             more.</p>{}",
            help()
        )
    } else {
        html!("{}{}{}{}", exact, note, kinds, item_results)
    };
    Page {
        title: format!("Search: {}", query.text),
        section: None,
        body: html!(
            "{}<p class=\"lead\">{}</p>{}",
            heading(&[("Search", "/search")], &html!("{}", query.text)),
            count,
            answers
        ),
    }
}

/// The answers of one kind, the direct ones first.
fn answers_of(index: &Index, query: &Query, found: &Found, kind: Kind, amount: Amount) -> Html {
    let answers: Vec<Answer> = found
        .answers
        .iter()
        .filter(|answer| index.entries[answer.entry].kind == kind)
        .copied()
        .collect();
    if answers.is_empty() {
        return Html::default();
    }
    let (direct_limit, other_limit) = match amount {
        Amount::First => (DIRECT_LIMIT, OTHER_LIMIT),
        Amount::All => (usize::MAX, usize::MAX),
    };
    let others_at = answers.partition_point(|answer| answer.fit <= Fit::Direct);
    let (direct, others) = answers.split_at(others_at);
    let shown = direct_limit.min(direct.len()) + other_limit.min(others.len());
    let rows: Html = direct
        .iter()
        .take(direct_limit)
        .chain(others.iter().take(other_limit))
        .map(|answer| {
            let related = if answer.fit == Fit::Related {
                html!("<span class=\"note\">related</span>")
            } else {
                Html::default()
            };
            let snippet = if answer.fit <= Fit::Direct {
                Html::default()
            } else {
                query.snippet(index, answer.entry)
            };
            let entry = &index.entries[answer.entry];
            row(index, entry, &entry.note, &html!("{}{}", related, snippet))
        })
        .collect();
    let rest = if shown < answers.len() {
        let url = format!("/search?q={}&kind={}", url_part(&query.text), kind.folder());
        html!(
            "<p>{}</p>",
            counted_link(answers.len(), "answer here", "answers here", &url)
        )
    } else {
        Html::default()
    };
    html!(
        "<section id=\"{}\"><h2>{} <small>{}</small></h2><ul class=\"rows\">{}</ul>{}</section>",
        kind.folder(),
        kind.plural(),
        thousands(answers.len()),
        rows,
        rest
    )
}

/// One JSON answer, with the same fit and snippet the HTML shows.
fn answer_json(index: &Index, query: &Query, answer: Answer) -> Value {
    let entry = &index.entries[answer.entry];
    let snippet = if answer.fit <= Fit::Direct {
        None
    } else {
        query.snippet_text(index, answer.entry)
    };
    json!({
        "kind": entry.kind.folder(),
        "key": entry.key,
        "title": entry.title,
        "url": entry.url,
        "state": entry.state.map(|found| found.label),
        "note": (!entry.note.is_empty()).then_some(entry.note.as_str()),
        "fit": answer.fit.key(),
        "snippet": snippet,
    })
}

fn group_json(
    index: &Index,
    query: &Query,
    found: &Found,
    kind: Kind,
    amount: Amount,
) -> Option<Value> {
    let answers: Vec<Answer> = found
        .answers
        .iter()
        .filter(|answer| index.entries[answer.entry].kind == kind)
        .copied()
        .collect();
    if answers.is_empty() {
        return None;
    }
    let (direct_limit, other_limit) = match amount {
        Amount::First => (DIRECT_LIMIT, OTHER_LIMIT),
        Amount::All => (usize::MAX, usize::MAX),
    };
    let others_at = answers.partition_point(|answer| answer.fit <= Fit::Direct);
    let (direct, others) = answers.split_at(others_at);
    let shown: Vec<Value> = direct
        .iter()
        .take(direct_limit)
        .chain(others.iter().take(other_limit))
        .map(|answer| answer_json(index, query, *answer))
        .collect();
    let shown_count = shown.len();
    Some(json!({
        "kind": kind.folder(),
        "name": kind.plural(),
        "total": answers.len(),
        "shown": shown_count,
        "more": shown_count < answers.len(),
        "answers": shown,
    }))
}

/// The same search as the HTML page, as JSON for an AI or a script.
pub(crate) fn data(archive: &Archive, catalog: &Catalog, request: &Request) -> Value {
    let index = &archive.index;
    let query = Query::new(request.value("q"));
    let found = find(index, &query);
    let only = Kind::of_folder(request.value("kind"));
    let exact: Vec<Value> = if only.is_none() {
        found
            .answers
            .iter()
            .filter(|answer| answer.fit == Fit::Exact)
            .map(|answer| answer_json(index, &query, *answer))
            .collect()
    } else {
        Vec::new()
    };
    let mut groups: Vec<Value> = Kind::ALL
        .into_iter()
        .filter(|kind| only.is_none_or(|only| only == *kind))
        .filter_map(|kind| {
            let amount = if only.is_some() {
                Amount::All
            } else {
                Amount::First
            };
            group_json(index, &query, &found, kind, amount)
        })
        .collect();
    if only.is_none()
        && let Some(items) = items::search_group(catalog, &query.text)
    {
        groups.push(items);
    }
    json!({
        "query": query.text,
        "kind": only.map(Kind::folder),
        "total": found.answers.len(),
        "expanded": found.is_expanded,
        "exact": exact,
        "groups": groups,
    })
}

fn help() -> Html {
    let examples: Html = [
        ("0x8a", "a wire id"),
        ("0x146e65660", "an address; FUN_146e65660 finds the same"),
        ("PlayerComponent", "a name, or a part of it"),
        ("equip item", "words, which must all appear"),
    ]
    .iter()
    .map(|(query, about)| {
        html!(
            "<li><a href=\"/search?q={}\"><code>{}</code></a> {}</li>",
            url_part(query),
            query,
            about
        )
    })
    .collect();
    html!(
        "<p>It reads every record, name, document and commit. Try:</p><ul>{}</ul>\
         <p class=\"source\">Machine-readable: <a href=\"/api/search.json?q=0x8a\">\
         /api/search.json?q=…</a>, and the index is <a href=\"/llms.txt\">/llms.txt</a>.</p>",
        examples
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index() -> Index {
        let mut index = Index::default();
        let mut wire = Entry::new(Kind::Wire, "0x8a", "SyncData");
        wire.aliases = "wire 138".to_owned();
        let wire = index.add(wire);
        index.name_wire(0x8a, wire);
        let mut function = Entry::new(Kind::Function, "0x146e65660", "counter_writer");
        function.range = Some((0x1_46e6_5660, 0x1_46e6_5700));
        let function = index.add(function);
        index.name_address(0x1_46e6_5660, function);
        let mut finding = Entry::new(Kind::Finding, "finding-a", "The counter moves");
        finding.text = "First line\nFUN_146e65660 writes it on wire 0x8a. Ñandú <b>".to_owned();
        let finding = index.add(finding);
        index.name("finding-a", finding);
        let mut other = Entry::new(Kind::Finding, "finding-b", "Another");
        other.text = "the byte 0x8ab, the address 0x246e65660".to_owned();
        index.add(other);
        index.connect(&[]);
        index
    }

    fn answers(text: &str) -> Vec<(String, Fit)> {
        let index = index();
        let found = find(&index, &Query::new(text));
        let answers = found.answers.iter();
        answers
            .map(|answer| (index.entries[answer.entry].key.clone(), answer.fit))
            .collect()
    }

    #[test]
    fn a_number_is_the_same_however_it_is_written() {
        let expected = [
            ("0x8a".to_owned(), Fit::Exact),
            ("finding-a".to_owned(), Fit::Related),
        ];
        for text in ["0x8a", "0x08A", "FUN_0000008a"] {
            assert_eq!(answers(text), expected, "{text}");
        }
        for text in ["0x146e65660", "FUN_146e65660", "146e65660", "0x146e65680"] {
            assert_eq!(
                answers(text)[0],
                ("0x146e65660".to_owned(), Fit::Exact),
                "{text}"
            );
        }
    }

    #[test]
    fn a_number_inside_a_longer_one_is_not_an_answer() {
        let has = |text: &str, term: &str| Term::parse(term).find(text, 0).is_some();
        assert!(has("on 0xf37 today", "0xf37"));
        assert!(has("on 0x0f37", "0xf37"));
        assert!(has("fun_142746100()", "0x142746100"));
        assert!(!has("0xf370", "0xf37"));
        assert!(!has("0x1f37", "0xf37"));
        assert!(!has("the f37 byte", "0xf37"));
        assert!(has("the 142746100 address", "0x142746100"));
    }

    #[test]
    fn every_word_must_appear_and_the_title_wins() {
        assert_eq!(
            answers("counter moves")[0],
            ("finding-a".to_owned(), Fit::Direct)
        );
        assert_eq!(
            answers("counter wire")[0],
            ("finding-a".to_owned(), Fit::Mention)
        );
        assert!(answers("counter nothing").is_empty());
    }

    fn empty_catalog() -> Catalog {
        Catalog::load(&std::env::temp_dir().join("everfall-intranet-search-tests-missing"))
    }

    #[test]
    fn the_json_search_has_the_same_answers_and_links() {
        let mut archive = Archive::default();
        archive.index = index();
        let catalog = empty_catalog();
        let request = Request::parse("/api/search.json?q=0x8a").unwrap();
        let value = data(&archive, &catalog, &request);
        assert_eq!(value["query"], "0x8a");
        assert!(value["total"].as_u64().unwrap() >= 2);
        assert_eq!(value["exact"][0]["url"], "/wires/0x8a");
        assert_eq!(value["exact"][0]["kind"], "wires");
        let groups = value["groups"].as_array().unwrap();
        let findings = groups
            .iter()
            .find(|group| group["kind"] == "findings")
            .unwrap();
        let answer = &findings["answers"][0];
        assert_eq!(answer["url"], "/findings/finding-a");
        assert_eq!(answer["fit"], "related");
        assert!(answer["snippet"].as_str().unwrap().contains("0x8a"));
        let request = Request::parse("/api/search.json?q=0x8a&kind=findings").unwrap();
        let value = data(&archive, &catalog, &request);
        assert!(value["exact"].as_array().unwrap().is_empty());
        assert_eq!(value["groups"].as_array().unwrap().len(), 1);
        assert_eq!(value["groups"][0]["kind"], "findings");
        let missing = data(
            &Archive::default(),
            &catalog,
            &Request::parse("/api/search.json?q=absent").unwrap(),
        );
        assert_eq!(missing["total"], 0);
        assert!(missing["groups"].as_array().unwrap().is_empty());
    }

    #[test]
    fn a_snippet_marks_the_words_and_escapes_the_rest() {
        let index = index();
        let shown = Query::new("0x8a").snippet(&index, 2);
        assert_eq!(
            shown.as_str(),
            "<p class=\"snippet\">FUN_146e65660 writes it on wire <mark>0x8a</mark>. Ñandú \
             &lt;b&gt;</p>"
        );
        assert!(Query::new("absent").snippet(&index, 2).is_empty());
    }
}
