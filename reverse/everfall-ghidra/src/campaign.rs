//! The campaign: which functions matter, by phase of the player's session, and
//! which are already decompiled. The list is `research/atlas/decomp-campaign.json`,
//! in git; the progress belongs to one build and stays in its folder.

use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::args::Args;
use crate::error::{Error, Result, read, write};
use crate::ghidra::Ghidra;
use crate::pe::Pe;
use crate::targets::{self, Range, Target};

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    #[serde(rename = "_comment")]
    comment: String,
    phases: Vec<Phase>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Phase {
    name: String,
    title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    note: Option<String>,
    targets: Vec<Entry>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Entry {
    #[serde(flatten)]
    target: Target,
    #[serde(default)]
    note: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Progress {
    phases: Vec<PhaseProgress>,
}

#[derive(Debug, Serialize, Deserialize)]
struct PhaseProgress {
    name: String,
    functions: Vec<Function>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Function {
    range: Range,
    status: Status,
    note: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Status {
    Pending,
    Done,
    Failed,
}

impl Manifest {
    /// Adds a target unless the phase has it. A different note is not a new target.
    fn add(&mut self, phase: &str, target: Target, note: String) -> bool {
        let index = self.phases.iter().position(|p| p.name == phase);
        let index = index.unwrap_or_else(|| {
            self.phases.push(Phase {
                name: phase.to_owned(),
                title: String::new(),
                note: None,
                targets: Vec::new(),
            });
            self.phases.len() - 1
        });
        let targets = &mut self.phases[index].targets;
        let new = targets.iter().all(|entry| entry.target != target);
        if new {
            targets.push(Entry { target, note });
        }
        new
    }
}

impl Progress {
    /// Adds the functions the phase does not have yet and says how many.
    fn add(&mut self, phase: &str, ranges: Vec<Range>, note: &str) -> usize {
        let index = self.phases.iter().position(|p| p.name == phase);
        let index = index.unwrap_or_else(|| {
            self.phases.push(PhaseProgress {
                name: phase.to_owned(),
                functions: Vec::new(),
            });
            self.phases.len() - 1
        });
        let functions = &mut self.phases[index].functions;
        let before = functions.len();
        for range in ranges {
            if functions.iter().all(|f| f.range != range) {
                functions.push(Function {
                    range,
                    status: Status::Pending,
                    note: note.to_owned(),
                });
            }
        }
        functions.len() - before
    }

    fn print(&self) {
        let mut total = [0; 3];
        let line = |name: &str, [done, pending, failed]: [usize; 3]| {
            println!("{name:16} done={done:4} pending={pending:4} failed={failed:3}");
        };
        for phase in &self.phases {
            let count = |status| {
                let same = phase.functions.iter().filter(|f| f.status == status);
                same.count()
            };
            let counts = [Status::Done, Status::Pending, Status::Failed].map(count);
            line(&phase.name, counts);
            for (sum, count) in total.iter_mut().zip(counts) {
                *sum += count;
            }
        }
        line("TOTAL", total);
    }
}

fn load<T: for<'a> Deserialize<'a>>(file: &Path) -> Result<T> {
    serde_json::from_slice(&read(file)?).map_err(|e| Error::new(format!("{}: {e}", file.display())))
}

fn save(file: &Path, value: &impl Serialize) -> Result<()> {
    let mut text = serde_json::to_vec_pretty(value)?;
    text.push(b'\n');
    write(file, &text)
}

pub(crate) fn run(
    args: &mut Args,
    repository: &Path,
    pe: &Pe,
    work: &Path,
    ghidra: impl Fn() -> Result<Ghidra>,
) -> Result<()> {
    let manifest_file = repository.join("research/atlas/decomp-campaign.json");
    let progress_file = work.join("campaign-progress.json");
    let mut progress = if progress_file.is_file() {
        load(&progress_file)?
    } else {
        Progress::default()
    };
    match args.word().as_deref() {
        Some("status") => {
            args.finish()?;
            progress.print();
        }
        Some("init") => {
            args.finish()?;
            let symbols = targets::load_symbols(repository)?;
            fill(&mut progress, &load(&manifest_file)?, pe, &symbols)?;
            save(&progress_file, &progress)?;
            progress.print();
        }
        Some(command @ ("add" | "expand")) => {
            let need = |word: Option<String>, what: &str| {
                word.ok_or_else(|| Error::new(format!("campaign {command} needs {what}")))
            };
            let phase = need(args.word(), "a phase")?;
            let mut note = args.option("note")?;
            let target = if command == "expand" {
                let va = need(args.word(), "an address")?;
                note = note.or_else(|| Some(format!("callers of {va}")));
                Target::CallersOf(va)
            } else {
                need_one(&mut crate::take_targets(args))?
            };
            args.finish()?;
            let note = note.unwrap_or_default();
            let symbols = targets::load_symbols(repository)?;
            let found = targets::resolve(pe, &symbols, &target)?;
            if found.is_empty() {
                return Err(Error::new(format!("{target} names no function")));
            }
            let mut manifest: Manifest = load(&manifest_file)?;
            let added = progress.add(&phase, found, &note);
            save(&progress_file, &progress)?;
            // Growth kept only in the progress file was lost between machines
            // (2026-10-09), so the list in git takes it too.
            if manifest.add(&phase, target, note) {
                save(&manifest_file, &manifest)?;
            }
            println!("{phase}: {added} new function(s)");
        }
        Some("run") => {
            let phase = args.option("phase")?;
            let batch = usize::try_from(args.number("batch", 10)?).unwrap_or(usize::MAX);
            let timeout = Duration::from_secs(args.number("timeout", 3600)?);
            args.finish()?;
            decompile_next(&mut progress, phase.as_deref(), batch, timeout, &ghidra()?)?;
            save(&progress_file, &progress)?;
        }
        _ => {
            return Err(Error::new(
                "campaign needs init, status, add, expand or run",
            ));
        }
    }
    Ok(())
}

fn need_one(given: &mut Vec<Target>) -> Result<Target> {
    match (given.pop(), given.is_empty()) {
        (Some(target), true) => Ok(target),
        _ => Err(Error::new(
            "campaign add needs one of --target, --symbol, --callers-of or --range",
        )),
    }
}

/// Puts every target of the manifest in the progress, keeping what is there.
fn fill(progress: &mut Progress, manifest: &Manifest, pe: &Pe, symbols: &Value) -> Result<()> {
    for phase in &manifest.phases {
        for entry in &phase.targets {
            let found = targets::resolve(pe, symbols, &entry.target)?;
            if found.is_empty() {
                // Such as a symbol that is data: it can never be decompiled.
                eprintln!("{}: {} names no function", phase.name, entry.target);
            }
            progress.add(&phase.name, found, &entry.note);
        }
    }
    Ok(())
}

fn decompile_next(
    progress: &mut Progress,
    phase: Option<&str>,
    batch: usize,
    timeout: Duration,
    ghidra: &Ghidra,
) -> Result<()> {
    if let Some(name) = phase
        && progress.phases.iter().all(|p| p.name != name)
    {
        return Err(Error::new(format!("no phase {name}: run campaign init")));
    }
    let mut next: Vec<(&str, &mut Function)> = progress
        .phases
        .iter_mut()
        .filter(|p| phase.is_none_or(|name| p.name == name))
        .flat_map(|p| p.functions.iter_mut().map(|f| (p.name.as_str(), f)))
        .filter(|(_, function)| function.status == Status::Pending)
        .take(batch)
        .collect();
    if next.is_empty() {
        println!("nothing pending");
        return Ok(());
    }
    let ranges: Vec<Range> = next.iter().map(|(_, function)| function.range).collect();
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let folder = ghidra.work().join("campaign");
    let out = folder.join(format!("batch-{seconds}.c"));
    crate::decompile_ranges(ghidra, &ranges, &out, timeout)?;

    let text = String::from_utf8_lossy(&read(&out)?).into_owned();
    let blocks = split(&text);
    let mut done = 0;
    for (phase, function) in &mut next {
        let name = function.range.to_string();
        let block = blocks.iter().find(|(range, _)| *range == name);
        let block = block.map_or("(no output)\n", |(_, block)| block);
        write(
            &folder.join(phase).join(format!("{name}.c")),
            block.as_bytes(),
        )?;
        function.status = if decompiled(block) {
            done += 1;
            Status::Done
        } else {
            Status::Failed
        };
    }
    println!("{done}/{} decompiled in {}", next.len(), folder.display());
    Ok(())
}

/// The output by requested range. The script writes `########## RANGE ##########`
/// before each answer, also when the answer is an error.
fn split(text: &str) -> Vec<(&str, &str)> {
    const MARK: &str = "##########";
    let mut starts = Vec::new();
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let inner = line.trim_end().strip_prefix(MARK);
        if let Some(range) = inner.and_then(|rest| rest.strip_suffix(MARK)) {
            starts.push((range.trim(), offset, offset + line.len()));
        }
        offset += line.len();
    }
    let ends = starts.iter().skip(1).map(|&(_, header, _)| header);
    let ends: Vec<usize> = ends.chain([text.len()]).collect();
    starts
        .iter()
        .zip(ends)
        .map(|(&(range, _, body), end)| (range, &text[body..end]))
        .collect()
}

/// Whether an answer holds code and no error. Errors start their line; the
/// same words inside the pseudocode are the game's own strings.
pub(crate) fn decompiled(block: &str) -> bool {
    let starts = |word: &str| block.lines().any(|line| line.starts_with(word));
    starts("FUNC ")
        && !["DECOMP-FAIL", "ERR ", "NO FUNCTION"]
            .into_iter()
            .any(starts)
}

#[cfg(test)]
#[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
mod tests {
    use super::*;

    #[test]
    fn an_error_does_not_shift_the_answers_after_it() {
        let text = "\n########## 10-20 ##########\nNO FUNCTION at 10\n\
                    ########## 20-30 ##########\nFUNC f entry=20 body=16\nputs(\"ERR x\");\n";
        let blocks = split(text);
        assert_eq!(blocks.len(), 2);
        assert_eq!((blocks[0].0, decompiled(blocks[0].1)), ("10-20", false));
        assert_eq!((blocks[1].0, decompiled(blocks[1].1)), ("20-30", true));
        assert!(split("nothing").is_empty());
    }

    #[test]
    fn the_tracked_manifest_survives_a_rewrite() -> Result<()> {
        let file =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research/atlas/decomp-campaign.json");
        let before: Value = load(&file)?;
        let manifest: Manifest = load(&file)?;
        assert_eq!(serde_json::to_value(&manifest)?, before);
        Ok(())
    }

    #[test]
    fn a_target_is_added_once() {
        let mut manifest = Manifest {
            comment: String::new(),
            phases: Vec::new(),
        };
        let va = || Target::Va("0x10".to_owned());
        assert!(manifest.add("login", va(), "first".to_owned()));
        assert!(!manifest.add("login", va(), "second".to_owned()));
        assert!(manifest.add("world", va(), String::new()));
        assert_eq!(manifest.phases.len(), 2);

        let mut progress = Progress::default();
        let range = Range { start: 16, end: 32 };
        assert_eq!(progress.add("login", vec![range, range], ""), 1);
        progress.phases[0].functions[0].status = Status::Done;
        assert_eq!(progress.add("login", vec![range], ""), 0);
        assert_eq!(progress.phases[0].functions[0].status, Status::Done);
    }
}
