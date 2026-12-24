//! Command-line words: flags with a value, switches and the rest.

use std::path::PathBuf;

use crate::error::{Error, Result};

#[derive(Debug, Default)]
pub(crate) struct Args {
    words: Vec<String>,
    values: Vec<(&'static str, String)>,
    switches: Vec<&'static str>,
}

impl Args {
    /// `flags` take a value, `switches` do not. Anything else starting with `--`
    /// is refused, so a typing mistake never writes a file.
    pub(crate) fn parse(
        given: impl IntoIterator<Item = String>,
        flags: &[&'static str],
        switches: &[&'static str],
    ) -> Result<Self> {
        let mut args = Self::default();
        let mut given = given.into_iter();
        while let Some(word) = given.next() {
            if let Some(flag) = flags.iter().find(|f| **f == word) {
                let value = given
                    .next()
                    .ok_or_else(|| Error::new(format!("{flag} needs a value")))?;
                args.values.push((flag, value));
            } else if let Some(switch) = switches.iter().find(|s| **s == word) {
                args.switches.push(switch);
            } else if word.starts_with("--") {
                return Err(Error::new(format!("unknown option {word}")));
            } else {
                args.words.push(word);
            }
        }
        Ok(args)
    }

    pub(crate) fn words(&self) -> &[String] {
        &self.words
    }

    pub(crate) fn value(&self, flag: &str) -> Option<&str> {
        self.values
            .iter()
            .rev()
            .find(|(name, _)| *name == flag)
            .map(|(_, value)| value.as_str())
    }

    /// Every value given for a repeatable flag, in command-line order.
    pub(crate) fn all_values(&self, flag: &str) -> Vec<&str> {
        self.values
            .iter()
            .filter(|(name, _)| *name == flag)
            .map(|(_, value)| value.as_str())
            .collect()
    }

    pub(crate) fn path(&self, flag: &str) -> Option<PathBuf> {
        self.value(flag).map(PathBuf::from)
    }

    pub(crate) fn has(&self, switch: &str) -> bool {
        self.switches.contains(&switch)
    }
}

/// `0x1a59` or `6745`.
pub(crate) fn number(text: &str) -> Result<u64> {
    let parsed = match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        Some(hex) => u64::from_str_radix(hex, 16),
        None => text.parse(),
    };
    parsed.map_err(|_| Error::new(format!("not a number: {text}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_words_and_refuses_unknown_options() {
        let words = |list: &[&str]| list.iter().map(ToString::to_string).collect::<Vec<_>>();
        let args = Args::parse(
            words(&["a", "--out", "x", "--check"]),
            &["--out"],
            &["--check"],
        )
        .expect("parses");
        assert_eq!(args.words(), ["a"]);
        assert_eq!(args.value("--out"), Some("x"));
        assert!(args.has("--check"));
        assert!(Args::parse(words(&["--chek"]), &[], &["--check"]).is_err());
        assert!(Args::parse(words(&["--out"]), &["--out"], &[]).is_err());
        assert_eq!(number("0x10").expect("hex"), 16);
        assert!(number("ten").is_err());
    }
}
