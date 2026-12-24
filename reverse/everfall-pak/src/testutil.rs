//! Temporary directories for synthetic unit tests.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

/// A temporary directory removed when dropped.
#[derive(Debug)]
pub(crate) struct TempDir {
    path: PathBuf,
}

impl TempDir {
    /// Create a fresh temporary directory under the system temp folder.
    pub(crate) fn new(label: &str) -> Self {
        let index = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "everfall-pak-test-{}-{label}-{index}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).expect("create temporary test directory");
        Self { path }
    }

    /// Directory path.
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}
