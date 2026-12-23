//! The private copy of the game: whether it is complete, and its one change on disk.
//!
//! The client accepts only the server certificate built into it, so no certificate of ours
//! can pass. The change makes it skip that check. The game's own install is only read.
use crate::client::{self, Result};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

/// `cmp qword [rdi+0x288], 0` and the `jz` after it, at 0x145DCF9ED in build 1.460.
/// It appears once in the executable, so a new build needs no new address.
const VERIFY: [u8; 14] = [
    0x48, 0x83, 0xBF, 0x88, 0x02, 0, 0, 0, 0x0F, 0x84, 0x19, 0x01, 0, 0,
];
/// The same jump, always taken: `jmp` and a `nop`.
const ALWAYS: [u8; 6] = [0xE9, 0x1A, 0x01, 0, 0, 0x90];
const EXE: &str = "Bin64/NewWorld.exe";

/// One line of `efm install check`.
#[derive(Debug, serde::Serialize)]
pub(crate) struct Finding {
    pub(crate) ok: bool,
    check: String,
}

fn patch_bytes(data: &mut [u8]) -> Result<()> {
    let mut sites = data
        .windows(VERIFY.len())
        .enumerate()
        .filter(|(_, bytes)| *bytes == VERIFY)
        .map(|(at, _)| at);
    let (Some(at), None) = (sites.next(), sites.next()) else {
        return Err("the certificate check was not found exactly once in the game's exe".into());
    };
    let end = at + VERIFY.len();
    data[end - ALWAYS.len()..end].copy_from_slice(&ALWAYS);
    Ok(())
}

/// Writes the patched exe. `expected` is the only hash it may write.
fn patch_file(official: &Path, private: &Path, expected: &str) -> Result<&'static str> {
    let mut data =
        fs::read(official).map_err(|e| format!("official exe {}: {e}", official.display()))?;
    if private.try_exists()? {
        let current = fs::read(private)?;
        if client::digest(&current)? == expected {
            return Ok("Already patched");
        }
        if current != data {
            return Err(format!(
                "{} is neither the official exe nor the patched one. Move it away and run this again",
                private.display()
            )
            .into());
        }
    }
    patch_bytes(&mut data)?;
    let hash = client::digest(&data)?;
    if hash != expected {
        return Err(format!(
            "the official exe is not the supported build: patched it would be {hash}. Nothing was written"
        )
        .into());
    }
    // A complete file replaces the old one, or nothing changes.
    let next = private.with_extension("exe.new");
    fs::write(&next, data)?;
    fs::rename(&next, private)?;
    Ok("Patched")
}

pub(crate) fn patch() -> Result<String> {
    let private = client::private_root()?.join("runtime").join(EXE);
    let done = patch_file(&client::source()?.join(EXE), &private, client::HASH)?;
    Ok(format!("{done}: {}", private.display()))
}

/// Every file under `root` with its size.
fn files(root: &Path) -> Result<BTreeMap<PathBuf, u64>> {
    let mut found = BTreeMap::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let entries = fs::read_dir(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        for entry in entries {
            let entry = entry?;
            let info = entry.metadata()?;
            if info.is_dir() {
                folders.push(entry.path());
            } else {
                found.insert(entry.path().strip_prefix(root)?.to_path_buf(), info.len());
            }
        }
    }
    Ok(found)
}

/// A link would lead the game back to the official install.
fn is_own_folder(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|info| info.is_dir())
}

fn same_assets(source: &Path, runtime: &Path) -> Result<String> {
    let (official, private) = (files(source)?, files(runtime)?);
    let differ = |(path, size): &(&PathBuf, &u64)| private.get(*path) != Some(*size);
    if let Some((path, _)) = official.iter().find(differ) {
        return Err(format!("missing or of another size: {}", path.display()).into());
    }
    let bytes: u64 = official.values().sum();
    Ok(format!("{} files, {bytes} bytes", official.len()))
}

