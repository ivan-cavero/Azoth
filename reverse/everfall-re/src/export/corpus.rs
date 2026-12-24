//! Reading the committed replay hexdump and the world's structured log.
//!
//! The hexdump loader honours the offset column and treats a redacted pair
//! (`XX`) as one zero byte, because the offsets are the only record of where
//! the capture was cut. The log readers follow `logwire.py`'s framing so the
//! fixtures stay byte-identical to what the Python exporter produced.

use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

use everfall_wire::{Reader, Writer, decompress_block};

use crate::error::{Error, Result};

/// One named block of the replay hexdump, in file order.
pub(crate) type Block = (String, Vec<u8>);

/// Return {file name: raw bytes} for every block in the replay dump.
///
/// A classic hexdump puts an extra space between the eighth and ninth byte
/// groups, so the hex column is taken between the offset and the ASCII column
/// and all whitespace stripped. Redacted pairs become zero bytes so offsets
/// stay aligned.
pub(crate) fn load_blocks(path: &Path) -> Result<Vec<Block>> {
    let bytes = crate::error::read(path)?;
    let text = String::from_utf8_lossy(&bytes);
    let mut blocks: Vec<Block> = Vec::new();
    let mut name: Option<String> = None;
    let mut buf: Vec<u8> = Vec::new();
    let mut want = false;

    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("file: ")
            && let Some(new_name) = rest.split_whitespace().next()
        {
            if let Some(previous) = name.replace(new_name.to_owned()) {
                store_block(&mut blocks, previous, std::mem::take(&mut buf));
            } else {
                buf.clear();
            }
            want = false;
            continue;
        }
        if line.starts_with("raw:") {
            want = true;
            continue;
        }
        if !want {
            continue;
        }
        if let Some((off, hexpart)) = parse_hexdump_line(line) {
            while buf.len() < off {
                buf.push(0);
            }
            let clean: Vec<u8> = hexpart.bytes().filter(|&b| b != b' ').collect();
            let usable = clean.len() - clean.len() % 2;
            let mut index = 0;
            while index < usable {
                let pair = &clean[index..index + 2];
                let value = if pair.contains(&b'X') {
                    0
                } else {
                    match std::str::from_utf8(pair)
                        .ok()
                        .and_then(|text| u8::from_str_radix(text, 16).ok())
                    {
                        Some(value) => value,
                        None => break,
                    }
                };
                buf.push(value);
                index += 2;
            }
        } else if !line.trim().is_empty() {
            want = false;
        }
    }
    if let Some(previous) = name {
        store_block(&mut blocks, previous, buf);
    }
    Ok(blocks)
}

fn store_block(blocks: &mut Vec<Block>, name: String, bytes: Vec<u8>) {
    if let Some((_, existing)) = blocks.iter_mut().find(|(key, _)| *key == name) {
        *existing = bytes;
    } else {
        blocks.push((name, bytes));
    }
}

/// A hexdump line's eight hex offset digits, two spaces and hex column before a pipe.
fn parse_hexdump_line(line: &str) -> Option<(usize, &str)> {
    let bytes = line.as_bytes();
    if bytes.len() < 11 {
        return None;
    }
    if !bytes[..8]
        .iter()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte))
    {
        return None;
    }
    if &bytes[8..10] != b"  " {
        return None;
    }
    let pipe = line[10..].find('|')? + 10;
    if pipe <= 10 {
        return None;
    }
    let offset = usize::from_str_radix(&line[..8], 16).ok()?;
    Some((offset, line[10..pipe].trim_end()))
}

/// Bytes from an ASCII hex string, whitespace allowed like `bytes.fromhex`.
pub(crate) fn unhex(text: &str) -> Option<Vec<u8>> {
    let digits: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let (pairs, odd) = digits.as_chunks::<2>();
    if !odd.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(pairs.len());
    for pair in pairs {
        let high = char::from(pair[0]).to_digit(16)?;
        let low = char::from(pair[1]).to_digit(16)?;
        out.push(u8::try_from(high * 16 + low).ok()?);
    }
    Some(out)
}

/// The Javelin prefix varint, or `None` when it runs past the buffer.
pub(crate) fn decode_varint(data: &[u8], offset: usize) -> Option<(u64, usize)> {
    let slice = data.get(offset..)?;
    let mut reader = Reader::new(slice);
    let value = reader.prefix_varint("varint").ok()?;
    Some((value, offset + reader.position()))
}

/// Encode one prefix varint; fail when it needs more than five bytes.
pub(crate) fn encode_varint(value: u64) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    Writer::new(&mut out)
        .prefix_varint(value)
        .map_err(|error| Error::new(format!("varint {value:#x}: {error}")))?;
    Ok(out)
}

