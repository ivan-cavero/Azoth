//! The text log of `everfall-worldd`: `[stamp] text`, one line per event.
//!
//! It holds bytes for one thing only: a channel-1 input record, as
//! `input: payload ... hex=` (the whole record payload, container head
//! included), and only the first time a (length, marker, samples) shape
//! appears. No other record's type or body is logged.

use super::from_hex;
use crate::error::{Error, Result};

const PAYLOAD: &str = "] input: payload channel=1 ";

/// Whether this is a server text log and not a JSON `app-data` one.
pub(crate) fn matches(log: &str) -> bool {
    !log.contains("\"app-data\"")
        && log.lines().any(|line| {
            line.starts_with('[')
                && ["] input: ", "] inbound datagram", "] application data: "]
                    .iter()
                    .any(|mark| line.contains(mark))
        })
}

/// What a tool that needs every record's type says instead of guessing.
pub(crate) fn no_types(tool: &str) -> Error {
    Error::new(format!(
        "{tool} cannot read an everfall-worldd log: it does not say which wire type each \
         inbound record has. It would need one line per record, such as \
         `[stamp] inbound record: channel=C type=0xT len=N`"
    ))
}

/// What a tool says when it wants bytes of a type the server never prints.
pub(crate) fn no_bytes(wire: u64) -> Error {
    Error::new(format!(
        "an everfall-worldd log holds no bytes of type {wire:#x}, only of the channel-1 input \
         stream. It would need one line per record, such as \
         `[stamp] inbound record: channel=C type=0xT len=N hex=<whole payload>`"
    ))
}

/// The logged input payloads, and how many lines were cut and left out.
pub(crate) struct Payloads {
    /// Time stamp cut to whole seconds, as segment plans write it, and payload.
    pub(crate) whole: Vec<(String, Vec<u8>)>,
    pub(crate) cut: usize,
}

pub(crate) fn input_payloads(log: &str) -> Result<Payloads> {
    let mut found = Payloads {
        whole: Vec::new(),
        cut: 0,
    };
    for line in log.lines().filter(|l| l.contains(PAYLOAD)) {
        if line.contains(" truncated=true ") {
            found.cut += 1;
            continue;
        }
        let Some(read) = payload(line) else {
            return Err(Error::new(format!("unreadable input payload line: {line}")));
        };
        found.whole.push(read);
    }
    Ok(found)
}

fn payload(line: &str) -> Option<(String, Vec<u8>)> {
    // `2026-12-23T22:19:40`: the server adds a fraction, which would sort before
    // the `Z` of a plan's whole seconds and push the record out of its window.
    let seconds = line.strip_prefix('[')?.get(..19)?;
    let (_, rest) = line.split_once(" hex=")?;
    let bytes = from_hex(rest.split(' ').next()?)?;
    Some((format!("{seconds}Z"), bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: &str = "[2026-12-23T22:32:46.5Z] input: payload channel=1 type=0x635 \
                        state=idle len=2 hex=0a0b (peer 127.0.0.1:27000)";

    #[test]
    fn reads_whole_payloads_and_counts_cut_ones() {
        let cut = "[2026-12-23T22:32:47Z] input: payload channel=1 type=0x635 state=moving \
                   len=1025 shown=1024 truncated=true hex=0a";
        let found = input_payloads(&[LINE, cut].join("\n")).expect("reads");
        assert_eq!(
            found.whole,
            [("2026-12-23T22:32:46Z".to_owned(), vec![10, 11])]
        );
        assert_eq!(found.cut, 1);
        assert!(input_payloads(&LINE.replace("0a0b", "0a0")).is_err());
    }

    #[test]
    fn tells_the_two_log_kinds_apart() {
        assert!(matches(LINE));
        assert!(matches(
            "[t] inbound datagram: envelope 1, lz4, 1 record(s)"
        ));
        assert!(!matches("[rep] {\"event\": \"app-data\"}"));
        assert!(!matches("nothing"));
    }
}
