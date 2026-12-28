//! Markdown to markup, for the subset the records use. Raw HTML in a file is shown as
//! text, never run. A word that names something with a page becomes a link.

use crate::{
    html::{Html, html},
    index::{Index, Mention},
    pictures::{Pictures, is_safe_file, is_safe_id},
};
use std::collections::HashSet;

/// Reads the text of one file.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Reader<'a> {
    pub(crate) index: &'a Index,
    /// The folder of the file, to follow its relative links.
    pub(crate) folder: &'a str,
    /// The wire ids the record says it is about.
    pub(crate) wires: &'a [String],
    /// The kept pictures on this computer, so a picture line can say if one is missing.
    pub(crate) pictures: Option<&'a Pictures>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Linking {
    On,
    Off,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Spacing {
    Loose,
    Tight,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(index: &'a Index, path: &'a str) -> Self {
        Self {
            index,
            folder: path.rsplit_once('/').map_or("", |(folder, _)| folder),
            wires: &[],
            pictures: None,
        }
    }

    /// Renders note picture lines against these kept pictures.
    pub(crate) fn pictures(mut self, pictures: &'a Pictures) -> Self {
        self.pictures = Some(pictures);
        self
    }

    /// A whole text: headings, lists, tables and code.
    pub(crate) fn text(self, markdown: &str) -> Html {
        let lines: Vec<&str> = markdown.lines().collect();
        let mut writer = Writer {
            reader: self,
            top_level: top_level(&lines),
            anchors: HashSet::new(),
            out: Html::default(),
        };
        writer.blocks(&lines, Spacing::Loose);
        writer.out
    }

    /// One paragraph, without the tags around it.
    pub(crate) fn line(self, markdown: &str) -> Html {
        self.inline(markdown, Linking::On)
    }

    /// Text that is already inside a link, such as a title in a list.
    pub(crate) fn title(self, markdown: &str) -> Html {
        self.inline(markdown, Linking::Off)
    }

    /// The prose of a JSON record, with its links. Only its code is marked: a star or a
    /// bracket there is part of an expression.
    pub(crate) fn plain(self, text: &str) -> Html {
        let inline = Inline::new(self, text);
        let mut out = Html::default();
        let mut at = 0;
        while let Some(found) = text[at..].find('`') {
            let start = at + found;
            let Some((code, next)) = inline.code_span(start, text.len(), Linking::On) else {
                break;
            };
            out.push(&inline.words(at, start, Linking::On));
            out.push(&code);
            at = next;
        }
        out.push(&inline.words(at, text.len(), Linking::On));
        out
    }

    fn inline(self, text: &str, linking: Linking) -> Html {
        Inline::new(self, text).range(0, text.len(), linking)
    }
}

// --- Blocks ------------------------------------------------------------------

struct Writer<'a> {
    reader: Reader<'a>,
    /// The level of the highest heading, which becomes an `h2` under the page title.
    top_level: usize,
    anchors: HashSet<String>,
    out: Html,
}

/// The start of a list item.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Bullet {
    indent: usize,
    /// Where the item's own text starts.
    text_at: usize,
    number: Option<usize>,
}

