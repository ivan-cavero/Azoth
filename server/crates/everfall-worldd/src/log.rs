//! Wall-clock timestamped operator log.

use std::fmt::Arguments;

/// Print one timestamped line.
pub(crate) fn log(args: Arguments<'_>) {
    println!("[{}] {args}", stamp());
}

/// Timestamp for every log line.
pub(crate) fn stamp() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_else(|_| String::from("(no-clock)"))
}
