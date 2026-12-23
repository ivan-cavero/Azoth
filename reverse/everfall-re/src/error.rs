//! The one error type: a message for the operator.

use std::fmt;

/// Why a command could not finish.
#[derive(Debug)]
pub(crate) struct Error(String);

/// The result of everything that can fail here.
pub(crate) type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Self {
        Self(format!("json: {error}"))
    }
}

/// Read a whole file, naming it when that fails.
pub(crate) fn read(path: &std::path::Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|e| Error(format!("cannot read {}: {e}", path.display())))
}

/// Write a whole file, creating its folder.
pub(crate) fn write(path: &std::path::Path, bytes: &[u8]) -> Result<()> {
    let fail = |e| Error(format!("cannot write {}: {e}", path.display()));
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(fail)?;
    }
    std::fs::write(path, bytes).map_err(fail)
}