impl Writer<'_> {
    fn blocks(&mut self, lines: &[&str], spacing: Spacing) {
        let mut at = 0;
        while at < lines.len() {
            let line = lines[at];
            let rest = &lines[at..];
            at += if line.trim().is_empty() {
                1
            } else if let Some(fence) = fence_of(line) {
                self.fenced_code(rest, fence)
            } else if let Some((level, text)) = heading_of(line) {
                self.heading(level, text);
                1
            } else if line.trim_start().starts_with("<!--") {
                // A note to whoever edits the file.
                1 + rest
                    .iter()
                    .position(|line| line.contains("-->"))
                    .unwrap_or(rest.len() - 1)
            } else if is_rule(line) {
                self.out.push(&html!("<hr>"));
                1
            } else if is_table(rest) {
                self.table(rest)
            } else if line.trim_start().starts_with('>') {
                self.quote(rest)
            } else if let Some(bullet) = bullet_of(line) {
                self.list(rest, bullet)
            } else if line.starts_with("    ") {
                self.indented_code(rest)
            } else {
                self.paragraph(rest, spacing)
            };
        }
    }

    fn heading(&mut self, level: usize, text: &str) {
        let level = (level - self.top_level + 2).min(6);
        let base = anchor(text);
        let mut name = base.clone();
        let mut copy = 1;
        while !self.anchors.insert(name.clone()) {
            name = format!("{base}-{copy}");
            copy += 1;
        }
        let text = self.reader.line(text);
        self.out
            .push(&html!("<h{} id=\"{}\">{}</h{}>", level, name, text, level));
    }

    fn paragraph(&mut self, lines: &[&str], spacing: Spacing) -> usize {
        let count = 1 + lines
            .iter()
            .skip(1)
            .take_while(|line| !ends_paragraph(line))
            .count();
        let text = lines[..count]
            .iter()
            .map(|line| line.trim())
            .collect::<Vec<_>>()
            .join("\n");
        let text = self.reader.line(&text);
        self.out.push(&match spacing {
            Spacing::Loose => html!("<p>{}</p>", text),
            Spacing::Tight => html!("{} ", text),
        });
        count
    }

    fn fenced_code(&mut self, lines: &[&str], fence: &str) -> usize {
        let body = &lines[1..];
        let length = body
            .iter()
            .position(|line| line.trim().starts_with(fence))
            .unwrap_or(body.len());
        let indent = indent_of(lines[0]);
        let code: Vec<&str> = body[..length]
            .iter()
            .map(|line| &line[indent.min(indent_of(line))..])
            .collect();
        self.code(&code);
        length + 2
    }

    fn indented_code(&mut self, lines: &[&str]) -> usize {
        let count = lines
            .iter()
            .take_while(|line| line.starts_with("    ") || line.trim().is_empty())
            .count();
        let code: Vec<&str> = lines[..count]
            .iter()
            .map(|line| line.get(4..).unwrap_or_default())
            .collect();
        self.code(&code);
        count
    }

    fn code(&mut self, lines: &[&str]) {
        let code = lines.join("\n");
        self.out
            .push(&html!("<pre><code>{}</code></pre>", code.trim_end()));
    }

    fn quote(&mut self, lines: &[&str]) -> usize {
        let count = lines
            .iter()
            .take_while(|line| line.trim_start().starts_with('>'))
            .count();
        let inner: Vec<&str> = lines[..count]
            .iter()
            .map(|line| {
                let text = &line.trim_start()[1..];
                text.strip_prefix(' ').unwrap_or(text)
            })
            .collect();
        self.out.push(&html!("<blockquote>"));
        self.blocks(&inner, Spacing::Loose);
        self.out.push(&html!("</blockquote>"));
        count
    }

    fn list(&mut self, lines: &[&str], first: Bullet) -> usize {
        let is_ordered = first.number.is_some();
        self.out.push(&match first.number {
            Some(1) => html!("<ol>"),
            Some(number) => html!("<ol start=\"{}\">", number),
            None => html!("<ul>"),
        });
        let mut at = 0;
        while let Some(bullet) = lines.get(at).and_then(|line| bullet_of(line)) {
            if bullet.indent < first.indent || bullet.number.is_some() != is_ordered {
                break;
            }
            let (item, count) = item_lines(&lines[at..], bullet);
            let is_loose = item.iter().any(|line| line.trim().is_empty());
            self.out.push(&html!("<li>"));
            self.blocks(
                &item,
                if is_loose {
                    Spacing::Loose
                } else {
                    Spacing::Tight
                },
            );
            self.out.push(&html!("</li>"));
            at += count;
        }
        self.out.push(&if is_ordered {
            html!("</ol>")
        } else {
            html!("</ul>")
        });
        at
    }

    fn table(&mut self, lines: &[&str]) -> usize {
        let count = lines.iter().take_while(|line| line.contains('|')).count();
        let sides: Vec<&str> = cells(lines[1])
            .iter()
            .map(|cell| match (cell.starts_with(':'), cell.ends_with(':')) {
                (true, true) => "middle",
                (false, true) => "end",
                _ => "start",
            })
            .collect();
        let row = |line: &str, open: &Html, close: &Html| -> Html {
            cells(line)
                .iter()
                .enumerate()
                .map(|(column, cell)| {
                    let side = sides.get(column).copied().unwrap_or("start");
                    let text = self.reader.line(cell);
                    html!("<{} class=\"{}\">{}</{}>", open, side, text, close)
                })
                .collect()
        };
        let (head, data) = (html!("th scope=\"col\""), html!("td"));
        let header = row(lines[0], &head, &html!("th"));
        let body: Html = lines[2..count]
            .iter()
            .map(|line| html!("<tr>{}</tr>", row(line, &data, &data)))
            .collect();
        self.out.push(&html!(
            "<div class=\"table\"><table><thead><tr>{}</tr></thead><tbody>{}</tbody></table></div>",
            header,
            body
        ));
        count
    }
}

