//! Wall-clock timestamped operator log.

use std::fmt::{Arguments, Write as _};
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

pub(crate) fn actor_guid_hex(actor: [u8; 16]) -> String {
    let mut out = String::with_capacity(32);
    for byte in actor {
        write!(out, "{byte:02x}").expect("writing into a String cannot fail");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actor_guid_formats_as_lowercase_32_hex() {
        assert_eq!(
            actor_guid_hex([
                0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd,
                0xee, 0xff,
            ]),
            "00112233445566778899aabbccddeeff"
        );
    }
}
