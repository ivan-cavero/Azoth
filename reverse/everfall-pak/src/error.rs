//! One error type for the command-line tool.

use std::fmt::{self, Display, Formatter};
use std::io;

/// An error from reading, decoding or writing PAK data.
#[derive(Debug)]
pub(crate) enum Error {
    /// A PAK, file or install asset was not found; callers may skip a selftest.
    NotFound(String),
    /// Input bytes or an argument are malformed or unsupported.
    Invalid(String),
    /// An operating-system I/O failure.
    Io(io::Error),
}

impl Error {
    /// Build a malformed-input error.
    pub(crate) fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }

    /// Build a missing-file error.
    pub(crate) fn not_found(message: impl Into<String>) -> Self {
        Self::NotFound(message.into())
    }
}

impl Display for Error {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(message) | Self::Invalid(message) => f.write_str(message),
            Self::Io(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::NotFound(_) | Self::Invalid(_) => None,
        }
    }
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        if error.kind() == io::ErrorKind::NotFound {
            Self::NotFound(error.to_string())
        } else {
            Self::Io(error)
        }
    }
}

/// The crate result type.
pub(crate) type Result<T> = std::result::Result<T, Error>;
