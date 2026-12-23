//! Fixtures shared by the `rep` unit tests.

/// The real captured `SM_CONNECT_REQUEST`, envelope sequence 2
/// (`.azoth/logs/world.log`, client build `1.400.6031.6004151`).
pub(super) const CONNECT_REQUEST: &str =
    "80010002a00005030000ffff0000000501880006ffff000000050101880002ffff2006";

pub(super) fn hex_bytes(hex: &str) -> Vec<u8> {
    (0..hex.len() / 2)
        .map(|index| {
            u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).expect("hex digit pair")
        })
        .collect()
}