/// The lines of one list item without its bullet and indent, and how many it took.
fn item_lines<'a>(lines: &[&'a str], bullet: Bullet) -> (Vec<&'a str>, usize) {
    let mut item = vec![&lines[0][bullet.text_at..]];
    let mut at = 1;
    while at < lines.len() {
        let line = lines[at];
        if line.trim().is_empty() {
            let continues = lines[at..]
                .iter()
                .find(|line| !line.trim().is_empty())
                .is_some_and(|line| indent_of(line) > bullet.indent);
            if !continues {
                break;
            }
            item.push("");
        } else if indent_of(line) > bullet.indent {
            item.push(&line[bullet.text_at.min(indent_of(line))..]);
        } else if bullet_of(line).is_some()
            || ends_paragraph(line)
            || lines[at - 1].trim().is_empty()
        {
            break;
        } else {
            item.push(line);
        }
        at += 1;
    }
    // Blank lines between two items belong to neither.
    let blank = lines[at..]
        .iter()
        .take_while(|line| line.trim().is_empty())
        .count();
    (item, at + blank)
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

fn fence_of(line: &str) -> Option<&'static str> {
    let line = line.trim_start();
    ["```", "~~~"]
        .into_iter()
        .find(|fence| line.starts_with(fence))
}

fn heading_of(line: &str) -> Option<(usize, &str)> {
    let level = line.bytes().take_while(|byte| *byte == b'#').count();
    let text = line[level..].strip_prefix(' ')?;
    (1..=6)
        .contains(&level)
        .then(|| (level, text.trim().trim_end_matches('#').trim_end()))
}

/// The lowest heading level of a text, outside its code.
fn top_level(lines: &[&str]) -> usize {
    let mut is_code = false;
    lines
        .iter()
        .filter_map(|line| {
            is_code ^= fence_of(line).is_some();
            heading_of(line).filter(|_| !is_code)
        })
        .map(|(level, _)| level)
        .min()
        .unwrap_or(1)
}

fn is_rule(line: &str) -> bool {
    let signs: Vec<u8> = line.bytes().filter(|byte| *byte != b' ').collect();
    signs.len() >= 3 && b"-*_".contains(&signs[0]) && signs.iter().all(|sign| *sign == signs[0])
}

fn is_table(lines: &[&str]) -> bool {
    let is_divider = |line: &str| {
        line.contains('-') && line.contains('|') && line.bytes().all(|byte| b" |:-".contains(&byte))
    };
    lines[0].contains('|') && lines.get(1).is_some_and(|line| is_divider(line))
}

fn bullet_of(line: &str) -> Option<Bullet> {
    let indent = indent_of(line);
    let text = &line[indent..];
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    let (sign, number) = if digits > 0 && text[digits..].starts_with(['.', ')']) {
        (digits + 1, Some(text[..digits].parse().ok()?))
    } else if text.starts_with(['-', '*', '+']) {
        (1, None)
    } else {
        return None;
    };
    let gap = indent_of(&text[sign..]);
    (gap > 0).then_some(Bullet {
        indent,
        text_at: indent + sign + gap,
        number,
    })
}

/// True for a line that cannot be the next line of a paragraph.
fn ends_paragraph(line: &str) -> bool {
    line.trim().is_empty()
        || heading_of(line).is_some()
        || fence_of(line).is_some()
        || line.trim_start().starts_with('>')
        || line.trim_start().starts_with('|')
        || bullet_of(line).is_some_and(|bullet| bullet.number.is_none_or(|number| number == 1))
}

