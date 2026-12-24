//! What git knows: which files are not ignored, and the history. It only reads.

use crate::{Failure, library::Stamp};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// One commit of the current branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Commit {
    pub(crate) hash: String,
    /// `2026-12-24`, in the author's own time zone.
    pub(crate) day: String,
    /// `08:17`
    pub(crate) time: String,
    pub(crate) author: String,
    pub(crate) subject: String,
    pub(crate) body: String,
}

impl Commit {
    /// The short hash that people quote.
    pub(crate) fn short(&self) -> &str {
        self.hash.get(..8).unwrap_or(&self.hash)
    }
}

/// What a commit did to one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Change {
    pub(crate) what: &'static str,
    pub(crate) path: String,
}

/// The repository's git data.
#[derive(Debug)]
pub(crate) struct Git {
    root: PathBuf,
    /// The files git rewrites when the index, the private ignore list or HEAD change.
    state_files: Vec<PathBuf>,
}

impl Git {
    pub(crate) fn open(root: PathBuf) -> Result<Self, Failure> {
        let mut arguments = vec!["rev-parse"];
        for name in ["index", "info/exclude", "logs/HEAD"] {
            arguments.extend(["--git-path", name]);
        }
        let paths = run(&root, &arguments)?;
        let state_files = paths.lines().map(|path| root.join(path)).collect();
        Ok(Self { root, state_files })
    }

    /// Changes when git could answer differently.
    pub(crate) fn state(&self) -> Vec<Option<Stamp>> {
        self.state_files
            .iter()
            .map(|path| Stamp::read(path))
            .collect()
    }

    /// Every file of the repository that git does not ignore, tracked or new.
    pub(crate) fn not_ignored(&self) -> Result<HashSet<String>, Failure> {
        let names = run(
            &self.root,
            &[
                "ls-files",
                "-z",
                "--cached",
                "--others",
                "--exclude-standard",
            ],
        )?;
        Ok(names
            .split('\0')
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect())
    }

    /// The history of the current branch, newest first.
    pub(crate) fn commits(&self) -> Result<Vec<Commit>, Failure> {
        let log = run(
            &self.root,
            &[
                "log",
                "--no-show-signature",
                "--date=format:%Y-%m-%d %H:%M",
                "--format=%x1e%H%x00%ad%x00%an%x00%s%x00%b",
            ],
        )?;
        Ok(log.split('\u{1e}').filter_map(parse_commit).collect())
    }

    /// The files one commit changed. The hash must come from `commits`.
    pub(crate) fn changes(&self, commit: &Commit) -> Result<Vec<Change>, Failure> {
        let list = run(
            &self.root,
            &[
                "show",
                "--no-show-signature",
                "--diff-merges=first-parent",
                "--no-renames",
                "--name-status",
                "--format=",
                "-z",
                &commit.hash,
            ],
        )?;
        let mut parts = list.split('\0').filter(|part| !part.is_empty());
        let mut changes = Vec::new();
        while let (Some(status), Some(path)) = (parts.next(), parts.next()) {
            let what = match status {
                "A" => "added",
                "D" => "deleted",
                _ => "changed",
            };
            changes.push(Change {
                what,
                path: path.to_owned(),
            });
        }
        Ok(changes)
    }
}

fn parse_commit(record: &str) -> Option<Commit> {
    let mut parts = record.splitn(5, '\0');
    let hash = parts.next()?.to_owned();
    let (day, time) = parts.next()?.split_once(' ')?;
    Some(Commit {
        hash,
        day: day.to_owned(),
        time: time.to_owned(),
        author: parts.next()?.to_owned(),
        subject: parts.next()?.to_owned(),
        body: parts.next()?.trim().to_owned(),
    })
}

fn run(root: &Path, arguments: &[&str]) -> Result<String, Failure> {
    let output = Command::new("git")
        .current_dir(root)
        // Without this, a read could rewrite the index under a person's own command.
        .env("GIT_OPTIONAL_LOCKS", "0")
        .args(arguments)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| Failure::new(format!("cannot run git: {error}")))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let message = String::from_utf8_lossy(&output.stderr);
        Err(Failure::new(format!(
            "git {} failed: {}",
            arguments.first().copied().unwrap_or_default(),
            message.lines().next().unwrap_or("no message")
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_commit_keeps_its_subject_and_body_apart() {
        let commit =
            parse_commit("0123456789ab\u{0}2026-12-24 08:17\u{0}Ann\u{0}feat: x\u{0}a\nb\n");
        assert_eq!(
            commit,
            Some(Commit {
                hash: "0123456789ab".to_owned(),
                day: "2026-12-24".to_owned(),
                time: "08:17".to_owned(),
                author: "Ann".to_owned(),
                subject: "feat: x".to_owned(),
                body: "a\nb".to_owned(),
            })
        );
        assert_eq!(parse_commit("\n"), None);
    }
}