/// Checks the private copy and the programs a session needs. It changes nothing.
pub(crate) fn check() -> Result<Vec<Finding>> {
    let runtime = client::private_root()?.join("runtime");
    let mut findings = Vec::new();
    let mut add = |name: &str, result: Result<String>| {
        findings.push(match result {
            Ok(detail) => Finding {
                ok: true,
                check: format!("{name}: {detail}"),
            },
            Err(e) => Finding {
                ok: false,
                check: format!("{name}: {e}"),
            },
        });
    };
    for folder in [
        runtime.clone(),
        runtime.join("Bin64"),
        runtime.join("assets"),
    ] {
        let own = is_own_folder(&folder);
        let shown = folder.display().to_string();
        add(
            "folder of its own",
            if own {
                Ok(shown)
            } else {
                Err(format!("{shown} is missing or a link").into())
            },
        );
    }
    add("game", client::doctor());
    add(
        "assets like the official ones",
        client::source().and_then(|s| same_assets(&s.join("assets"), &runtime.join("assets"))),
    );
    for (name, path) in [
        ("Steam stub", runtime.join("Bin64/steam_api64.dll")),
        ("configuration", runtime.join("bootstrap.cfg")),
        ("configuration", runtime.join("engine.json")),
        ("configuration", runtime.join("system_windows_pc.cfg")),
        ("configuration", runtime.join("typeindex.json")),
        ("Caddy", client::repo().join("deploy/bin/caddy.exe")),
        (
            "gateway",
            client::repo().join("server/target/release/everfall-gateway.exe"),
        ),
        (
            "world server",
            client::repo().join("server/target/debug/everfall-worldd.exe"),
        ),
    ] {
        let shown = path.display().to_string();
        add(
            name,
            if path.is_file() {
                Ok(shown)
            } else {
                Err(format!("missing {shown}").into())
            },
        );
    }
    Ok(findings)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder that is deleted when the test ends.
    struct Scratch(PathBuf);
    impl Scratch {
        fn new(name: &str) -> Result<Self> {
            let path = std::env::temp_dir().join(format!("efm-{name}-{}", std::process::id()));
            fs::create_dir_all(&path)?;
            Ok(Self(path))
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn official() -> Vec<u8> {
        [&[1, 2, 3][..], &VERIFY, &[4, 5]].concat()
    }

    #[test]
    #[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
    fn only_the_jump_changes_and_the_site_must_be_unique() -> Result<()> {
        let mut data = official();
        patch_bytes(&mut data)?;
        assert_eq!(
            data,
            [&[1, 2, 3][..], &VERIFY[..8], &ALWAYS, &[4, 5]].concat()
        );
        assert!(patch_bytes(&mut data).is_err(), "no site left");
        assert!(
            patch_bytes(&mut [official(), official()].concat()).is_err(),
            "two sites"
        );
        Ok(())
    }

    #[test]
    #[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
    fn patching_never_touches_the_source_or_an_unknown_exe() -> Result<()> {
        let dir = Scratch::new("patch")?;
        let (source, private) = (dir.0.join("official.exe"), dir.0.join("private.exe"));
        fs::write(&source, official())?;
        let mut patched = official();
        patch_bytes(&mut patched)?;
        let hash = client::digest(&patched)?;

        assert!(patch_file(&source, &private, "another build").is_err());
        assert!(!private.exists());
        assert_eq!(patch_file(&source, &private, &hash)?, "Patched");
        assert_eq!(patch_file(&source, &private, &hash)?, "Already patched");
        assert_eq!(fs::read(&private)?, patched);

        fs::write(&private, "unknown")?;
        assert!(patch_file(&source, &private, &hash).is_err());
        assert_eq!(fs::read(&private)?, b"unknown");
        fs::write(&private, official())?;
        assert_eq!(patch_file(&source, &private, &hash)?, "Patched");
        assert_eq!(fs::read(&source)?, official());
        Ok(())
    }

    #[test]
    #[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
    fn assets_must_have_the_same_names_and_sizes() -> Result<()> {
        let dir = Scratch::new("assets")?;
        let (source, private) = (dir.0.join("source"), dir.0.join("private"));
        for root in [&source, &private] {
            fs::create_dir_all(root.join("sub"))?;
            fs::write(root.join("sub/a.pak"), "1234")?;
        }
        assert_eq!(same_assets(&source, &private)?, "1 files, 4 bytes");
        fs::write(private.join("sub/a.pak"), "123")?;
        assert!(same_assets(&source, &private).is_err());
        fs::remove_file(private.join("sub/a.pak"))?;
        assert!(same_assets(&source, &private).is_err());
        Ok(())
    }
}
