//! Everfall's internal website: progress, activity, dictionary, records and one search.
//! It reads the repository as it is on the disk, writes nothing, and answers only to this
//! computer.

mod activity;
mod api;
mod archive;
mod calendar;
mod desk;
mod dictionary;
mod entries;
mod equipment;
mod git;
mod html;
mod http;
mod index;
mod items;
mod library;
mod map_index;
mod map_page;
mod markdown;
mod names;
mod page;
mod pictures;
mod progress;
mod record;
mod records;
mod search;
mod site;
mod stability;

use site::Site;
use std::{
    env,
    fmt::{self, Display, Formatter},
    net::{Ipv4Addr, TcpListener},
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
    thread,
    time::Instant,
};

/// Away from the game, the gateway, the world server and Caddy.
const PORT: u16 = 8095;

/// Why something could not be done, in words for a person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Failure(String);

impl Failure {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl Display for Failure {
    fn fmt(&self, out: &mut Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            eprintln!("{failure}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Failure> {
    let port = port_from(env::args().skip(1))?;
    let started = Instant::now();
    let root = repository()?;
    // Only this computer can reach it.
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
        .map_err(|error| Failure::new(format!("cannot listen on port {port}: {error}")))?;
    let site = Arc::new(Site::open(root)?);
    println!(
        "http://127.0.0.1:{port}/ is ready ({} ms). Ctrl+C stops it.",
        started.elapsed().as_millis()
    );
    for stream in listener.incoming().flatten() {
        let site = Arc::clone(&site);
        // A browser that closes early is not worth a message.
        thread::spawn(move || http::serve(&stream, port, |request| site.answer(request)).ok());
    }
    Ok(())
}

fn port_from(mut arguments: impl Iterator<Item = String>) -> Result<u16, Failure> {
    const USAGE: &str = "usage: everfall-intranet [--port NUMBER]";
    match (arguments.next().as_deref(), arguments.next()) {
        (None, _) => Ok(PORT),
        (Some("--port"), Some(number)) => number
            .parse()
            .map_err(|_| Failure::new(format!("{number} is not a port\n{USAGE}"))),
        _ => Err(Failure::new(USAGE)),
    }
}

/// The repository around the current folder, or around the program itself.
fn repository() -> Result<PathBuf, Failure> {
    let is_repository = |folder: &Path| folder.join("research/KNOWLEDGE.md").is_file();
    [env::current_dir(), env::current_exe()]
        .into_iter()
        .flatten()
        .find_map(|start| {
            start
                .ancestors()
                .find(|folder| is_repository(folder))
                .map(Path::to_owned)
        })
        .ok_or_else(|| Failure::new("start it inside the Everfall repository"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_port_can_be_chosen() {
        let port = |words: &[&str]| port_from(words.iter().map(|word| (*word).to_owned()));
        assert_eq!(port(&[]), Ok(PORT));
        assert_eq!(port(&["--port", "9001"]), Ok(9001));
        for wrong in [
            &["--port"][..],
            &["--port", "x"],
            &["--port", "70000"],
            &["9001"],
        ] {
            assert!(port(wrong).is_err(), "{wrong:?}");
        }
    }
}
