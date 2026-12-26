//! The repository files this site may open. A page asks for a file by its name in this
//! list; a URL is never turned into a path on the disk.

use crate::Failure;
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, Metadata},
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

/// A folder whose files with one extension are served.
struct Folder {
    path: &'static str,
    extension: &'static str,
    reach: Reach,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reach {
    ThisFolder,
    Subfolders,
}

const fn folder(path: &'static str, extension: &'static str, reach: Reach) -> Folder {
    Folder {
        path,
        extension,
        reach,
    }
}

const FOLDERS: [Folder; 12] = [
    folder(
        "research/atlas/ontology/concepts",
        "json",
        Reach::ThisFolder,
    ),
    folder("research/progress/systems", "json", Reach::ThisFolder),
    folder("research/findings", "md", Reach::ThisFolder),
    folder("research/runs", "md", Reach::ThisFolder),
    folder("research/pending", "md", Reach::ThisFolder),
    folder("research", "md", Reach::ThisFolder),
    folder("research/docs", "md", Reach::Subfolders),
    folder("research/atlas", "md", Reach::Subfolders),
    folder("research/generated", "md", Reach::ThisFolder),
    folder("docs", "md", Reach::Subfolders),
    folder("reverse", "md", Reach::ThisFolder),
    folder("services/docs", "md", Reach::ThisFolder),
];

pub(crate) const COMPONENTS: &str = "research/progress/components.json";
pub(crate) const HISTORY: &str = "research/progress/history.jsonl";
pub(crate) const SERVER_HISTORY: &str = "research/progress/server-history.jsonl";
pub(crate) const INVENTORY: &str = "research/functions/inventory.json";
pub(crate) const FUNCTIONS: &str = "research/atlas/client-functions.json";
pub(crate) const TYPES: &str = "research/atlas/az-type-registry.json";
pub(crate) const WIRES: &str = "research/derived/message-names.json";
pub(crate) const STATUS: &str = "STATUS.md";
pub(crate) const UNNAMED: &str = "research/UNNAMED.md";

const FILES: [&str; 21] = [
    COMPONENTS,
    HISTORY,
    SERVER_HISTORY,
    INVENTORY,
    FUNCTIONS,
    TYPES,
    WIRES,
    STATUS,
    "README.md",
    "AGENTS.md",
    "CONTRIBUTING.md",
    "DESIGN.md",
    "platform/README.md",
    "platform/client-manager/README.md",
    "platform/intranet/README.md",
    "reverse/everfall-probe/README.md",
    "reverse/tools/README.md",
    "server/README.md",
    "server/crates/everfall-gateway/README.md",
    "services/README.md",
    "services/launcher/README.md",
];

/// True for what must never leave the disk, whatever the lists above say one day.
pub(crate) fn is_private(path: &str) -> bool {
    path.split('/')
        .any(|part| part == ".azoth" || part.starts_with(".env"))
        || path.starts_with("research/sessions/")
        || path == "research/atlas/observed-endpoints.json"
}

/// Tells one version of a file from another without reading it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stamp {
    bytes: u64,
    modified: Option<SystemTime>,
}

impl Stamp {
    fn of(metadata: &Metadata) -> Self {
        Self {
            bytes: metadata.len(),
            modified: metadata.modified().ok(),
        }
    }

    pub(crate) fn read(path: &Path) -> Option<Self> {
        fs::metadata(path).ok().map(|found| Self::of(&found))
    }
}

/// One file, as it was when it last changed.
#[derive(Debug)]
pub(crate) struct SourceFile {
    pub(crate) path: String,
    /// The text with Unix line ends.
    pub(crate) text: String,
}

impl SourceFile {
    pub(crate) fn is_markdown(&self) -> bool {
        extension(&self.path) == Some("md")
    }
}

fn extension(path: &str) -> Option<&str> {
    path.rsplit_once('.').map(|(_, extension)| extension)
}

/// What the lists above match on the disk right now, ignored files included.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Listing {
    files: BTreeMap<String, Stamp>,
    /// The `.gitignore` files met on the way.
    ignore_rules: Vec<(PathBuf, Stamp)>,
}

impl Listing {
    /// True when git could now answer differently about which files are ignored.
    pub(crate) fn needs_git(&self, before: &Self) -> bool {
        self.ignore_rules != before.ignore_rules || !self.files.keys().eq(before.files.keys())
    }
}

