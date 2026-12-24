//! The equippable item catalogue: join client data tables, write JSONL, summary and icons.
//!
//! With no arguments the command finds the game folder from
//! `.azoth/private-install.json` and writes `.azoth/items/equipment.jsonl`,
//! `.azoth/items/summary.json` and `.azoth/items/icons/`. The catalogue is
//! game data and stays in the git-ignored `.azoth/` folder.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::paths;

mod catalogue;
mod find;
mod icons;
mod model;
mod numbering;
mod perks;
mod tables;

const USAGE: &str = r"Usage:
    everfall-pak equipment [OUT] [--no-icons]
        write .azoth/items/equipment.jsonl, server-items.tsv, server-perks.tsv, icons/ and summary.json
        OUT may name another JSONL file (server TSVs, summary.json and icons/ sit beside it)
    everfall-pak equipment find FILE [--number N] [--slot S] [--type T] [--text WORDS]
                                     [--weight-below N] [--weight-above N]
    everfall-pak equipment --help";

/// Write bytes to a temporary sibling and rename it over the target.
pub(crate) fn replace_file_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)?;
    }
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("file");
    let tmp = path.with_file_name(format!(".{name}.tmp"));
    fs::write(&tmp, bytes)?;
    catalogue::replace_file(&tmp, path)?;
    Ok(())
}

fn default_jsonl() -> PathBuf {
    let paths = paths::default_paths();
    paths.state.join("items").join("equipment.jsonl")
}

fn parse_build_args(args: &[String]) -> Result<(PathBuf, bool)> {
    let mut no_icons = false;
    let mut out: Option<String> = None;
    for arg in args {
        if arg == "--no-icons" {
            no_icons = true;
        } else if arg.starts_with('-') {
            return Err(Error::invalid(format!("unknown option: {arg}")));
        } else if out.is_some() {
            return Err(Error::invalid(USAGE));
        } else {
            out = Some(arg.clone());
        }
    }
    let jsonl = match out {
        None => default_jsonl(),
        Some(text) => {
            let path = PathBuf::from(&text);
            if path.is_dir() || text.ends_with('/') || text.ends_with('\\') {
                path.join("equipment.jsonl")
            } else {
                path
            }
        }
    };
    Ok((jsonl, no_icons))
}

fn print_report(report: &catalogue::BuildReport) {
    for warning in &report.warnings {
        eprintln!("warning: {warning}");
    }
    if report
        .warnings
        .iter()
        .any(|warning| warning.starts_with("measured item"))
    {
        eprintln!("warning: measured item numbers moved; all number_certain are false");
    }
    println!(
        "{} equipment rows -> {}",
        report.rows,
        report.jsonl.display()
    );
    for (category, count) in &report.categories {
        println!("  {category}: {count}");
    }
    for (slot, count) in &report.slots {
        println!("  slot {slot}: {count}");
    }
    let icons = &report.icons;
    if icons.skipped {
        println!(
            "icons: skipped ({} distinct textures referenced)",
            icons.total
        );
    } else {
        println!(
            "icons: {} written, {} missing, {} failed, {} bytes in {}",
            icons.written,
            icons.missing,
            icons.failed,
            icons.bytes,
            report
                .jsonl
                .parent()
                .map_or_else(|| PathBuf::from("icons"), |parent| parent.join("icons"))
                .display()
        );
    }
    println!("server items -> {}", report.tsv.display());
    println!("server perks -> {}", report.perks_tsv.display());
    println!("summary -> {}", report.summary.display());
}

fn build_command(args: &[String]) -> Result<i32> {
    let (jsonl, no_icons) = parse_build_args(args)?;
    let parent = jsonl
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    let tsv = parent.join("server-items.tsv");
    let perks_tsv = parent.join("server-perks.tsv");
    let summary = parent.join("summary.json");
    let icons_dir = parent.join("icons");
    let resolved = paths::default_paths();
    let parent_client = parent.join("client-numbers.json");
    let client_numbers = if parent_client.is_file() {
        parent_client
    } else {
        resolved.state.join("items").join("client-numbers.json")
    };
    let assets = paths::assets_dir(&resolved);
    let scan = tables::scan(&assets)?;
    let icon_mode = if no_icons {
        icons::IconMode::Skip
    } else {
        icons::IconMode::Write
    };
    let report = catalogue::build(
        &scan,
        &resolved.exe,
        catalogue::OutputFiles {
            jsonl: &jsonl,
            tsv: &tsv,
            perks_tsv: &perks_tsv,
            summary: &summary,
            icons_dir: &icons_dir,
            client_numbers: &client_numbers,
        },
        icon_mode,
    )?;
    print_report(&report);
    Ok(0)
}

/// Run the `equipment` command.
pub(crate) fn run(args: &[String]) -> i32 {
    if args.first().map(String::as_str) == Some("--help")
        || args.first().map(String::as_str) == Some("-h")
    {
        println!("{USAGE}");
        return 0;
    }
    let result = if args.first().map(String::as_str) == Some("find") {
        find::run(&args[1..])
    } else {
        build_command(args)
    };
    match result {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error}");
            1
        }
    }
}
