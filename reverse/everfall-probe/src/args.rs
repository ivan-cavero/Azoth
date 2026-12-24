//! The command line: words, `--name value` options and the flags each command accepts.

use crate::error::{Error, Result};

#[derive(Debug, Default)]
pub(crate) struct Args {
    words: Vec<String>,
    options: Vec<(String, String)>,
    flags: Vec<String>,
}

impl Args {
    pub(crate) fn parse(input: impl IntoIterator<Item = String>, flags: &[&str]) -> Result<Self> {
        let mut args = Self::default();
        let mut input = input.into_iter();
        while let Some(word) = input.next() {
            if word == "-h" || word == "--help" {
                args.words.insert(0, "help".to_owned());
            } else if let Some(name) = word.strip_prefix("--") {
                if flags.contains(&name) {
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

    /// Takes every remaining positional word, in order.
    pub(crate) fn rest_words(&mut self) -> Vec<String> {
        std::mem::take(&mut self.words)
    }

    /// Takes an option that may appear once.
    pub(crate) fn option(&mut self, wanted: &str) -> Result<Option<String>> {
        let mut values = Vec::new();
        self.options.retain(|(name, value)| {
            let picked = name == wanted;
            if picked {
                values.push(value.clone());
            }
            !picked
        });
        if values.len() > 1 {
            return Err(Error::new(format!("--{wanted} was given twice")));
        }
        Ok(values.pop())
    }

    /// Takes a positive-or-zero integer option.
    pub(crate) fn number(&mut self, name: &str, default: u64) -> Result<u64> {
        self.option(name)?.map_or(Ok(default), |text| {
            text.parse()
                .map_err(|_| Error::new(format!("--{name} needs a number, not {text}")))
        })
    }

    /// Takes a floating-point option.
    pub(crate) fn float(&mut self, name: &str, default: f64) -> Result<f64> {
        self.option(name)?.map_or(Ok(default), |text| {
            text.parse()
                .map_err(|_| Error::new(format!("--{name} needs a number, not {text}")))
        })
    }

    /// Takes a boolean flag.
    pub(crate) fn flag(&mut self, wanted: &str) -> bool {
        let before = self.flags.len();
        self.flags.retain(|name| name != wanted);
        self.flags.len() < before
    }

    /// Whatever nobody took is a mistake in the command.
    pub(crate) fn finish(&self) -> Result<()> {
        let options = self.options.iter().map(|(name, _)| format!("--{name}"));
        let flags = self.flags.iter().map(|name| format!("--{name}"));
        let left: Vec<String> = options
            .chain(flags)
            .chain(self.words.iter().cloned())
            .collect();
        if left.is_empty() {
            Ok(())
        } else {
            Err(Error::new(format!("not understood: {}", left.join(" "))))
        }
    }
}

/// Parse a virtual address written in hexadecimal, with or without `0x`.
pub(crate) fn parse_hex_va(text: &str) -> Result<u64> {
    let digits = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .unwrap_or(text);
    u64::from_str_radix(digits, 16)
        .map_err(|_| Error::new(format!("not a hexadecimal address: {text}")))
}

/// Parse a PID option.
pub(crate) fn parse_pid(text: &str) -> Result<u32> {
    text.parse()
        .map_err(|_| Error::new(format!("--pid needs a number, not {text}")))
}

#[cfg(test)]
#[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
mod tests {
    use super::*;

    fn args(line: &str) -> Result<Args> {
        Args::parse(line.split(' ').map(str::to_owned), &["dry-run"])
    }

    #[test]
    fn takes_words_options_and_flags() -> Result<()> {
        let mut found = args("call-rate 0x145ee3b90 --dry-run --seconds 5 --pid 12")?;
        assert_eq!(found.word().as_deref(), Some("call-rate"));
        assert_eq!(found.rest_words(), ["0x145ee3b90"]);
        assert_eq!(found.float("seconds", 10.0)?, 5.0);
        assert_eq!(found.option("pid")?.as_deref(), Some("12"));
        assert!(found.flag("dry-run"));
        found.finish()
    }

    #[test]
    fn refuses_a_missing_value_a_bad_number_and_leftovers() -> Result<()> {
        assert!(args("unmarshal --timeout").is_err());
        assert!(args("unmarshal --timeout x")?.number("timeout", 1).is_err());
        let mut left = args("unmarshal --pid 2 extra")?;
        assert_eq!(left.number("pid", 0)?, 2);
        assert!(left.finish().is_err());
        assert!(parse_hex_va("not-a-number").is_err());
        Ok(())
    }

    #[test]
    fn parses_hex_addresses_with_or_without_prefix() -> Result<()> {
        assert_eq!(parse_hex_va("0x145ee3b90")?, 0x0001_45ee_3b90);
        assert_eq!(parse_hex_va("145EE3B90")?, 0x0001_45ee_3b90);
        assert!(parse_hex_va("").is_err());
        Ok(())
    }
}
