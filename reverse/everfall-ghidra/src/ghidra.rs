//! The pinned Ghidra: where it is, the scripts it runs and one-shot runs.

use std::fs::{self, File};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use serde_json::Value;

use crate::error::{Error, Result, read, write};
use crate::process;
use crate::targets::Range;

const PROJECT: &str = "azoth";
const PROGRAM: &str = "NewWorld.exe";

#[derive(Debug)]
pub(crate) struct Ghidra {
    headless: PathBuf,
    java_home: PathBuf,
    /// The Java sources, `reverse/tools/ghidra`.
    sources: PathBuf,
    work: PathBuf,
    exe: PathBuf,
}

impl Ghidra {
    /// The versions that `toolchain.lock.json` pins, or what is missing.
    pub(crate) fn find(repository: &Path, work: &Path, exe: &Path) -> Result<Self> {
        let lock: Value = serde_json::from_slice(&read(&repository.join("toolchain.lock.json"))?)?;
        let installed = |tool: &str, file: &str| -> Result<PathBuf> {
            let version = lock["tools"][tool]["version"]
                .as_str()
                .ok_or_else(|| Error::new(format!("toolchain.lock.json does not pin {tool}")))?;
            let folder = repository.join(".azoth/tools").join(tool).join(version);
            children(&folder)
                .into_iter()
                .find(|home| home.join(file).is_file())
                .ok_or_else(|| {
                    Error::new(format!(
                        "no {tool} {version}: install it with tools\\setup.ps1 -Re"
                    ))
                })
        };
        Ok(Self {
            headless: installed("ghidra", "support/analyzeHeadless.bat")?
                .join("support/analyzeHeadless.bat"),
            java_home: installed("jdk", "bin/javac.exe")?,
            sources: repository.join("reverse/tools/ghidra"),
            work: work.to_path_buf(),
            exe: exe.to_path_buf(),
        })
    }

    /// `reverse/builds/<exe sha256>`.
    pub(crate) fn work(&self) -> &Path {
        &self.work
    }

    /// Ghidra's folder, which carries its version.
    pub(crate) fn home(&self) -> &Path {
        self.headless
            .ancestors()
            .nth(2)
            .unwrap_or(self.headless.as_path())
    }

    fn imported(&self) -> bool {
        self.work.join(format!("ghproj/{PROJECT}.rep")).is_dir()
    }

    /// The server and the corpus read a project that a first run has made.
    pub(crate) fn need_project(&self) -> Result<()> {
        if self.imported() {
            Ok(())
        } else {
            Err(Error::new(
                "Ghidra has not imported this client yet: run selftest first",
            ))
        }
    }

    pub(crate) fn forget_classes(&self) -> Result<()> {
        let classes = self.work.join("classes");
        if classes.is_dir() {
            fs::remove_dir_all(&classes).map_err(|e| cannot("empty", &classes, &e))?;
        }
        Ok(())
    }

    /// Compiles one script when its source is newer. Ghidra loads the class
    /// from `scripts/`, with its inner classes or it fails at run time.
    pub(crate) fn compile(&self, script: &str) -> Result<()> {
        let source = self.sources.join(format!("{script}.java"));
        let classes = self.work.join("classes");
        let class = classes.join(format!("{script}.class"));
        let changed = |file: &Path| file.metadata().and_then(|m| m.modified()).ok();
        if changed(&class).is_none_or(|built| changed(&source).is_none_or(|edit| edit > built)) {
            fs::create_dir_all(&classes).map_err(|e| cannot("create", &classes, &e))?;
            let output = Command::new(self.java_home.join("bin/javac.exe"))
                .arg("-nowarn")
                .arg("-cp")
                .arg(self.class_path())
                .arg("-d")
                .arg(&classes)
                .arg(&source)
                .stdin(Stdio::null())
                .output()
                .map_err(|e| Error::new(format!("cannot run javac: {e}")))?;
            if !output.status.success() {
                return Err(Error::new(format!(
                    "{script}.java does not compile:\n{}",
                    String::from_utf8_lossy(&output.stderr)
                )));
            }
        }
        let scripts = self.work.join("scripts");
        fs::create_dir_all(&scripts).map_err(|e| cannot("create", &scripts, &e))?;
        for old in classes_of(&scripts, script) {
            fs::remove_file(&old).map_err(|e| cannot("delete", &old, &e))?;
        }
        for built in classes_of(&classes, script) {
            let copy = scripts.join(built.file_name().unwrap_or_default());
            fs::copy(&built, &copy).map_err(|e| cannot("write", &copy, &e))?;
        }
        Ok(())
    }

