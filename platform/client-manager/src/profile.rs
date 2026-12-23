use crate::client::Result;
use serde::{Deserialize, Serialize};
use std::os::windows::ffi::OsStringExt;
use std::{fs, path::Path, time::UNIX_EPOCH};
use windows::Win32::{
    System::Com::CoTaskMemFree,
    UI::Shell::{
        FOLDERID_LocalAppData, FOLDERID_RoamingAppData, KF_FLAG_DONT_VERIFY, SHGetKnownFolderPath,
    },
};

#[derive(Serialize, Deserialize)]
pub(crate) struct FileStamp {
    name: String,
    bytes: u64,
    modified_ms: u128,
}

#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Win32 call sequence under one SAFETY argument"
)]
pub(crate) fn inspect() -> Result<Vec<FileStamp>> {
    let mut files = Vec::new();
    for (var, id) in [
        ("LOCALAPPDATA", FOLDERID_LocalAppData),
        ("APPDATA", FOLDERID_RoamingAppData),
    ] {
        // SAFETY: the shell returns a terminated string owned by the caller; copy before freeing.
        let root = unsafe {
            let ptr = SHGetKnownFolderPath(&raw const id, KF_FLAG_DONT_VERIFY, None)?;
            let path = std::ffi::OsString::from_wide(ptr.as_wide());
            CoTaskMemFree(Some(ptr.0.cast()));
            path
        };
        let game = Path::new(&root).join("AGS/New World");
        collect(&game, var, &mut files)?;
        let folder = if var == "APPDATA" {
            "savedata"
        } else {
            "LogBackups"
        };
        collect(&game.join(folder), &format!("{var}/{folder}"), &mut files)?;
    }
    files.sort_by(|a, b| a.name.cmp(&b.name).then(a.modified_ms.cmp(&b.modified_ms)));
    Ok(files)
}

fn collect(dir: &Path, prefix: &str, files: &mut Vec<FileStamp>) -> Result<()> {
    if !dir.try_exists()? {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let filename = entry.file_name();
        let filename = filename.to_string_lossy();
        let Some(name) = label(&filename) else {
            continue;
        };
        let meta = entry.metadata()?;
        if meta.is_file() {
            files.push(FileStamp {
                name: format!("{prefix}/{name}"),
                bytes: meta.len(),
                modified_ms: meta.modified()?.duration_since(UNIX_EPOCH)?.as_millis(),
            });
        }
    }
    Ok(())
}

fn label(name: &str) -> Option<&str> {
    match name {
        "Game.log"
        | "analytics_uuid.txt"
        | "user_preload_settings.cfg"
        | "DebugRenderingSystem.xml"
        | "optIn.cfg"
        | "optIn-apersist.cfg" => Some(name),
        _ if name.starts_with("usersettings_") && name.ends_with(".javsave") => {
            Some("usersettings_*.javsave")
        }
        _ if Path::new(name)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("log")) =>
        {
            Some("*.log")
        }
        _ => None,
    }
}

#[test]
fn profile_report_hides_identifiers() {
    assert_eq!(
        label("usersettings_abcdef.javsave"),
        Some("usersettings_*.javsave")
    );
    assert_eq!(label("other.txt"), None);
    assert_eq!(label("Game.log"), Some("Game.log"));
}

#[derive(Serialize)]
pub(crate) struct Change {
    name: String,
    before: Vec<(u64, u128)>,
    now: Vec<(u64, u128)>,
}

fn changes(before: Vec<FileStamp>, now: Vec<FileStamp>) -> Vec<Change> {
    let mut groups = std::collections::BTreeMap::new();
    for file in before {
        groups
            .entry(file.name)
            .or_insert_with(|| (Vec::new(), Vec::new()))
            .0
            .push((file.bytes, file.modified_ms));
    }
    for file in now {
        groups
            .entry(file.name)
            .or_default()
            .1
            .push((file.bytes, file.modified_ms));
    }
    groups
        .into_iter()
        .filter_map(|(name, (mut before, mut now))| {
            before.sort_unstable();
            now.sort_unstable();
            if before == now {
                return None;
            }
            Some(Change { name, before, now })
        })
        .collect()
}

pub(crate) fn compare(slot: crate::client::Slot) -> Result<Vec<Change>> {
    let run = crate::client::last_run(slot)?;
    let path = run.join("profile-before.json");
    let before = serde_json::from_slice(&fs::read(path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            "No baseline for this session. Relaunch the client first.".to_owned()
        } else {
            format!("Cannot load profile baseline: {e}")
        }
    })?)?;
    Ok(changes(before, inspect()?))
}

#[test]
fn detects_changes_without_exposing_save_names() {
    let stamp = |name: &str, bytes| FileStamp {
        name: name.into(),
        bytes,
        modified_ms: 10,
    };
    let before = vec![
        stamp("save", 1),
        stamp("save", 2),
        stamp("log", 3),
        stamp("old", 4),
    ];
    let now = vec![
        stamp("save", 2),
        stamp("save", 1),
        stamp("log", 5),
        stamp("new", 4),
    ];
    let report = changes(before, now);
    assert_eq!(
        report.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(),
        ["log", "new", "old"]
    );
    assert_eq!(report[0].before, [(3, 10)]);
    assert_eq!(report[0].now, [(5, 10)]);
}
