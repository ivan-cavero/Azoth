//! everfall-pak: read, decode and write New World PAK entries and UI assets.
//!
//! One binary with a module per format: pak-read (methods 0, 8 and Oodle
//! Kraken 15), pak-index (central-directory scan, summary, stats, find),
//! pakwrite (verified method-0/8 patch PAK), datasheet, dds (BC1-BC5/BC7 to
//! PNG), luac (Lua 5.1 disassembler), uicanvas (`ObjectStream` IR), uiassets,
//! lyshine (HTML preview and named-field edits) and input-contract.

use std::process::ExitCode;

mod base64;
mod crc32;
mod datasheet;
mod dds;
mod dds_tables;
mod equipment;
mod error;
mod inflate;
mod input_contract;
mod kraken;
mod luac;
mod lyshine;
mod pakindex;
mod pakread;
mod pakwrite;
mod paths;
mod png;
mod pyjson;
mod terrain;
#[cfg(test)]
mod testutil;
mod uiassets;
mod uicanvas;
mod util;
mod weaponanims;
mod zip;

const USAGE: &str = r"Usage: everfall-pak <command> ...

Commands:
  pak-read         read/info/selftest one PAK entry (methods 0, 8, 15)
  pak-index        build/stats/find/selftest from central directories
  pakwrite         make/selftest one-entry patch PAKs
  datasheet        parse a .datasheet file or pak|entry
  dds              decode a UI DDS texture to PNG
  luac             read/dis/strings a LyShine Lua 5.1 dump
  uicanvas         read/roundtrip an AZ ObjectStream canvas
  uiassets         build/selftest the LyShine UI inventory
  lyshine          render/set/patch a LyShine UI canvas
  input-contract   derive and check the client input contract
  terrain          write the open world's ground heights for the server
  equipment        write the equippable item catalogue, summary and icons
  weapon-anims     write the per-weapon Mannequin fragment catalogue";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first().map(String::as_str) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let rest = &args[1..];
    let code = match command {
        "pak-read" => pakread::run(rest),
        "pak-index" => pakindex::run(rest),
        "pakwrite" => pakwrite::run(rest),
        "datasheet" => datasheet::run(rest),
        "dds" => dds::run(rest),
        "luac" => luac::run(rest),
        "uicanvas" => uicanvas::run(rest),
        "uiassets" => uiassets::run(rest),
        "lyshine" => lyshine::run(rest),
        "input-contract" => input_contract::run(rest),
        "terrain" => terrain::run(rest),
        "equipment" => equipment::run(rest),
        "weapon-anims" => weaponanims::run(rest),
        "help" | "-h" | "--help" => {
            println!("{USAGE}");
            0
        }
        _ => {
            eprintln!("{USAGE}");
            2
        }
    };
    ExitCode::from(code as u8)
}