/// The cells of a table row. `\|` is a bar inside a cell.
pub(crate) fn cells(line: &str) -> Vec<String> {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let mut cells = vec![String::new()];
    let mut is_escaped = false;
    for sign in line.chars() {
        let cell = cells.last_mut().expect("the list starts with one cell");
        if sign == '|' && is_escaped {
            cell.pop();
            cell.push('|');
        } else if sign == '|' {
            cells.push(String::new());
        } else {
            cell.push(sign);
        }
        is_escaped = sign == '\\' && !is_escaped;
    }
    if cells.last().is_some_and(|last| last.trim().is_empty()) {
        cells.pop();
    }
    cells.iter().map(|cell| cell.trim().to_owned()).collect()
}

/// One `## ` section of a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Part<'a> {
    pub(crate) heading: &'a str,
    pub(crate) text: &'a str,
    /// Where it starts and ends in the whole text, its heading included.
    pub(crate) start: usize,
    pub(crate) end: usize,
}

/// The first section whose heading starts with these words.
pub(crate) fn section<'a>(text: &'a str, title: &str) -> Option<Part<'a>> {
    let mut found: Option<(&str, usize, usize)> = None;
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let start = at;
        at += line.len();
        let Some(heading) = line.strip_prefix("## ") else {
            continue;
        };
        if let Some((heading, from, text_at)) = found {
            return Some(Part {
                heading,
                text: &text[text_at..start],
                start: from,
                end: start,
            });
        }
        if heading.starts_with(title) {
            found = Some((heading.trim_end(), start, at));
        }
    }
    found.map(|(heading, start, text_at)| Part {
        heading,
        text: &text[text_at..],
        start,
        end: text.len(),
    })
}
/// The anchor of a heading, written as GitHub writes it.
pub(crate) fn anchor(heading: &str) -> String {
    heading
        .chars()
        .filter_map(|sign| match sign {
            ' ' => Some('-'),
            '-' | '_' => Some(sign),
            _ if sign.is_alphanumeric() => Some(sign.to_ascii_lowercase()),
            _ => None,
        })
        .collect()
}

// --- Inside a paragraph ------------------------------------------------------

struct Inline<'a> {
    reader: Reader<'a>,
    source: &'a str,
    /// Found once over the whole text, so "wire `0x8a`" is read as one expression.
    mentions: Vec<Mention>,
}

impl<'a> Inline<'a> {
    fn new(reader: Reader<'a>, source: &'a str) -> Self {
        Self {
            reader,
            source,
            mentions: reader.index.mentions(source, reader.wires),
        }
    }

    fn range(&self, start: usize, end: usize, linking: Linking) -> Html {
        let mut out = Html::default();
        let mut plain = start;
        let mut at = start;
        while at < end {
            if let Some((markup, next)) = self.special(at, end, linking) {
                out.push(&self.words(plain, at, linking));
                out.push(&markup);
                at = next;
                plain = next;
            } else {
                at += self.source[at..].chars().next().map_or(1, char::len_utf8);
            }
        }
        out.push(&self.words(plain, end, linking));
        out
    }

