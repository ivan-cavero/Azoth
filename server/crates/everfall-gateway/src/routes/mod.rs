//! Route handlers. Each module owns one concern; app.rs only dispatches.

use std::fs;
use std::path::Path;

pub(crate) mod channel;
pub(crate) mod characters;
pub(crate) mod cms;
pub(crate) mod credentials;
pub(crate) mod entitlements;
pub(crate) mod entry;
pub(crate) mod getlogininfo;
pub(crate) mod health;
pub(crate) mod images;
pub(crate) mod omni;
pub(crate) mod privacy;
pub(crate) mod queue;
pub(crate) mod s3;
pub(crate) mod worlds_list;

/// Serve `<discovery_dir>/<name>` verbatim when it exists.
pub(crate) fn override_bytes(discovery_dir: &Path, name: &str) -> Option<Vec<u8>> {
    let path = discovery_dir.join(name);
    if !path.is_file() {
        return None;
    }
    fs::read(path).ok()
}