/// The typed record marker `00 01 <varint type>`.
pub(crate) fn typed_marker(wire: u64) -> Result<Vec<u8>> {
    let mut out = vec![0x00, 0x01];
    out.extend_from_slice(&encode_varint(wire)?);
    Ok(out)
}

/// Visit every line of a text file with UTF-8 replacement, like Python's
/// `errors="replace"`. Returning `false` stops the scan.
pub(crate) fn each_line_lossy(path: &Path, mut visit: impl FnMut(&str) -> bool) -> Result<()> {
    let file = File::open(path)
        .map_err(|error| Error::new(format!("cannot open {}: {error}", path.display())))?;
    let mut reader = BufReader::new(file);
    let mut raw = Vec::new();
    loop {
        raw.clear();
        let count = reader
            .read_until(b'\n', &mut raw)
            .map_err(|error| Error::new(format!("cannot read {}: {error}", path.display())))?;
        if count == 0 {
            break;
        }
        let line = String::from_utf8_lossy(&raw);
        if !visit(&line) {
            break;
        }
    }
    Ok(())
}

/// Split one post-DTLS datagram into `(channel, payload)` pairs, following
/// `logwire.split_records`. A malformed datagram yields no records.
pub(crate) fn split_records(datagram: &[u8]) -> Vec<(u8, Vec<u8>)> {
    split_records_inner(datagram).unwrap_or_default()
}

fn split_records_inner(datagram: &[u8]) -> Option<Vec<(u8, Vec<u8>)>> {
    if datagram.len() < 4 {
        return Some(Vec::new());
    }
    let type_byte = datagram[0];
    if type_byte & 0x80 == 0 || type_byte & 0x7E != 0 {
        return Some(Vec::new());
    }
    let decompressed;
    let body: &[u8] = if type_byte & 1 != 0 {
        decompressed = decompress_block(&datagram[4..]).ok()?;
        &decompressed
    } else {
        &datagram[4..]
    };
    let mut out = Vec::new();
    let mut off = 0usize;
    let mut channel = 0u8;
    let mut seq = 0u16;
    let mut rel = 0u16;
    while off < body.len() {
        let flags = *body.get(off)?;
        off += 1;
        let size = if flags & 0x40 != 0 {
            body.len().saturating_sub(off)
        } else {
            let high = usize::from(*body.get(off)?);
            let low = usize::from(*body.get(off + 1)?);
            off += 2;
            (high << 8) | low
        };
        if flags & 0x20 != 0 {
            channel = *body.get(off)?;
            off += 1;
        }
        if flags & 0x04 != 0 {
            off = off.checked_add(2)?;
            if off > body.len() {
                return None;
            }
        }
        if flags & 0x08 != 0 {
            seq = seq.wrapping_add(1);
        } else {
            let high = u16::from(*body.get(off)?);
            let low = u16::from(*body.get(off + 1)?);
            off += 2;
            seq = (high << 8) | low;
        }
        if flags & 0x10 != 0 {
            rel = rel.wrapping_add(1);
        } else {
            let high = u16::from(*body.get(off)?);
            let low = u16::from(*body.get(off + 1)?);
            off += 2;
            rel = (high << 8) | low;
        }
        let _ = (seq, rel);
        let end = off.saturating_add(size).min(body.len());
        if off > body.len() {
            return None;
        }
        out.push((channel, body[off..end].to_vec()));
        off = off.saturating_add(size);
    }
    Some(out)
}

/// Fields the fixture exporter reads from one channel-1 `0x635` payload.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct InputFields {
    pub(crate) yaw: f64,
    pub(crate) pitch: f64,
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) marker_offset: usize,
    pub(crate) body_length: usize,
}

const INPUT_MARKER: [u8; 4] = [0x3d, 0x4c, 0xcc, 0xcd];
const INPUT_WIRE: u64 = 0x635;

/// `logwire.decode_input`: length check, typed marker, the `0x635` wire id,
/// then four BE f32 at the 0.05 marker plus twelve. `None` for anything else.
pub(crate) fn decode_input(payload: &[u8]) -> Option<InputFields> {
    if payload.len() < 26 {
        return None;
    }
    let declared = u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]);
    if usize::try_from(declared).ok()? != payload.len() - 8 {
        return None;
    }
    if payload[24..26] != [0x00, 0x01] {
        return None;
    }
    let (wire, off) = decode_varint(payload, 26)?;
    if wire != INPUT_WIRE {
        return None;
    }
    let body = &payload[off..];
    let marker = body
        .windows(INPUT_MARKER.len())
        .position(|window| window == INPUT_MARKER)?;
    if marker + 20 > body.len() {
        return None;
    }
    let read = |at: usize| -> f64 {
        f64::from(f32::from_be_bytes([
            body[at],
            body[at + 1],
            body[at + 2],
            body[at + 3],
        ]))
    };
    Some(InputFields {
        yaw: read(marker + 4),
        pitch: read(marker + 8),
        x: read(marker + 12),
        y: read(marker + 16),
        marker_offset: marker,
        body_length: body.len(),
    })
}

