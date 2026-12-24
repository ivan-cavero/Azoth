//! Decompile every function of the client. `DecompileCorpus.java` writes the
//! files and `progress.json`, and skips what a previous run finished.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use serde::Serialize;
use serde_json::Value;

use crate::args::Args;
use crate::bytes::{find_all, latin1};
use crate::error::{Error, Result, read, write};
use crate::ghidra::{Ghidra, tail};
use crate::pe::Pe;
use crate::process;
use crate::targets::functions;

/// Functions per output file.
const CHUNK: &str = "1024";

/// What the corpus was made from.
#[derive(Debug, Serialize)]
struct Meta {
    exe: String,
    exe_sha256: String,
    exe_size: usize,
    image_base: String,
    versions: Vec<String>,
    function_count: usize,
    ghidra: String,
    kind: &'static str,
}

pub(crate) fn run(args: &mut Args, pe: &Pe, exe: &Path, ghidra: &Ghidra) -> Result<()> {
    let limit = args.number("limit", 0)?;
    let threads = args.number("threads", 8)?;
    let timeout = args.number("timeout", 60)?;
    args.finish()?;

    let folder = ghidra.work().join("corpus");
    let pid_file = folder.join("corpus.pid");
    if let Some(pid) = process::recorded(&pid_file)? {
        return Err(Error::new(format!("already running, process {pid}")));
    }
    if limit == 0 && status(&folder) == "complete" {
        println!("already complete: {}", folder.display());
        return Ok(());
    }
    ghidra.need_project()?;
    ghidra.compile("DecompileCorpus")?;

    let all = functions(pe)?;
    let mut ranges = String::new();
    for f in &all {
        let _ = writeln!(ranges, "{:x} {:x}", f.start, f.end);
    }
    let ranges_file = folder.join("ranges.txt");
    write(&ranges_file, ranges.as_bytes())?;
    let meta = Meta {
        exe: exe.display().to_string(),
        exe_sha256: pe.sha256().to_owned(),
        exe_size: pe.data().len(),
        image_base: format!("{:#x}", pe.image_base),
        versions: versions(pe.data()),
        function_count: all.len(),
        ghidra: ghidra
            .home()
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        kind: "ghidra-pseudocode",
    };
    let mut text = serde_json::to_vec_pretty(&meta)?;
    text.push(b'\n');
    write(&folder.join("meta.json"), &text)?;

    let log = folder.join("corpus.log");
    let mut child = ghidra
        .command("DecompileCorpus", &log)?
        .env("DECOMP_CORPUS_DIR", &folder)
        .env("DECOMP_CORPUS_RANGES", &ranges_file)
        .env("DECOMP_CORPUS_THREADS", threads.to_string())
        .env("DECOMP_CORPUS_LIMIT", limit.to_string())
        .env("DECOMP_CORPUS_TIMEOUT", timeout.to_string())
        .env("DECOMP_CORPUS_CHUNK", CHUNK)
        .spawn()
        .map_err(|e| Error::new(format!("cannot start Ghidra: {e}")))?;
    write(&pid_file, child.id().to_string().as_bytes())?;
    println!(
        "decompiling into {}, progress in progress.json",
        folder.display()
    );
    let ended = child
        .wait()
        .map_err(|e| Error::new(format!("cannot watch Ghidra: {e}")));
    let _ = fs::remove_file(&pid_file);
    ended?;
    match status(&folder).as_str() {
        "complete" => {
            println!("complete");
            Ok(())
        }
        other => Err(Error::new(format!(
            "Ghidra ended with the corpus {other}:\n{}",
            tail(&String::from_utf8_lossy(&read(&log)?), 15)
        ))),
    }
}

/// The status the Java script wrote last.
fn status(folder: &Path) -> String {
    read(&folder.join("progress.json"))
        .ok()
        .and_then(|text| serde_json::from_slice::<Value>(&text).ok())
        .and_then(|progress| Some(progress.get("status")?.as_str()?.to_owned()))
        .unwrap_or_else(|| "not started".to_owned())
}

/// The version names inside the client.
fn versions(data: &[u8]) -> Vec<String> {
    const MARK: &[u8] = b"[RETAIL].Javelin.";
    const LONGEST: usize = 80;
    let mut found: Vec<String> = find_all(data, MARK)
        .map(|at| {
            let text = &data[at..data.len().min(at + LONGEST)];
            let printable = text.iter().take_while(|b| b.is_ascii_graphic());
            latin1(&text[..printable.count()])
        })
        .collect();
    found.sort();
    found.dedup();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_read_once_and_end_at_the_terminator() {
        let data = b"x[RETAIL].Javelin.1.2\0y[RETAIL].Javelin.1.2\0[RETAIL].Javelin.1.1";
        assert_eq!(
            versions(data),
            ["[RETAIL].Javelin.1.1", "[RETAIL].Javelin.1.2"]
        );
    }

    #[test]
    fn a_folder_without_progress_is_not_started() {
        assert_eq!(status(Path::new("no-such-folder")), "not started");
    }
}