    /// Reads the expression that starts here, if one does, and says where it ends.
    fn special(&self, at: usize, end: usize, linking: Linking) -> Option<(Html, usize)> {
        let rest = &self.source[at..end];
        match rest.as_bytes()[0] {
            b'\\' => {
                let sign = rest[1..]
                    .chars()
                    .next()
                    .filter(char::is_ascii_punctuation)?;
                Some((html!("{}", sign.to_string()), at + 2))
            }
            b'`' => self.code_span(at, end, linking),
            b'!' if rest.starts_with("![") => {
                let (text, target, next) = self.link_parts(at + 1, end)?;
                let caption = self.range(text.0, text.1, Linking::Off);
                let Some((id, file)) = history_target(target) else {
                    // A picture that does not use the fixed history form stays its text.
                    return Some((caption, next));
                };
                let alt = &self.source[text.0..text.1];
                let markup = if self
                    .reader
                    .pictures
                    .is_some_and(|pictures| pictures.is_here(id, file))
                {
                    let url = format!("/history/{id}/{file}");
                    html!(
                        "<span class=\"note-picture\"><a href=\"{}\"><img src=\"{}\" alt=\"{}\" loading=\"lazy\" decoding=\"async\"></a><span class=\"caption\">{}</span></span>",
                        url,
                        url,
                        alt,
                        caption
                    )
                } else {
                    html!(
                        "<span class=\"note-picture missing\"><span class=\"caption\">{}</span> <span class=\"missing\">picture not on this computer</span></span>",
                        caption
                    )
                };
                Some((markup, next))
            }
            b'[' => self.link(at, end, linking),
            b'<' => {
                let url = &rest[1..rest.find('>')?];
                (is_web(url) && linking == Linking::On)
                    .then(|| (external(url, &html!("{}", url)), at + url.len() + 2))
            }
            b'h' if linking == Linking::On && self.starts_word(at) && is_web(rest) => {
                let length = rest
                    .find(|sign: char| sign.is_whitespace() || "<>\"`)|".contains(sign))
                    .unwrap_or(rest.len());
                let url = rest[..length].trim_end_matches(['.', ',', ';', ':', '\'']);
                Some((external(url, &html!("{}", url)), at + url.len()))
            }
            b'*' | b'_' | b'~' => self.emphasis(at, end, linking),
            _ => None,
        }
    }

    fn starts_word(&self, at: usize) -> bool {
        !self.source[..at].ends_with(|sign: char| sign.is_alphanumeric())
    }

    fn code_span(&self, at: usize, end: usize, linking: Linking) -> Option<(Html, usize)> {
        let ticks = self.ticks(at, end);
        let mut close = at + ticks;
        loop {
            close += self.source[close..end].find('`')?;
            let length = self.ticks(close, end);
            if length == ticks {
                break;
            }
            close += length;
        }
        let (mut from, mut to) = (at + ticks, close);
        let code = &self.source[from..to];
        if code.len() > 2 && code.starts_with(' ') && code.ends_with(' ') {
            from += 1;
            to -= 1;
        }
        let code = html!("<code>{}</code>", self.words(from, to, linking));
        Some((code, close + ticks))
    }

    fn ticks(&self, at: usize, end: usize) -> usize {
        self.source[at..end]
            .bytes()
            .take_while(|byte| *byte == b'`')
            .count()
    }

    /// The range of the text, the target and the end of `[text](target)`.
    fn link_parts(&self, at: usize, end: usize) -> Option<((usize, usize), &'a str, usize)> {
        let source = self.source;
        let mut depth = 0;
        let mut close = at;
        loop {
            match source.as_bytes().get(close).filter(|_| close < end)? {
                b'\\' => close += 1,
                b'`' => {
                    let (_, next) = self.code_span(close, end, Linking::Off)?;
                    close = next - 1;
                }
                b'[' => depth += 1,
                b']' if depth == 1 => break,
                b']' => depth -= 1,
                _ => {}
            }
            close += 1;
        }
        let target_at = close + 2;
        if !source[close + 1..end].starts_with('(') {
            return None;
        }
        let length = source[target_at..end].find(')')?;
        let target = source[target_at..target_at + length]
            .split(' ')
            .next()
            .unwrap_or_default()
            .trim_matches(['<', '>']);
        Some(((at + 1, close), target, target_at + length + 1))
    }

    fn link(&self, at: usize, end: usize, linking: Linking) -> Option<(Html, usize)> {
        let (text, target, next) = self.link_parts(at, end)?;
        let text = self.range(text.0, text.1, Linking::Off);
        if linking == Linking::Off {
            return Some((text, next));
        }
        Some((self.reader.follow(target, &text), next))
    }

    fn emphasis(&self, at: usize, end: usize, linking: Linking) -> Option<(Html, usize)> {
        let rest = &self.source[at..end];
        for (sign, tag) in [
            ("**", "strong"),
            ("__", "strong"),
            ("~~", "s"),
            ("*", "em"),
            ("_", "em"),
        ] {
            if !rest.starts_with(sign) {
                continue;
            }
            // `snake_case` is a name, not an emphasis.
            if sign.starts_with('_') && !self.starts_word(at) {
                return None;
            }
            let from = at + sign.len();
            let to = self.closing(sign, from, end)?;
            let inner = self.range(from, to, linking);
            let tag = Html::trusted(tag.to_owned());
            return Some((html!("<{}>{}</{}>", tag, inner, tag), to + sign.len()));
        }
        None
    }

