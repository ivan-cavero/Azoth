//! Where the checkout, the game and the private client are. Same order as
//! `lab/paths.py` and `reverse/tools/common.py`. Nothing here writes.

use std::env;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::error::{Error, Result};

const POINTER: &str = ".azoth/private-install.json";

/// The checkout that holds the current directory.
pub(crate) fn repository() -> Result<PathBuf> {
    let here = env::current_dir().map_err(|e| Error::new(format!("no current directory: {e}")))?;
    here.ancestors()
        .find(|dir| dir.join("research/atlas/builds.json").is_file())
        .map(Path::to_path_buf)
        .ok_or_else(|| Error::new("run this inside the Everfall checkout"))
}

fn json_field(file: &Path, key: &str) -> Option<String> {
    let value: Value = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
    let text = value.get(key)?.as_str()?;
    (!text.trim().is_empty()).then(|| text.to_owned())
}

fn private_root(repository: &Path) -> Option<PathBuf> {
    let text = env::var("AZOTH_PRIVATE_ROOT")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| json_field(&repository.join(POINTER), "root"))?;
    // `join` keeps an absolute path as it is.
    Some(repository.join(text))
}

/// The game executable, the one `default_paths()["exe"]` names.
pub(crate) fn game_executable() -> Result<PathBuf> {
    let repository = repository()?;
    let exe = |install: &Path| install.join("Bin64").join("NewWorld.exe");
    let configured = env::var("AZOTH_GAME_INSTALL")
        .ok()
        .filter(|v| !v.is_empty())
        .or_else(|| json_field(&repository.join(POINTER), "source"));
    if let Some(install) = configured {
        return Ok(exe(Path::new(&install)));
    }
    let copied_from = private_root(&repository)
        .and_then(|root| json_field(&root.join("state/client-source.json"), "install"))
        .map(PathBuf::from)
        .filter(|install| exe(install).is_file());
    let install = copied_from.unwrap_or_else(|| {
        let programs =
            env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".to_owned());
        Path::new(&programs).join("Steam/steamapps/common/New World")
    });
    Ok(exe(&install))
}

/// The per-build type table, copied from the install by the launcher.
pub(crate) fn type_index() -> Result<PathBuf> {
    private_root(&repository()?)
        .map(|root| root.join("runtime/typeindex.json"))
        .ok_or_else(|| {
            Error::new(
                "the private client's location is not set: write {\"root\": \"<folder>\", \
                 \"source\": \"<Steam New World folder>\"} to .azoth/private-install.json, \
                 set AZOTH_PRIVATE_ROOT, or pass --typeindex",
            )
        })
}
