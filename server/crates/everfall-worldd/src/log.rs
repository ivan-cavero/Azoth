//! Wall-clock timestamped operator log.

use std::fmt::Arguments;
use std::net::SocketAddr;

/// Print one timestamped line.
pub(crate) fn log(args: Arguments<'_>) {
    println!("[{}] {args}", stamp());
}

/// Print one timestamped line tagged with its peer address.
pub(crate) fn log_peer(peer: SocketAddr, args: Arguments<'_>) {
    println!("[{}] {args} (peer {peer})", stamp());
}

/// Timestamp for every log line.
pub(crate) fn stamp() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_else(|_| String::from("(no-clock)"))
}