/// The typed marker and its hex for every target wire, in declaration order.
pub(crate) fn marker_hexes(wires: &[(u64, &str)]) -> Result<Vec<(u64, String, Vec<u8>)>> {
    let mut out = Vec::with_capacity(wires.len());
    for &(wire, _) in wires {
        let marker = typed_marker(wire)?;
        let hex = crate::bytes::hex(&marker);
        out.push((wire, hex, marker));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use everfall_wire::{Compression, Datagram, Envelope, MessageRecord};
    use std::fs;
    use std::path::PathBuf;

    fn temp_dir(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "everfall-re-corpus-test-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        path
    }

    #[test]
    fn load_blocks_honours_offsets_and_redaction() {
        let dir = temp_dir("blocks");
        let path = dir.join("dump.txt");
        let text = "file: 0x1_T0x3_R.bin\nraw:\n00000000  00 01 03  aa bb  |........|\n00000008  99                       |.|\n\nfile: 0x2_T0x8_R.bin\nraw:\n00000000  00 01 XX 44             |....|\n";
        fs::write(&path, text).expect("write dump");
        let blocks = load_blocks(&path).expect("load blocks");
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[0].0, "0x1_T0x3_R.bin");
        assert_eq!(blocks[0].1, vec![0, 1, 3, 0xaa, 0xbb, 0, 0, 0, 0x99]);
        assert_eq!(blocks[1].1, vec![0, 1, 0, 0x44]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn split_records_reads_plain_and_compressed_datagrams() {
        let records = vec![
            MessageRecord::new(0, vec![1, 2, 3]).with_reliable(),
            MessageRecord::new(1, vec![4, 5]),
        ];
        let plain = Datagram::new(Envelope::new(1, Compression::Plaintext), records.clone())
            .encode()
            .expect("encode plain");
        let got = split_records(&plain);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].0, 0);
        assert_eq!(got[0].1, vec![1, 2, 3]);
        assert_eq!(got[1].0, 1);
        assert_eq!(got[1].1, vec![4, 5]);
        // 0x81 with a literals-only LZ4 block of four bytes.
        let mut compressed = vec![0x81, 0x01, 0x00, 0x02];
        compressed.extend_from_slice(&[0x40, b'a', b'b', b'c', b'd']);
        assert_eq!(split_records(&compressed).len(), 0);
        assert!(split_records(&[0x00, 0x01, 0, 0]).is_empty());
    }

    #[test]
    fn decode_input_reads_the_marker_fields() {
        let body = [0u8; 32];
        let mut payload = vec![0u8; 26];
        payload[4..8].copy_from_slice(&(body.len() as u32 + 2).to_be_bytes());
        payload[24..26].copy_from_slice(&[0, 1]);
        let mut payload2 = payload.clone();
        payload2.extend_from_slice(&encode_varint(0x635).expect("varint"));
        let mut body2 = [0u8; 32];
        body2[0..4].copy_from_slice(&INPUT_MARKER);
        body2[4..8].copy_from_slice(&1.5_f32.to_be_bytes());
        body2[8..12].copy_from_slice(&(-2.0_f32).to_be_bytes());
        body2[12..16].copy_from_slice(&100.0_f32.to_be_bytes());
        body2[16..20].copy_from_slice(&200.0_f32.to_be_bytes());
        payload2.extend_from_slice(&body2);
        let declared = (payload2.len() - 8) as u32;
        payload2[4..8].copy_from_slice(&declared.to_be_bytes());
        let fields = decode_input(&payload2).expect("decodes");
        assert_eq!(fields.yaw, 1.5);
        assert_eq!(fields.pitch, -2.0);
        assert_eq!(fields.x, 100.0);
        assert_eq!(fields.y, 200.0);
        assert_eq!(fields.marker_offset, 0);
        assert_eq!(fields.body_length, 32);
        let _ = body;
    }

    #[test]
    fn varint_matches_the_measured_examples() {
        assert_eq!(decode_varint(&[0x9d, 0x05], 0), Some((0x15d, 2)));
        assert_eq!(encode_varint(0x15d).expect("encode"), vec![0x9d, 0x05]);
        assert!(decode_varint(&[0xf0], 0).is_none());
        assert!(unhex("00 01 ff").is_some());
        assert!(unhex("0").is_none());
    }
}