    /// `javac` expands `lib/*` to the jars of each Ghidra module.
    fn class_path(&self) -> String {
        ["Framework", "Features", "Processors", "Test"]
            .iter()
            .flat_map(|group| children(&self.home().join("Ghidra").join(group)))
            .map(|module| module.join("lib"))
            .filter(|lib| lib.is_dir())
            .map(|lib| format!("{}\\*", lib.display()))
            .collect::<Vec<_>>()
            .join(";")
    }

    /// Ghidra without its window, about to run `script` and write to `log`.
    pub(crate) fn command(&self, script: &str, log: &Path) -> Result<Command> {
        let project = self.work.join("ghproj");
        fs::create_dir_all(&project).map_err(|e| cannot("create", &project, &e))?;
        let output = File::create(log).map_err(|e| cannot("write", log, &e))?;
        let errors = output.try_clone().map_err(|e| cannot("write", log, &e))?;
        let memory = std::env::var("AZOTH_DECOMP_MAXMEM").unwrap_or_else(|_| "12G".to_owned());

        let mut command = Command::new(&self.headless);
        command.arg(batch_safe(&project)?).arg(PROJECT);
        if self.imported() {
            // Without -readOnly every run rewrites a project of about 480 MB.
            command.args(["-process", PROGRAM, "-noanalysis", "-readOnly"]);
        } else {
            command.arg("-import").arg(batch_safe(&self.exe)?);
            command.arg("-noanalysis");
        }
        command
            .arg("-scriptPath")
            .arg(batch_safe(&self.work.join("scripts"))?)
            .args(["-postScript", &format!("{script}.class")])
            .env("JAVA_HOME", &self.java_home)
            // Its launcher reads these two and not MAXMEM.
            .env("GHIDRA_MAXMEM", &memory)
            .env("GHIDRA_HEADLESS_MAXMEM", &memory)
            .stdin(Stdio::null())
            .stdout(output)
            .stderr(errors);
        Ok(command)
    }

    /// Opens Ghidra, decompiles `ranges` into `out` and closes it.
    pub(crate) fn run_once(&self, ranges: &[Range], out: &Path, timeout: Duration) -> Result<()> {
        self.compile("DecompileTargets")?;
        // The script appends.
        write(out, b"")?;
        let log = self.work.join("ghidra-last.log");
        let mut child = self
            .command("DecompileTargets", &log)?
            .args(ranges.iter().map(ToString::to_string))
            .env("DECOMP_OUT", out)
            .spawn()
            .map_err(|e| Error::new(format!("cannot start Ghidra: {e}")))?;
        process::wait(&mut child, timeout)?;
        let text = String::from_utf8_lossy(&read(&log)?).into_owned();
        // Its exit code is 0 even when the script failed.
        if script_failed(&text) {
            return Err(Error::new(format!("Ghidra failed:\n{}", tail(&text, 15))));
        }
        Ok(())
    }
}

fn script_failed(log: &str) -> bool {
    log.contains("SCRIPT ERROR") || (log.contains("Exception") && log.contains("ERROR"))
}

/// The last lines of a log.
pub(crate) fn tail(text: &str, count: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(count)..].join("\n")
}

/// `analyzeHeadless.bat` breaks on parentheses, as in `Program Files (x86)`,
/// so such a path is given by its short name.
fn batch_safe(path: &Path) -> Result<PathBuf> {
    let text = path.display().to_string();
    if !text.contains(['(', ')']) {
        return Ok(path.to_path_buf());
    }
    let output = Command::new("cmd")
        .raw_arg(format!("/d /c for %I in (\"{text}\") do @echo %~sI"))
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Error::new(format!("cannot run cmd: {e}")))?;
    let short = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if short.is_empty() || short.contains(['(', ')']) {
        return Err(Error::new(format!(
            "Ghidra cannot open {text}: move it to a path without parentheses"
        )));
    }
    Ok(PathBuf::from(short))
}

fn children(folder: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    found.sort();
    found
}

/// `Script.class` and `Script$Inner.class`.
fn classes_of(folder: &Path, script: &str) -> Vec<PathBuf> {
    let mut found = children(folder);
    found.retain(|path| {
        path.file_name()
            .and_then(|name| name.to_str()?.strip_prefix(script)?.strip_suffix(".class"))
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('$'))
    });
    found
}

pub(crate) fn cannot(action: &str, path: &Path, error: &std::io::Error) -> Error {
    Error::new(format!("cannot {action} {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_script_is_seen_in_the_log() {
        assert!(script_failed("x\nSCRIPT ERROR: y"));
        assert!(script_failed("ERROR java.lang.Exception"));
        assert!(!script_failed("ERROR only\nINFO done"));
        assert_eq!(tail("a\nb\nc", 2), "b\nc");
        assert_eq!(tail("a", 2), "a");
    }

    #[test]
    fn a_path_without_parentheses_is_left_alone() {
        let path = Path::new("C:\\some folder\\NewWorld.exe");
        assert!(batch_safe(path).is_ok_and(|same| same == path));
    }
}
