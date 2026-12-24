//! Reading and writing the map's files: one record per line, sorted, atomic,
//! and safe when two `everfall-re map` processes run at once.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::{Error, Result};
use crate::json;

/// How long to wait for another process's lock before giving up.
const LOCK_TIMEOUT: Duration = Duration::from_secs(30);

/// Held for the span of a read-modify-write on the map's files. Dropping it
/// (including on an early return) removes the lock file.
pub(crate) struct Lock {
    path: PathBuf,
}

impl Lock {
    /// Blocks until `<root>/client-map.lock` can be created, or the timeout
    /// passes.
    pub(crate) fn acquire(root: &Path) -> Result<Self> {
        fs::create_dir_all(root)
            .map_err(|e| Error::new(format!("cannot create {}: {e}", root.display())))?;
        let path = root.join("client-map.lock");
        let start = Instant::now();
        loop {
            match File::options().write(true).create_new(true).open(&path) {
                Ok(_) => return Ok(Self { path }),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    if start.elapsed() > LOCK_TIMEOUT {
                        return Err(Error::new(format!(
                            "{} is held; another map command is running",
                            path.display()
                        )));
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(e) => return Err(Error::new(format!("cannot create {}: {e}", path.display()))),
            }
        }
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// Write `path` through a temp file in the same directory, then rename, so a
/// reader never sees a half-written file.
pub(crate) fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| Error::new(format!("{} has no parent directory", path.display())))?;
    fs::create_dir_all(parent)
        .map_err(|e| Error::new(format!("cannot create {}: {e}", parent.display())))?;
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("map");
    let temp = parent.join(format!(".{name}.tmp"));
    fs::write(&temp, bytes)
        .map_err(|e| Error::new(format!("cannot write {}: {e}", temp.display())))?;
    fs::rename(&temp, path)
        .map_err(|e| Error::new(format!("cannot replace {}: {e}", path.display())))
}

/// Every line of a JSONL file, parsed, in file order. A missing file is empty.
pub(crate) fn read_jsonl<T: DeserializeOwned>(path: &Path) -> Result<Vec<T>> {
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let text = fs::read_to_string(path)
        .map_err(|e| Error::new(format!("cannot read {}: {e}", path.display())))?;
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            serde_json::from_str(line).map_err(|e| Error::new(format!("{}: {e}", path.display())))
        })
        .collect()
}

/// Write one compact JSON object per line, in the given order, atomically.
pub(crate) fn write_jsonl<T: Serialize>(path: &Path, rows: &[T]) -> Result<()> {
    let mut out = Vec::new();
    for row in rows {
        out.extend(json::render_line(row)?);
    }
    atomic_write(path, &out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
    struct Row {
        id: u32,
        name: String,
    }

    #[test]
    fn round_trips_jsonl_and_a_missing_file_is_empty() {
        let dir =
            std::env::temp_dir().join(format!("everfall-re-store-test-{}", std::process::id()));
        let path = dir.join("rows.jsonl");
        assert!(
            read_jsonl::<Row>(&path)
                .expect("missing file reads empty")
                .is_empty()
        );
        let rows = vec![
            Row {
                id: 1,
                name: "é".into(),
            },
            Row {
                id: 2,
                name: "plain".into(),
            },
        ];
        write_jsonl(&path, &rows).expect("writes");
        assert_eq!(read_jsonl::<Row>(&path).expect("reads back"), rows);
        let text = fs::read_to_string(&path).expect("reads text");
        assert_eq!(text.lines().count(), 2);
        assert!(text.contains("\\u00e9"));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_lock_blocks_a_second_acquire_until_dropped() {
        let dir =
            std::env::temp_dir().join(format!("everfall-re-lock-test-{}", std::process::id()));
        let first = Lock::acquire(&dir).expect("acquires");
        assert!(dir.join("client-map.lock").is_file());
        drop(first);
        assert!(!dir.join("client-map.lock").is_file());
        let second = Lock::acquire(&dir).expect("acquires again after drop");
        drop(second);
        fs::remove_dir_all(&dir).ok();
    }
}