    fn closing(&self, sign: &str, from: usize, end: usize) -> Option<usize> {
        let source = self.source;
        if source[from..end].starts_with(char::is_whitespace) {
            return None;
        }
        let mut at = from;
        while at < end {
            let rest = &source[at..end];
            if rest.starts_with('\\') {
                at += 2;
                continue;
            }
            if rest.starts_with('`') {
                at = self
                    .code_span(at, end, Linking::Off)
                    .map_or(at + 1, |(_, next)| next);
                continue;
            }
            let ends_here = at > from
                && rest.starts_with(sign)
                && !source[..at].ends_with(char::is_whitespace)
                && !(sign == "*" && rest.starts_with("**"))
                && !(sign.starts_with('_')
                    && rest[sign.len()..].starts_with(|next: char| next.is_alphanumeric()));
            if ends_here {
                return Some(at);
            }
            let is_double = sign == "*" && rest.starts_with("**");
            at += if is_double {
                2
            } else {
                rest.chars().next().map_or(1, char::len_utf8)
            };
        }
        None
    }

    /// Text without Markdown, where a word that names something becomes a link.
    fn words(&self, start: usize, end: usize, linking: Linking) -> Html {
        let mut out = Html::default();
        let mut at = start;
        if linking == Linking::On {
            for found in &self.mentions {
                if found.start < at || found.end > end {
                    continue;
                }
                out.push(&html!("{}", self.source[at..found.start]));
                let entry = &self.reader.index.entries[found.entry];
                let word = &self.source[found.start..found.end];
                out.push(&if entry.title == word {
                    html!("<a href=\"{}\">{}</a>", entry.url, word)
                } else {
                    html!(
                        "<a href=\"{}\" title=\"{}\">{}</a>",
                        entry.url,
                        entry.title,
                        word
                    )
                });
                at = found.end;
            }
        }
        out.push(&html!("{}", self.source[at.min(end)..end]));
        out
    }
}

impl Reader<'_> {
    /// A link to a page of this site, to the web, or plain text when it leads elsewhere.
    fn follow(&self, target: &str, text: &Html) -> Html {
        if is_web(target) {
            return external(target, text);
        }
        if let Some(anchor) = target.strip_prefix('#') {
            return html!("<a href=\"#{}\">{}</a>", anchor, text);
        }
        let (path, anchor) = target.split_once('#').unwrap_or((target, ""));
        let found = resolve(self.folder, path)
            .and_then(|path| self.index.find(&path))
            .or_else(|| self.index.find(path));
        match found {
            Some(entry) if anchor.is_empty() => {
                html!(
                    "<a href=\"{}\" title=\"{}\">{}</a>",
                    entry.url,
                    entry.title,
                    text
                )
            }
            Some(entry) => {
                html!(
                    "<a href=\"{}#{}\" title=\"{}\">{}</a>",
                    entry.url,
                    anchor,
                    entry.title,
                    text
                )
            }
            None => html!(
                "<span class=\"unserved\" title=\"{} is not on this site\">{}</span>",
                target,
                text
            ),
        }
    }
}

/// The fixed note picture target: `history:<id>/<name>.webp`.
fn history_target(target: &str) -> Option<(&str, &str)> {
    let rest = target.strip_prefix("history:")?;
    let (id, file) = rest.split_once('/')?;
    (is_safe_id(id) && is_safe_file(file)).then_some((id, file))
}

fn is_web(target: &str) -> bool {
    target.starts_with("https://") || target.starts_with("http://")
}

fn external(url: &str, text: &Html) -> Html {
    html!("<a href=\"{}\" rel=\"noreferrer\">{}</a>", url, text)
}

