//! Repository root and the official game's local paths.

use std::env;
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::error::{Error, Result};
use crate::json::read_json;

/// Paths the watcher reads copies or lists; all official, none touches game memory.
#[derive(Debug, Clone)]
pub(crate) struct Paths {
    pub game_log: PathBuf,
    pub ags_roaming: PathBuf,
    pub eac_roaming: PathBuf,
    pub install: PathBuf,
    pub steam_logs: PathBuf,
    pub exe: PathBuf,
    pub launcher: PathBuf,
}

fn ancestor_with_repo(start: &Path) -> Option<PathBuf> {
    for dir in start.ancestors() {
        if dir.join("research").is_dir() && dir.join("reverse").is_dir() {
            return Some(dir.to_path_buf());
        }
    }
    None
}

/// Find the repository root from the executable location, then the cwd.
///
/// # Errors
/// Returns an error when neither ancestor contains research/ and reverse/.
pub(crate) fn repo_root() -> Result<PathBuf> {
    let mut starts = Vec::new();
    if let Ok(exe) = env::current_exe()
        && let Some(dir) = exe.parent()
    {
        starts.push(dir.to_path_buf());
    }
    if let Ok(cwd) = env::current_dir() {
        starts.push(cwd);
    }
    for start in starts {
        if let Some(root) = ancestor_with_repo(&start) {
            return Ok(clean_absolute(&root));
        }
    }
    Err(Error(
        "cannot find the repository root (need research/ and reverse/)".to_string(),
    ))
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Absolute path without the `\\?\` prefix Windows canonicalize adds.
#[must_use]
pub(crate) fn clean_absolute(path: &Path) -> PathBuf {
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        match env::current_dir() {
            Ok(cwd) => cwd.join(path),
            Err(_) => path.to_path_buf(),
        }
    };
    let normalized = normalize_lexical(&joined);
    let canonical = fs::canonicalize(&normalized).unwrap_or(normalized);
    strip_unc_prefix(&canonical)
}

fn strip_unc_prefix(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else if let Some(rest) = text.strip_prefix("//?/UNC/") {
        PathBuf::from(format!("//{rest}"))
    } else if let Some(rest) = text.strip_prefix("//?/") {
        PathBuf::from(rest)
    } else {
        path.to_path_buf()
    }
}

fn env_path(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

fn install_path(repo: &Path, pf86: &Path) -> PathBuf {
    if let Some(configured) = env_path("AZOTH_GAME_INSTALL") {
        return configured;
    }
    let pointer = repo.join(".azoth").join("private-install.json");
    if pointer.exists()
        && let Ok(value) = read_json(&pointer)
        && let Some(source) = value.get("source").and_then(serde_json::Value::as_str)
        && !source.is_empty()
    {
        return PathBuf::from(source);
    }
    pf86.join("Steam")
        .join("steamapps")
        .join("common")
        .join("New World")
}

/// Official local paths, with `AZOTH_GAME_INSTALL` / `AZOTH_GAME_LOG` overrides.
#[must_use]
pub(crate) fn default_paths(repo: &Path) -> Paths {
    let user_profile = env_path("USERPROFILE").unwrap_or_default();
    let local =
        env_path("LOCALAPPDATA").unwrap_or_else(|| user_profile.join("AppData").join("Local"));
    let roaming =
        env_path("APPDATA").unwrap_or_else(|| user_profile.join("AppData").join("Roaming"));
    let pf86 =
        env_path("ProgramFiles(x86)").unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)"));
    let install = install_path(repo, &pf86);
    let ags_local = local.join("AGS").join("New World");
    let game_log = env_path("AZOTH_GAME_LOG").unwrap_or_else(|| ags_local.join("Game.log"));
    Paths {
        game_log,
        ags_roaming: roaming.join("AGS").join("New World"),
        eac_roaming: roaming.join("EasyAntiCheat"),
        install: install.clone(),
        steam_logs: pf86.join("Steam").join("logs"),
        exe: install.join("Bin64").join("NewWorld.exe"),
        launcher: install.join("NewWorldLauncher.exe"),
    }
}

/// Path of the pointer read by stop/status/endpoints.
#[must_use]
pub(crate) fn last_session_pointer(repo: &Path) -> PathBuf {
    repo.join("research")
        .join("tools")
        .join("capture")
        .join(".last-session")
}

/// README session pointer target, or None when absent.
#[must_use]
pub(crate) fn read_last_session(repo: &Path) -> Option<PathBuf> {
    let pointer = last_session_pointer(repo);
    let text = fs::read_to_string(pointer).ok()?;
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| PathBuf::from(trimmed))
}

/// Write the last-session pointer for stop/status/endpoints.
///
/// # Errors
/// Returns an I/O error when the pointer cannot be written.
pub(crate) fn write_last_session(repo: &Path, session: &Path) -> Result<()> {
    let pointer = last_session_pointer(repo);
    if let Some(parent) = pointer.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut text = session.to_string_lossy().into_owned();
    text.push_str("\r\n");
    fs::write(pointer, text)?;
    Ok(())
}
