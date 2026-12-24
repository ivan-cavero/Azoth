//! The command line: words, `--name value` options and the flags below.

use crate::error::{Error, Result};

const FLAGS: [&str; 1] = ["recompile"];

#[derive(Debug, Default)]
pub(crate) struct Args {
    words: Vec<String>,
    options: Vec<(String, String)>,
    flags: Vec<String>,
}

impl Args {
    pub(crate) fn parse(input: impl IntoIterator<Item = String>) -> Result<Self> {
        let mut args = Self::default();
        let mut input = input.into_iter();
        while let Some(word) = input.next() {
            if word == "-h" || word == "--help" {
                args.words.insert(0, "help".to_owned());
            } else if let Some(name) = word.strip_prefix("--") {
                if FLAGS.contains(&name) {
                    args.flags.push(name.to_owned());
                } else {
                    let value = input
                        .next()
                        .ok_or_else(|| Error::new(format!("--{name} needs a value")))?;
                    args.options.push((name.to_owned(), value));
                }
            } else {
                args.words.push(word);
            }
        }
        Ok(args)
    }

    /// Takes the next word.
    pub(crate) fn word(&mut self) -> Option<String> {
        (!self.words.is_empty()).then(|| self.words.remove(0))
    }

    /// Takes every option that `pick` accepts, in order.
    pub(crate) fn matching<T>(&mut self, pick: impl Fn(&str, String) -> Option<T>) -> Vec<T> {
        let mut taken = Vec::new();
        self.options.retain(|(name, value)| {
            let picked = pick(name, value.clone());
            let keep = picked.is_none();
            taken.extend(picked);
            keep
        });
        taken
    }

    /// Takes an option that may appear once.
    pub(crate) fn option(&mut self, wanted: &str) -> Result<Option<String>> {
        let mut values = self.matching(|name, value| (name == wanted).then_some(value));
        if values.len() > 1 {
            return Err(Error::new(format!("--{wanted} was given twice")));
        }
        Ok(values.pop())
    }

    pub(crate) fn number(&mut self, name: &str, default: u64) -> Result<u64> {
        self.option(name)?.map_or(Ok(default), |text| {
            text.parse()
                .map_err(|_| Error::new(format!("--{name} needs a number, not {text}")))
        })
    }

    pub(crate) fn flag(&mut self, wanted: &str) -> bool {
        let before = self.flags.len();
        self.flags.retain(|name| name != wanted);
        self.flags.len() < before
    }

    /// Whatever nobody took is a mistake in the command.
    pub(crate) fn finish(&self) -> Result<()> {
        let options = self.options.iter().map(|(name, _)| name);
        let left: Vec<String> = options
            .chain(&self.flags)
            .map(|name| format!("--{name}"))
            .chain(self.words.iter().cloned())
            .collect();
        if left.is_empty() {
            Ok(())
        } else {
            Err(Error::new(format!("not understood: {}", left.join(" "))))
        }
    }
}

#[cfg(test)]
#[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
mod tests {
    use super::*;

    fn args(line: &str) -> Result<Args> {
        Args::parse(line.split(' ').map(str::to_owned))
    }

    #[test]
    fn takes_words_options_and_flags() -> Result<()> {
        let mut found = args("decompile --target 1 --recompile --target 2 --timeout 5")?;
        assert_eq!(found.word().as_deref(), Some("decompile"));
        assert_eq!(found.number("timeout", 9)?, 5);
        assert_eq!(found.number("batch", 9)?, 9);
        assert!(found.flag("recompile"));
        assert!(found.finish().is_err());
        assert!(found.option("target").is_err());
        found.finish()
    }

    #[test]
    fn refuses_a_missing_value_and_a_bad_number() -> Result<()> {
        assert!(args("decompile --target").is_err());
        assert!(args("corpus --limit x")?.number("limit", 0).is_err());
        Ok(())
    }
}