/// The repository path of a relative link, or nothing when it leaves the repository.
fn resolve(folder: &str, target: &str) -> Option<String> {
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    Some(parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::{Entry, Kind};

    fn index() -> Index {
        let mut index = Index::default();
        let finding = index.add(Entry::new(Kind::Finding, "finding-x", "What \"x\" is"));
        index.name("finding-x", finding);
        index.name_file("research/findings/x.md", finding);
        let wire = index.add(Entry::new(Kind::Wire, "0x8a", "SyncData"));
        index.name_wire(0x8a, wire);
        index
    }

    fn text(markdown: &str) -> String {
        let index = index();
        Reader::new(&index, "research/pending/y.md")
            .text(markdown)
            .as_str()
            .to_owned()
    }

    #[test]
    fn html_in_a_record_is_shown_and_never_run() {
        assert_eq!(
            text("<script>alert(1)</script> <img src=x onerror=alert(1)>"),
            "<p>&lt;script&gt;alert(1)&lt;/script&gt; &lt;img src=x onerror=alert(1)&gt;</p>"
        );
        assert_eq!(
            text("```\n</code><script>\n```"),
            "<pre><code>&lt;/code&gt;&lt;script&gt;</code></pre>"
        );
        let cell = text("| a |\n| --- |\n| <b> |");
        assert!(
            cell.contains("<td class=\"start\">&lt;b&gt;</td>"),
            "{cell}"
        );
        assert!(text("# \"><script>").contains("<h2 id=\"script\">&quot;&gt;&lt;script&gt;</h2>"));
    }

    #[test]
    fn a_link_goes_to_a_page_or_the_web_and_nowhere_else() {
        assert_eq!(
            text("[x](../findings/x.md)"),
            "<p><a href=\"/findings/finding-x\" title=\"What &quot;x&quot; is\">x</a></p>"
        );
        assert!(text("[x](../findings/x.md#a-b)").contains("href=\"/findings/finding-x#a-b\""));
        assert!(
            text("[w](https://a.example/?q=\"b)").contains("href=\"https://a.example/?q=&quot;b\"")
        );
        for wrong in [
            "[x](javascript:alert(1))",
            "[x](data:text/html,x)",
            "[x](//evil.example)",
            "[x](../../../../etc/passwd)",
            "[x](../../.env)",
        ] {
            let shown = text(wrong);
            assert!(!shown.contains("href"), "{wrong} became {shown}");
        }
        assert_eq!(text("![photo](https://a.example/x.png)"), "<p>photo</p>");
    }

    #[test]
    fn a_word_that_names_a_record_becomes_a_link() {
        assert!(text("see `finding-x`.").contains("<code><a href=\"/findings/finding-x\""));
        assert!(text("wire `0x8a`").contains("<a href=\"/wires/0x8a\""));
        assert!(!text("the byte `0x8a`").contains("href"));
        let nested = text("[finding-x](https://a.example)");
        assert_eq!(nested.matches("<a ").count(), 1, "{nested}");
    }

    #[test]
    fn the_prose_of_a_json_record_has_code_and_links_but_no_other_marks() {
        let index = index();
        let plain = |text| Reader::new(&index, "").plain(text).as_str().to_owned();
        assert_eq!(
            plain("the new `varint` flag, *(v)[4](x) **<b>"),
            "the new <code>varint</code> flag, *(v)[4](x) **&lt;b&gt;"
        );
        assert!(plain("on wire `0x8a`").contains("<code><a href=\"/wires/0x8a\""));
        assert_eq!(
            plain("`a` and an open `one"),
            "<code>a</code> and an open `one"
        );
    }

    #[test]
    fn emphasis_leaves_names_alone() {
        assert_eq!(
            text("**bold _and_** `a*b*` snake_case_name 2 * 3 * 4"),
            "<p><strong>bold <em>and</em></strong> <code>a*b*</code> snake_case_name 2 * 3 * 4</p>"
        );
        assert_eq!(
            text("*one **two** three*"),
            "<p><em>one <strong>two</strong> three</em></p>"
        );
        assert_eq!(text(r"\*not\* `` a`b ``"), "<p>*not* <code>a`b</code></p>");
        assert_eq!(text("ñ_ó **á"), "<p>ñ_ó **á</p>");
    }

    #[test]
    fn lists_nest_and_keep_their_continuation_lines() {
        assert_eq!(
            text("- one\n  more\n  - inner\n- two\n\nafter"),
            "<ul><li>one\nmore <ul><li>inner </li></ul></li><li>two </li></ul><p>after</p>"
        );
        assert_eq!(
            text("3. three\n4. four"),
            "<ol start=\"3\"><li>three </li><li>four </li></ol>"
        );
        assert_eq!(text("- a\n\n  b"), "<ul><li><p>a</p><p>b</p></li></ul>");
    }

    #[test]
    fn a_table_keeps_bars_inside_its_cells() {
        assert_eq!(
            text("| a | b |\n| --- | ---: |\n| `x\\|y` | 2 |\ntext"),
            "<div class=\"table\"><table><thead><tr><th scope=\"col\" class=\"start\">a</th>\
             <th scope=\"col\" class=\"end\">b</th></tr></thead><tbody><tr>\
             <td class=\"start\"><code>x|y</code></td><td class=\"end\">2</td></tr></tbody>\
             </table></div><p>text</p>"
        );
    }

    #[test]
    fn headings_start_under_the_page_title() {
        assert_eq!(
            text("### A `b`\n\n#### C\n\n### A `b`"),
            "<h2 id=\"a-b\">A <code>b</code></h2><h3 id=\"c\">C</h3><h2 id=\"a-b-1\">A <code>b</code></h2>"
        );
    }

    #[test]
    fn a_section_ends_at_the_next_heading_of_its_level() {
        let text = "intro\n## One (today)\na\n### Deep\nb\n## Two\nc";
        let one = section(text, "One").unwrap();
        assert_eq!((one.heading, one.text), ("One (today)", "a\n### Deep\nb\n"));
        assert_eq!(&text[..one.start], "intro\n");
        assert_eq!(&text[one.end..], "## Two\nc");
        assert_eq!(section(text, "Two").unwrap().text, "c");
        assert_eq!(section(text, "Three"), None);
    }

    #[test]
    fn a_kept_picture_shows_in_a_note_with_caption_and_lazy_loading() {
        let root =
            std::env::temp_dir().join(format!("everfall-md-pictures-{}", std::process::id()));
        let folder = root.join(".azoth/history/run-a");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("pic.webp"), b"bytes").unwrap();
        std::fs::write(folder.join("pictures.jsonl"), "{\"file\":\"pic.webp\"}\n").unwrap();
        let pictures = Pictures::load(&root);
        let render = |markdown: &str| {
            Reader::new(&index(), "research/runs/r.md")
                .pictures(&pictures)
                .text(markdown)
                .as_str()
                .to_owned()
        };
        let shown = render("![the door opens](history:run-a/pic.webp)");
        assert!(
            shown.contains("<a href=\"/history/run-a/pic.webp\">"),
            "{shown}"
        );
        assert!(
            shown.contains("<img src=\"/history/run-a/pic.webp\""),
            "{shown}"
        );
        assert!(shown.contains("alt=\"the door opens\""), "{shown}");
        assert!(shown.contains("loading=\"lazy\""), "{shown}");
        assert!(
            shown.contains("<span class=\"caption\">the door opens</span>"),
            "{shown}"
        );

        let missing = render("![the door opens](history:run-a/other.webp)");
        assert!(missing.contains("the door opens"), "{missing}");
        assert!(
            missing.contains("picture not on this computer"),
            "{missing}"
        );
        assert!(!missing.contains("<img"), "{missing}");

        let absent = render("![the door opens](history:run-b/pic.webp)");
        assert!(absent.contains("picture not on this computer"), "{absent}");

        let other = render("![photo](https://a.example/x.png)");
        assert_eq!(other, "<p>photo</p>");
        let bad = render("![photo](history:../x.webp)");
        assert_eq!(bad, "<p>photo</p>");
        let _ = std::fs::remove_dir_all(&root);

        let no_folder = Pictures::load(&root.join("absent"));
        let gone = Reader::new(&index(), "research/runs/r.md")
            .pictures(&no_folder)
            .text("![the door opens](history:run-a/pic.webp)")
            .as_str()
            .to_owned();
        assert!(gone.contains("picture not on this computer"), "{gone}");
    }

    #[test]
    fn unfinished_marks_are_plain_text() {
        for markdown in [
            "`open", "[a](b", "[a", "**", "*", "~~x", "<", "\\", "|", "> ", "-", "1.",
        ] {
            let _ = text(markdown);
        }
        assert_eq!(text("a `open"), "<p>a `open</p>");
    }
}
