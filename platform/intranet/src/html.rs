//! Markup that cannot forget to escape. Every value put into an `html!` template is
//! escaped; only another piece of `Html` goes in as it is.

use std::fmt::{self, Display, Formatter};

/// A finished piece of markup.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Html(String);

impl Html {
    /// Takes markup as it is. For the `html!` macro and the drawings inside the program;
    /// text from a file goes through a template.
    pub(crate) fn trusted(markup: String) -> Self {
        Self(markup)
    }

    pub(crate) fn push(&mut self, piece: &Self) {
        self.0.push_str(&piece.0);
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl FromIterator<Self> for Html {
    fn from_iter<I: IntoIterator<Item = Self>>(pieces: I) -> Self {
        let mut all = Self::default();
        for piece in pieces {
            all.push(&piece);
        }
        all
    }
}

/// A value that a template can show.
pub(crate) trait Show {
    fn show(&self, out: &mut Formatter<'_>) -> fmt::Result;
}

impl Show for str {
    fn show(&self, out: &mut Formatter<'_>) -> fmt::Result {
        let mut rest = self;
        while let Some(at) = rest.find(['&', '<', '>', '"', '\'']) {
            out.write_str(&rest[..at])?;
            out.write_str(match rest.as_bytes()[at] {
                b'&' => "&amp;",
                b'<' => "&lt;",
                b'>' => "&gt;",
                b'"' => "&quot;",
                _ => "&#39;",
            })?;
            rest = &rest[at + 1..];
        }
        out.write_str(rest)
    }
}

impl Show for String {
    fn show(&self, out: &mut Formatter<'_>) -> fmt::Result {
        self.as_str().show(out)
    }
}

impl Show for Html {
    fn show(&self, out: &mut Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

impl Show for bool {
    fn show(&self, out: &mut Formatter<'_>) -> fmt::Result {
        write!(out, "{self}")
    }
}

impl Show for usize {
    fn show(&self, out: &mut Formatter<'_>) -> fmt::Result {
        write!(out, "{self}")
    }
}

impl Show for u64 {
    fn show(&self, out: &mut Formatter<'_>) -> fmt::Result {
        write!(out, "{self}")
    }
}

impl Show for i64 {
    fn show(&self, out: &mut Formatter<'_>) -> fmt::Result {
        write!(out, "{self}")
    }
}

impl<T: Show + ?Sized> Show for &T {
    fn show(&self, out: &mut Formatter<'_>) -> fmt::Result {
        (**self).show(out)
    }
}

/// Lets `format!` show a value through `Show`.
#[derive(Debug)]
pub(crate) struct Shown<'a, T: ?Sized>(pub(crate) &'a T);

impl<T: Show + ?Sized> Display for Shown<'_, T> {
    fn fmt(&self, out: &mut Formatter<'_>) -> fmt::Result {
        self.0.show(out)
    }
}

/// Stops the build when a template names a value inside the braces: `format!` would
/// put it in without escaping it.
pub(crate) const fn only_empty_braces(template: &str) {
    let bytes = template.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'{' {
            assert!(
                at + 1 < bytes.len() && (bytes[at + 1] == b'}' || bytes[at + 1] == b'{'),
                "an html! template takes only empty braces: a named value would not be escaped"
            );
            at += 1;
        }
        at += 1;
    }
}

/// Fills a template with escaped values: `html!("<b>{}</b>", title)`.
macro_rules! html {
    ($template:literal $(, $value:expr)* $(,)?) => {{
        const { $crate::html::only_empty_braces($template) };
        $crate::html::Html::trusted(format!($template $(, $crate::html::Shown(&$value))*))
    }};
}
pub(crate) use html;

/// 335546 as 335,546.
pub(crate) fn thousands(number: usize) -> String {
    let digits = number.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (at, digit) in digits.char_indices() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// "1 finding", "2 findings".
pub(crate) fn counted(number: usize, one: &str, many: &str) -> String {
    format!(
        "{} {}",
        thousands(number),
        if number == 1 { one } else { many }
    )
}

/// Writes text as one part of a URL.
pub(crate) fn url_part(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push('%');
            for half in [byte >> 4, byte & 15] {
                out.push(char::from(b"0123456789ABCDEF"[usize::from(half)]));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_template_escapes_text_and_keeps_markup() {
        let bold = html!("<b>{}</b>", "a < b & \"c\"");
        assert_eq!(bold.as_str(), "<b>a &lt; b &amp; &quot;c&quot;</b>");
        assert_eq!(
            html!("<p title='{}'>{}</p>", "it's <i>", bold).as_str(),
            "<p title='it&#39;s &lt;i&gt;'><b>a &lt; b &amp; &quot;c&quot;</b></p>"
        );
    }

    #[test]
    fn numbers_get_thousands_separators() {
        assert_eq!(thousands(7), "7");
        assert_eq!(thousands(1000), "1,000");
        assert_eq!(thousands(335_546), "335,546");
        assert_eq!(counted(1, "run", "runs"), "1 run");
        assert_eq!(counted(35, "run", "runs"), "35 runs");
    }

    #[test]
    fn a_url_part_never_carries_a_separator() {
        assert_eq!(url_part("a/b c?.md"), "a%2Fb%20c%3F.md");
        assert_eq!(url_part("ñ"), "%C3%B1");
    }
}
