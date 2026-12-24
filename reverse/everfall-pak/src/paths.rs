//! Repository and installed-client paths, and the sorted PAK list.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::error::{Error, Result};

/// Resolved repository and client paths.
#[derive(Debug, Clone)]
pub(crate) struct Paths {
    /// Repository root.
    pub(crate) repo: PathBuf,
    /// Installed New World directory (read-only).
    pub(crate) install: PathBuf,
    /// Client executable.
    pub(crate) exe: PathBuf,
    /// Tracked research records directory.
    pub(crate) research: PathBuf,
    /// Gitignored local state folder (.azoth).
    pub(crate) state: PathBuf,
}

fn repo_root() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest
        .parent()
        .and_then(Path::parent)
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

fn read_json(path: &Path) -> Option<Value> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn configured_path(value: Option<&Value>, repo: &Path) -> Option<PathBuf> {
    let text = value?.as_str()?.trim();
    if text.is_empty() {
        return None;
    }
    let expanded = if let Some(rest) = text.strip_prefix("~/") {
        let home = env::var_os("USERPROFILE").or_else(|| env::var_os("HOME"))?;
        PathBuf::from(home).join(rest)
    } else {
        PathBuf::from(text)
    };
    if expanded.is_absolute() {
        Some(expanded)
    } else {
        Some(repo.join(expanded))
    }
}

fn private_install_config(repo: &Path) -> Option<Value> {
    let value = read_json(&repo.join(".azoth").join("private-install.json"))?;
    if value.is_object() { Some(value) } else { None }
}

/// Mirror `common.default_paths()` without opening the game process.
pub(crate) fn default_paths() -> Paths {
    let repo = repo_root();
    let config = private_install_config(&repo);
    let env_install = env::var("AZOTH_GAME_INSTALL")
        .ok()
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    let config_install = config
        .as_ref()
        .and_then(|value| value.get("source"))
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    let mut install = env_install.or(config_install);
    if install.is_none() {
        let private_root = env::var("AZOTH_PRIVATE_ROOT")
            .ok()
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                configured_path(config.as_ref().and_then(|value| value.get("root")), &repo)
            });
        if let Some(private) = private_root
            && let Some(manifest) = read_json(&private.join("state").join("client-source.json"))
            && let Some(candidate) = manifest.get("install").and_then(Value::as_str)
        {
            let candidate = PathBuf::from(candidate);
            if candidate.join("Bin64").join("NewWorld.exe").is_file() {
                install = Some(candidate);
            }
        }
    }
    let install = install.unwrap_or_else(|| {
        let pf86 =
            env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".to_owned());
        PathBuf::from(pf86)
            .join("Steam")
            .join("steamapps")
            .join("common")
            .join("New World")
    });
    Paths {
        exe: install.join("Bin64").join("NewWorld.exe"),
        research: repo.join("research"),
        state: repo.join(".azoth"),
        repo,
        install,
    }
}

/// The install's assets directory.
pub(crate) fn assets_dir(paths: &Paths) -> PathBuf {
    paths.install.join("assets")
}

fn lowercase_key(path: &Path) -> (String, String) {
    let rel = relative_name(path).to_lowercase();
    (rel, relative_name(path))
}

/// Path relative to the assets directory with forward slashes.
pub(crate) fn relative_name(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// Sorted `assets/*.pak` then `assets/levels/*/*.pak`, case-insensitive.
pub(crate) fn list_paks(assets: &Path) -> Result<Vec<PathBuf>> {
    let mut direct = Vec::new();
    let read = match fs::read_dir(assets) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(Error::from(error)),
    };
    for item in read {
        let item = item?;
        let path = item.path();
        if path.is_file() && path.extension().and_then(|ext| ext.to_str()) == Some("pak") {
            direct.push(path);
        }
    }
    direct.sort_by_key(|path| {
        let name = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().to_string());
        (name.to_lowercase(), name)
    });
    let mut levels = Vec::new();
    let level_root = assets.join("levels");
    if let Ok(directories) = fs::read_dir(&level_root) {
        for directory in directories.flatten() {
            let directory_path = directory.path();
            if !directory_path.is_dir() {
                continue;
            }
            if let Ok(files) = fs::read_dir(&directory_path) {
                for file in files.flatten() {
                    let path = file.path();
                    if path.is_file()
                        && path.extension().and_then(|ext| ext.to_str()) == Some("pak")
                    {
                        levels.push(path);
                    }
                }
            }
        }
    }
    levels.sort_by_key(|path| lowercase_key(path));
    direct.extend(levels);
    Ok(direct)
}

/// Relative pak name for display, e.g. `DataStrm-part3.pak` or `levels/x/level.pak`.
pub(crate) fn pak_relative(assets: &Path, pak: &Path) -> String {
    match pak.strip_prefix(assets) {
        Ok(relative) => relative.to_string_lossy().replace('\\', "/"),
        Err(_) => relative_name(pak),
    }
}

/// Read a JSON table; missing or malformed yields `None` like the Python `{}`.
pub(crate) fn read_json_table(path: &Path) -> Option<Value> {
    read_json(path)
}
