//! Kept pictures under `.azoth/history`, read only where `pictures.jsonl` lists them.
//! This and the item icons are the only files the site reads inside `.azoth/`.

use crate::http::{Keep, Response};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

/// The pictures each note lists in its `pictures.jsonl`, and where they live.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Pictures {
    folder: PathBuf,
    listed: BTreeMap<String, BTreeSet<String>>,
}

#[derive(Debug, Deserialize)]
struct Entry {
    file: String,
}

impl Pictures {
    /// Reads `.azoth/history` under `root`. A folder that is not there is empty, not an error.
    pub(crate) fn load(root: &Path) -> Self {
        let folder = root.join(".azoth/history");
        let mut listed = BTreeMap::new();
        let Ok(entries) = fs::read_dir(&folder) else {
            return Self { folder, listed };
        };
        for entry in entries.flatten() {
            let Ok(id) = entry.file_name().into_string() else {
                continue;
            };
            if !is_safe_id(&id) || !entry.path().is_dir() {
                continue;
            }
            let Ok(text) = fs::read_to_string(entry.path().join("pictures.jsonl")) else {
                continue;
            };
            let files: BTreeSet<String> = text
                .lines()
                .filter_map(|line| serde_json::from_str::<Entry>(line.trim()).ok())
                .map(|entry| entry.file)
                .filter(|file| is_safe_file(file))
                .collect();
            if !files.is_empty() {
                listed.insert(id, files);
            }
        }
        Self { folder, listed }
    }

    /// The path of a listed picture that is really there. Built from our own stored names,
    /// never from the request.
    pub(crate) fn path(&self, id: &str, file: &str) -> Option<PathBuf> {
        let (id, files) = self.listed.get_key_value(id)?;
        let file = files.get(file)?;
        let path = self.folder.join(id).join(file);
        path.is_file().then_some(path)
    }

    /// Whether the picture is on this computer: listed and present on disk.
    pub(crate) fn is_here(&self, id: &str, file: &str) -> bool {
        self.path(id, file).is_some()
    }

    /// The bytes of one listed picture, for `/history/<id>/<file>`.
    pub(crate) fn response(&self, id: &str, file: &str) -> Option<Response> {
        let bytes = fs::read(self.path(id, file)?).ok()?;
        Some(Response::owned_file("image/webp", Keep::Week, bytes))
    }
}

/// True for a plain note id: no separator and no `..`.
pub(crate) fn is_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id != "."
        && id != ".."
        && !id.contains("..")
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// True for a plain picture name: no separator, no `..`, and a `.webp` extension.
pub(crate) fn is_safe_file(file: &str) -> bool {
    !file.is_empty()
        && file.len() <= 160
        && !file.contains("..")
        && !file.starts_with('.')
        && Path::new(file)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("webp"))
        && file
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn scratch(name: &str) -> PathBuf {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "everfall-pictures-{}-{name}-{n}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch folder");
        dir
    }

    fn picture(root: &Path, id: &str, file: &str) -> PathBuf {
        let folder = root.join(".azoth/history").join(id);
        fs::create_dir_all(&folder).expect("folder");
        let path = folder.join(file);
        fs::write(&path, b"webp-bytes").expect("write");
        path
    }

    fn list(root: &Path, id: &str, files: &[&str]) {
        let folder = root.join(".azoth/history").join(id);
        fs::create_dir_all(&folder).expect("folder");
        let lines: Vec<String> = files
            .iter()
            .map(|file| format!("{{\"file\":\"{file}\"}}"))
            .collect();
        fs::write(folder.join("pictures.jsonl"), lines.join("\n")).expect("jsonl");
    }

    #[test]
    fn a_missing_folder_is_empty() {
        let root = scratch("missing");
        let pictures = Pictures::load(&root);
        assert_eq!(pictures.listed.len(), 0);
        assert!(!pictures.is_here("run-a", "a.webp"));
        assert!(pictures.response("run-a", "a.webp").is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn only_a_listed_safe_picture_is_served() {
        let root = scratch("served");
        let id = "run-a";
        picture(&root, id, "shown.webp");
        picture(&root, id, "unlisted.webp");
        fs::create_dir_all(root.join(".azoth/history/run-a")).expect("folder");
        list(&root, id, &["shown.webp", "../shown.webp", "allowed"]);
        let pictures = Pictures::load(&root);

        assert!(pictures.is_here(id, "shown.webp"));
        assert!(pictures.response(id, "shown.webp").is_some());
        assert!(!pictures.is_here(id, "unlisted.webp"));
        assert!(pictures.response(id, "unlisted.webp").is_none());
        for bad in [
            "",
            ".",
            "..",
            "a/b",
            "a\\b",
            "a..b",
            "other",
            "run-a/../run-b",
        ] {
            assert!(!pictures.is_here(bad, "shown.webp"), "{bad:?}");
            assert!(pictures.response(bad, "shown.webp").is_none(), "{bad:?}");
        }
        for bad in [
            "",
            "../shown.webp",
            "a/b.webp",
            "a\\b.webp",
            "shown.png",
            "..webp",
            ".webp",
        ] {
            assert!(!pictures.is_here(id, bad), "{bad:?}");
            assert!(pictures.response(id, bad).is_none(), "{bad:?}");
        }
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_listed_picture_missing_on_disk_is_not_served() {
        let root = scratch("gone");
        list(&root, "run-a", &["gone.webp"]);
        let pictures = Pictures::load(&root);
        assert!(!pictures.is_here("run-a", "gone.webp"));
        assert!(pictures.response("run-a", "gone.webp").is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn another_azoth_file_is_never_served() {
        let root = scratch("other");
        fs::create_dir_all(root.join(".azoth/logs")).expect("folder");
        fs::write(root.join(".azoth/logs/x.webp"), b"secret").expect("write");
        let pictures = Pictures::load(&root);
        assert!(pictures.response("logs", "x.webp").is_none());
        assert!(pictures.response("logs", "../logs/x.webp").is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn names_are_strict_and_plain() {
        for good in ["run-a", "0014", "finding_x", "run.2026"] {
            assert!(is_safe_id(good), "{good}");
        }
        for bad in ["", ".", "..", "../a", "a/b", "a\\b", "a b", "a:b", "a..b"] {
            assert!(!is_safe_id(bad), "{bad}");
        }
        for good in ["a.webp", "shot-before.webp", "001.webp", "a.WEBP"] {
            assert!(is_safe_file(good), "{good}");
        }
        for bad in [
            "",
            ".webp",
            "..webp",
            "a..webp",
            "../a.webp",
            "a/b.webp",
            "a\\b.webp",
            "a.png",
            "a.jpg",
            "a.webp ",
        ] {
            assert!(!is_safe_file(bad), "{bad}");
        }
    }
}
