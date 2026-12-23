//! Byte searches and the text shapes the scanners look for.

use std::fmt::Write;

/// Every position where `needle` starts, overlaps included.
pub(crate) fn find_all<'a>(hay: &'a [u8], needle: &'a [u8]) -> impl Iterator<Item = usize> + 'a {
    let first = needle.first().copied();
    let mut from = 0;
    std::iter::from_fn(move || {
        let first = first?;
        loop {
            let at = from + hay.get(from..)?.iter().position(|&b| b == first)?;
            from = at + 1;
            if hay[at..].starts_with(needle) {
                return Some(at);
            }
        }
    })
}

pub(crate) fn contains(hay: &[u8], needle: &[u8]) -> bool {
    find_all(hay, needle).next().is_some()
}

/// Length of a dashed GUID, `8-4-4-4-12` hex digits.
pub(crate) const GUID_LEN: usize = 36;

/// Whether a dashed GUID starts at `at`.
pub(crate) fn guid_at(data: &[u8], at: usize) -> bool {
    data.get(at..at.saturating_add(GUID_LEN))
        .is_some_and(|text| {
            text.iter().enumerate().all(|(i, &b)| match i {
                8 | 13 | 18 | 23 => b == b'-',
                _ => b.is_ascii_hexdigit(),
            })
        })
}

/// Whether `{<guid>}` starts at `at`.
pub(crate) fn braced_guid_at(data: &[u8], at: usize) -> bool {
    data.get(at) == Some(&b'{')
        && guid_at(data, at + 1)
        && data.get(at + 1 + GUID_LEN) == Some(&b'}')
}

/// Latin-1 decoding: every byte is the code point of the same number.
pub(crate) fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| char::from(b)).collect()
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        // Writing to a `String` cannot fail.
        let _ = write!(out, "{b:02x}");
    }
    out
}

pub(crate) fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    let end = at.checked_add(4)?;
    Some(u32::from_le_bytes(data.get(at..end)?.try_into().ok()?))
}

pub(crate) fn i32_at(data: &[u8], at: usize) -> Option<i32> {
    u32_at(data, at).map(u32::cast_signed)
}

pub(crate) fn u64_at(data: &[u8], at: usize) -> Option<u64> {
    let end = at.checked_add(8)?;
    Some(u64::from_le_bytes(data.get(at..end)?.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_overlapping_matches_and_nothing_for_an_empty_needle() {
        assert_eq!(find_all(b"aaaa", b"aa").collect::<Vec<_>>(), [0, 1, 2]);
        assert_eq!(find_all(b"aaaa", b"").count(), 0);
        assert_eq!(find_all(b"ab", b"abc").count(), 0);
    }

    #[test]
    fn guid_shape() {
        let text = b"{0bcab3ac-6abb-4462-9253-44565e6bd8d8}";
        assert!(braced_guid_at(text, 0));
        assert!(guid_at(text, 1));
        assert!(!guid_at(text, 2));
        assert!(!braced_guid_at(&text[..37], 0));
        assert!(!guid_at(text, usize::MAX));
    }

    #[test]
    fn integers_past_the_end_are_none() {
        assert_eq!(u32_at(&[1, 0, 0, 0], 0), Some(1));
        assert_eq!(u32_at(&[1, 0, 0], 0), None);
        assert_eq!(u64_at(&[0; 8], usize::MAX), None);
    }
}
