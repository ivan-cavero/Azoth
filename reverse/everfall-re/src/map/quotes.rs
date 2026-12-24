//! Whether a claimed quote really appears in the executable, so a cheap
//! model cannot invent evidence. A '.text' address is decompiled with zword
//! and compared ignoring whitespace; a '.rdata' or '.data' address is read
//! directly and compared as the string stored there.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::bytes::latin1;
use crate::error::{Error, Result};
use crate::pe::Pe;

/// How long a single decompile may run before zword gives up. Matches the
/// budget the decompile skill uses for a cold function.
const BUDGET_MS: &str = "600000";

/// Longest run of bytes read when matching a '.rdata'/'.data' string.
const STRING_READ_LIMIT: usize = 512;

/// Where zword is run from and where it keeps its analysis. The shared sweep
/// store (.azoth/zword-store) runs a background sweep at low priority during
/// this project's sessions; map put uses its own store (.azoth/zword-map) so
/// a quote check never waits on, or disturbs, that sweep.
#[derive(Debug, Clone)]
pub(crate) struct Zword {
    pub(crate) exe: PathBuf,
    pub(crate) store: PathBuf,
}

impl Zword {
    pub(crate) fn new(repo: &Path) -> Self {
        Self {
            exe: repo.join(".azoth/tools/zword/v0.2.4/zword.exe"),
            store: repo.join(".azoth/zword-map"),
        }
    }

    /// The pseudocode zword prints for the function containing `va`.
    fn decompile(&self, target: &Path, va: u64) -> Result<String> {
        let output = Command::new(&self.exe)
            .arg("decompile")
            .arg(target)
            .arg(format!("{va:#x}"))
            .args(["--text", "--budget-ms", BUDGET_MS, "--store"])
            .arg(&self.store)
            .output()
            .map_err(|e| Error::new(format!("cannot run {}: {e}", self.exe.display())))?;
        if !output.status.success() {
            return Err(Error::new(format!(
                "zword decompile {va:#x} failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }
}

/// Strips every Unicode whitespace character, so formatting differences
/// between a hand-typed quote and zword's pseudocode never cause a mismatch.
fn strip_whitespace(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

/// The loaded section `va` falls in, when it is `.text`, `.rdata` or
/// `.data`.
pub(crate) fn known_section(pe: &Pe, va: u64) -> Option<&'static str> {
    pe.sections
        .iter()
        .find(|s| s.contains_va(va))
        .map(|s| s.name.as_str())
        .and_then(|name| match name {
            ".text" => Some(".text"),
            ".rdata" => Some(".rdata"),
            ".data" => Some(".data"),
            _ => None,
        })
}

/// Whether `quote` really appears at `va`: in the pseudocode zword
/// decompiles there for `.text`, or as the exact NUL-terminated string
/// zword's section would show for `.rdata`/`.data`.
pub(crate) fn verify(pe: &Pe, target: &Path, va: u64, quote: &str, zword: &Zword) -> Result<bool> {
    match known_section(pe, va) {
        Some(".text") => {
            let pseudocode = zword.decompile(target, va)?;
            Ok(strip_whitespace(&pseudocode).contains(&strip_whitespace(quote)))
        }
        Some(".rdata" | ".data") => {
            let raw = pe.read_va(va, STRING_READ_LIMIT);
            let text = latin1(raw.split(|&b| b == 0).next().unwrap_or_default());
            Ok(text.trim() == quote.trim())
        }
        _ => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pe::synthetic::{BASE, pe};

    #[test]
    fn known_section_names_only_text_rdata_and_data() {
        let pe = pe(&[
            (".text", 0x1000, vec![0; 0x10]),
            (".rdata", 0x2000, b"hello\0".to_vec()),
            (".pdata", 0x3000, vec![0; 0x10]),
        ]);
        assert_eq!(known_section(&pe, BASE + 0x1000), Some(".text"));
        assert_eq!(known_section(&pe, BASE + 0x2000), Some(".rdata"));
        assert_eq!(known_section(&pe, BASE + 0x3000), None);
        assert_eq!(known_section(&pe, BASE), None);
    }

    #[test]
    fn a_rdata_quote_must_match_the_stored_string_exactly() {
        let pe = pe(&[(".rdata", 0x1000, b"CombatComponent\0junk".to_vec())]);
        let zword = Zword {
            exe: "unused".into(),
            store: "unused".into(),
        };
        assert!(
            verify(
                &pe,
                Path::new("unused"),
                BASE + 0x1000,
                "CombatComponent",
                &zword
            )
            .expect("reads")
        );
        assert!(
            !verify(&pe, Path::new("unused"), BASE + 0x1000, "WrongName", &zword).expect("reads")
        );
    }

    #[test]
    fn strip_whitespace_ignores_layout_differences() {
        assert_eq!(strip_whitespace("a  b\tc\n"), "abc");
    }
}