/// The files of the repository that the site shows.
#[derive(Debug)]
pub(crate) struct Library {
    root: PathBuf,
    files: BTreeMap<String, (Stamp, Arc<SourceFile>)>,
}

impl Library {
    pub(crate) fn new(root: PathBuf) -> Self {
        Self {
            root,
            files: BTreeMap::new(),
        }
    }

    pub(crate) fn list(&self) -> Result<Listing, Failure> {
        let mut listing = Listing::default();
        self.note_ignore_rules("", &mut listing);
        for folder in &FOLDERS {
            self.walk(folder.path, folder, &mut listing)?;
        }
        for path in FILES {
            if let Some(stamp) = Stamp::read(&self.root.join(path)) {
                listing.files.insert(path.to_owned(), stamp);
            }
        }
        listing.files.retain(|path, _| !is_private(path));
        Ok(listing)
    }

    fn walk(&self, path: &str, folder: &Folder, listing: &mut Listing) -> Result<(), Failure> {
        let cannot_list = |error| Failure::new(format!("cannot list {path}: {error}"));
        self.note_ignore_rules(path, listing);
        let items = match fs::read_dir(self.root.join(path)) {
            // Folders come and go with the project.
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
            items => items.map_err(cannot_list)?,
        };
        for item in items {
            let item = item.map_err(cannot_list)?;
            let Ok(name) = item.file_name().into_string() else {
                continue;
            };
            // This does not follow a link, so a link out of the repository is neither.
            let metadata = item.metadata().map_err(cannot_list)?;
            let child = format!("{path}/{name}");
            if metadata.is_dir() && folder.reach == Reach::Subfolders {
                self.walk(&child, folder, listing)?;
            } else if metadata.is_file() && extension(&name) == Some(folder.extension) {
                listing.files.insert(child, Stamp::of(&metadata));
            }
        }
        Ok(())
    }

    fn note_ignore_rules(&self, folder: &str, listing: &mut Listing) {
        let path = self.root.join(folder).join(".gitignore");
        if let Some(stamp) = Stamp::read(&path) {
            listing.ignore_rules.push((path, stamp));
        }
    }

    /// Reads what changed, and drops what is gone or ignored by git.
    /// Returns true when a page could now look different.
    pub(crate) fn update(&mut self, listing: &Listing, not_ignored: &HashSet<String>) -> bool {
        let before = self.files.len();
        self.files
            .retain(|path, _| listing.files.contains_key(path) && not_ignored.contains(path));
        let mut changed = self.files.len() != before;
        for (path, stamp) in &listing.files {
            let is_current = self.files.get(path).is_some_and(|(seen, _)| seen == stamp);
            if is_current || !not_ignored.contains(path) {
                continue;
            }
            // A file that an editor is saving can be locked. The next request tries again.
            let Ok(bytes) = fs::read(self.root.join(path)) else {
                continue;
            };
            let file = SourceFile {
                path: path.clone(),
                text: String::from_utf8_lossy(&bytes).replace("\r\n", "\n"),
            };
            self.files.insert(path.clone(), (*stamp, Arc::new(file)));
            changed = true;
        }
        changed
    }

    pub(crate) fn text(&self, path: &str) -> Option<&str> {
        self.files.get(path).map(|(_, file)| file.text.as_str())
    }

    pub(crate) fn files(&self) -> impl Iterator<Item = &Arc<SourceFile>> {
        self.files.values().map(|(_, file)| file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_files_are_recognised_wherever_they_are() {
        for path in [
            ".env",
            ".env.local",
            "services/.env",
            ".azoth/logs/world.log",
            "research/sessions/live/REPORT.md",
            "research/atlas/observed-endpoints.json",
        ] {
            assert!(is_private(path), "{path} must be private");
        }
        assert!(!is_private("research/docs/SESSIONS.md"));
    }

    #[test]
    fn no_list_names_a_private_place() {
        for path in FILES {
            assert!(!is_private(path), "{path} is on the list");
        }
        for folder in &FOLDERS {
            assert!(!is_private(&format!("{}/x.md", folder.path)));
            assert!(folder.path != "research" || folder.reach == Reach::ThisFolder);
        }
    }
}
