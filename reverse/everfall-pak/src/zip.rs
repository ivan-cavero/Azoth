//! Minimal ZIP/PAK central-directory reader and one-entry patch writer.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use crate::crc32;
use crate::error::{Error, Result};
use crate::inflate::deflate_stored;

const EOCD_SIGNATURE: u32 = 0x0605_4b50;
const CENTRAL_SIGNATURE: u32 = 0x0201_4b50;
const LOCAL_SIGNATURE: u32 = 0x0403_4b50;
const EOCD_MIN: usize = 22;
const MAX_COMMENT: usize = 65_535;

/// One entry from a PAK central directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ZipEntry {
    /// Entry path as stored in the archive.
    pub(crate) name: String,
    /// Compression method (0, 8 or 15 in New World PAKs).
    pub(crate) method: u16,
    /// General-purpose flags.
    pub(crate) flags: u16,
    /// CRC-32 of the uncompressed bytes.
    pub(crate) crc: u32,
    /// Compressed size.
    pub(crate) csize: u64,
    /// Uncompressed size.
    pub(crate) usize: u64,
    /// Local-header offset.
    pub(crate) header_offset: u64,
}

// CP437 high half, matching Python's zipfile default filename decoding.
const CP437_HIGH: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{00a0}";

fn le_u16(data: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([data[offset], data[offset + 1]])
}

fn le_u32(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ])
}

fn le_u64(data: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
        data[offset + 4],
        data[offset + 5],
        data[offset + 6],
        data[offset + 7],
    ])
}

fn decode_name(bytes: &[u8], flags: u16) -> Result<String> {
    if flags & 0x0800 != 0 {
        return String::from_utf8(bytes.to_vec())
            .map_err(|_| Error::invalid("zip entry name is not valid UTF-8"));
    }
    let mut out = String::with_capacity(bytes.len());
    for &byte in bytes {
        if byte < 0x80 {
            out.push(char::from(byte));
        } else {
            let index = usize::from(byte - 0x80);
            let ch = CP437_HIGH
                .chars()
                .nth(index)
                .ok_or_else(|| Error::invalid("invalid CP437 zip entry name"))?;
            out.push(ch);
        }
    }
    Ok(out)
}

fn parse_extra(extra: &[u8], entry: &mut ZipEntry) -> Result<()> {
    let mut pos = 0usize;
    while pos + 4 <= extra.len() {
        let id = le_u16(extra, pos);
        let size = usize::from(le_u16(extra, pos + 2));
        let start = pos + 4;
        let end = start + size;
        if end > extra.len() {
            return Err(Error::invalid("truncated zip extra field"));
        }
        if id == 0x0001 {
            let mut cursor = start;
            if entry.usize == 0xffff_ffff {
                if cursor + 8 > end {
                    return Err(Error::invalid("truncated zip64 entry size"));
                }
                entry.usize = le_u64(extra, cursor);
                cursor += 8;
            }
            if entry.csize == 0xffff_ffff {
                if cursor + 8 > end {
                    return Err(Error::invalid("truncated zip64 entry compressed size"));
                }
                entry.csize = le_u64(extra, cursor);
                cursor += 8;
            }
            if entry.header_offset == 0xffff_ffff {
                if cursor + 8 > end {
                    return Err(Error::invalid("truncated zip64 entry offset"));
                }
                entry.header_offset = le_u64(extra, cursor);
            }
        }
        pos = end;
    }
    Ok(())
}

fn parse_central_directory(directory: &[u8], count: u64) -> Result<Vec<ZipEntry>> {
    let capacity = usize::try_from(count)
        .unwrap_or(usize::MAX)
        .min(directory.len() / 46);
    let mut entries = Vec::with_capacity(capacity);
    let mut pos = 0usize;
    for _ in 0..count {
        if pos + 46 > directory.len() {
            return Err(Error::invalid("truncated zip central directory"));
        }
        if le_u32(directory, pos) != CENTRAL_SIGNATURE {
            return Err(Error::invalid("bad zip central-directory signature"));
        }
        let flags = le_u16(directory, pos + 8);
        let method = le_u16(directory, pos + 10);
        let crc = le_u32(directory, pos + 16);
        let csize = u64::from(le_u32(directory, pos + 20));
        let usize = u64::from(le_u32(directory, pos + 24));
        let name_len = usize::from(le_u16(directory, pos + 28));
        let extra_len = usize::from(le_u16(directory, pos + 30));
        let comment_len = usize::from(le_u16(directory, pos + 32));
        let header_offset = u64::from(le_u32(directory, pos + 42));
        let name_start = pos + 46;
        let name_end = name_start + name_len;
        let extra_end = name_end + extra_len;
        let entry_end = extra_end + comment_len;
        if entry_end > directory.len() {
            return Err(Error::invalid("truncated zip central-directory entry"));
        }
        let name = decode_name(&directory[name_start..name_end], flags)?;
        let mut entry = ZipEntry {
            name,
            method,
            flags,
            crc,
            csize,
            usize,
            header_offset,
        };
        parse_extra(&directory[name_end..extra_end], &mut entry)?;
        entries.push(entry);
        pos = entry_end;
    }
    Ok(entries)
}

fn zip64_central_directory(
    file: &mut File,
    length: u64,
    tail: &[u8],
    eocd_offset: usize,
    entries_total: u16,
    cd_size: u64,
    cd_offset: u64,
) -> Result<(u64, u64, u64)> {
    let mut count = u64::from(entries_total);
    let mut cd_size = cd_size;
    let mut cd_offset = cd_offset;
    if entries_total == 0xffff || cd_size == 0xffff_ffff || cd_offset == 0xffff_ffff {
        // A 65535-entry classic archive and a ZIP64 marker look alike; only
        // parse ZIP64 when the locator record is actually present.
        let absolute_eocd = length - (tail.len() - eocd_offset) as u64;
        let mut zip64 = None;
        if let Some(locator_offset) = absolute_eocd.checked_sub(20) {
            let mut locator = [0u8; 20];
            file.seek(SeekFrom::Start(locator_offset))?;
            if file.read_exact(&mut locator).is_ok() && le_u32(&locator, 0) == 0x0706_4b50 {
                let zip64_offset = le_u64(&locator, 8);
                let mut record = [0u8; 64];
                file.seek(SeekFrom::Start(zip64_offset))?;
                if file.read_exact(&mut record).is_ok() && le_u32(&record, 0) == 0x0606_4b50 {
                    let entries_disk = le_u64(&record, 32);
                    let entries_total = le_u64(&record, 40);
                    if entries_disk != entries_total {
                        return Err(Error::invalid(
                            "multi-disk zip64 archives are not supported",
                        ));
                    }
                    zip64 = Some((entries_total, le_u64(&record, 48), le_u64(&record, 56)));
                }
            }
        }
        if let Some((zip_count, zip_cd_size, zip_cd_offset)) = zip64 {
            count = zip_count;
            cd_size = zip_cd_size;
            cd_offset = zip_cd_offset;
        } else if cd_size == 0xffff_ffff || cd_offset == 0xffff_ffff {
            return Err(Error::invalid(
                "missing zip64 end-of-central-directory locator",
            ));
        }
    }
    Ok((count, cd_size, cd_offset))
}

/// Read every entry in a ZIP/PAK central directory.
pub(crate) fn read_central_directory(path: &Path) -> Result<Vec<ZipEntry>> {
    let mut file = File::open(path)?;
    let length = file.metadata()?.len();
    let tail_len = usize::try_from(length.min((EOCD_MIN + MAX_COMMENT) as u64))
        .map_err(|_| Error::invalid("zip file too large"))?;
    file.seek(SeekFrom::Start(length - tail_len as u64))?;
    let mut tail = vec![0u8; tail_len];
    file.read_exact(&mut tail)?;
    let eocd_offset = tail
        .windows(4)
        .enumerate()
        .rev()
        .find_map(|(offset, window)| {
            (le_u32(window, 0) == EOCD_SIGNATURE
                && offset + EOCD_MIN <= tail.len()
                && offset + EOCD_MIN + usize::from(le_u16(&tail, offset + 20)) == tail.len())
            .then_some(offset)
        })
        .ok_or_else(|| Error::invalid(format!("not a zip archive: {}", path.display())))?;
    let disk = le_u16(&tail, eocd_offset + 4);
    let cd_disk = le_u16(&tail, eocd_offset + 6);
    let entries_on_disk = le_u16(&tail, eocd_offset + 8);
    let entries_total = le_u16(&tail, eocd_offset + 10);
    let cd_size = u64::from(le_u32(&tail, eocd_offset + 12));
    let cd_offset = u64::from(le_u32(&tail, eocd_offset + 16));
    let comment_len = usize::from(le_u16(&tail, eocd_offset + 20));
    if eocd_offset + EOCD_MIN + comment_len > tail.len() {
        return Err(Error::invalid("truncated zip archive comment"));
    }
    if disk != 0 || cd_disk != 0 || entries_on_disk != entries_total {
        return Err(Error::invalid("multi-disk zip archives are not supported"));
    }
    let (count, cd_size, cd_offset) = zip64_central_directory(
        &mut file,
        length,
        &tail,
        eocd_offset,
        entries_total,
        cd_size,
        cd_offset,
    )?;
    let end = cd_offset
        .checked_add(cd_size)
        .ok_or_else(|| Error::invalid("central directory offset overflow"))?;
    if end > length {
        return Err(Error::invalid("central directory runs past end of file"));
    }
    let cd_len =
        usize::try_from(cd_size).map_err(|_| Error::invalid("central directory too large"))?;
    let mut directory = vec![0u8; cd_len];
    file.seek(SeekFrom::Start(cd_offset))?;
    file.read_exact(&mut directory)?;
    parse_central_directory(&directory, count)
}

/// Find an entry by exact name; duplicates resolve to the last one as in zipfile.
pub(crate) fn find_entry<'a>(entries: &'a [ZipEntry], name: &str) -> Option<&'a ZipEntry> {
    entries.iter().rev().find(|entry| entry.name == name)
}

/// Read the compressed payload of one entry from its local header.
pub(crate) fn read_payload(path: &Path, entry: &ZipEntry) -> Result<Vec<u8>> {
    let mut file = File::open(path)?;
    let length = file.metadata()?.len();
    file.seek(SeekFrom::Start(entry.header_offset))?;
    let mut header = [0u8; 30];
    file.read_exact(&mut header)?;
    if le_u32(&header, 0) != LOCAL_SIGNATURE {
        return Err(Error::invalid("bad zip local header"));
    }
    let name_len = u64::from(le_u16(&header, 26));
    let extra_len = u64::from(le_u16(&header, 28));
    let payload_offset = entry
        .header_offset
        .checked_add(30)
        .and_then(|value| value.checked_add(name_len))
        .and_then(|value| value.checked_add(extra_len))
        .ok_or_else(|| Error::invalid("zip local header offset overflow"))?;
    let end = payload_offset
        .checked_add(entry.csize)
        .ok_or_else(|| Error::invalid("zip entry payload offset overflow"))?;
    if end > length {
        return Err(Error::invalid("zip entry payload runs past end of file"));
    }
    let size = usize::try_from(entry.csize).map_err(|_| Error::invalid("zip entry too large"))?;
    file.seek(SeekFrom::Start(payload_offset))?;
    let mut payload = vec![0u8; size];
    file.read_exact(&mut payload)?;
    Ok(payload)
}

fn push_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn push_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// Write a one-entry patch PAK with method 0 (stored) or method 8 (stored deflate).
pub(crate) fn write_one_entry(path: &Path, name: &str, data: &[u8], method: u16) -> Result<()> {
    let payload = match method {
        0 => data.to_vec(),
        8 => deflate_stored(data),
        _ => {
            return Err(Error::invalid(format!(
                "method {method} not supported for writing"
            )));
        }
    };
    let flags = if name.is_ascii() { 0u16 } else { 0x0800u16 };
    let name_bytes = name.as_bytes();
    let name_len =
        u16::try_from(name_bytes.len()).map_err(|_| Error::invalid("entry name too long"))?;
    let crc = crc32::checksum(data);
    let csize =
        u32::try_from(payload.len()).map_err(|_| Error::invalid("compressed data too large"))?;
    let usize = u32::try_from(data.len()).map_err(|_| Error::invalid("entry data too large"))?;
    let mut archive = Vec::with_capacity(payload.len() + name_bytes.len() * 2 + 128);
    push_u32(&mut archive, LOCAL_SIGNATURE);
    push_u16(&mut archive, 20);
    push_u16(&mut archive, flags);
    push_u16(&mut archive, method);
    push_u16(&mut archive, 0);
    push_u16(&mut archive, 0x0021);
    push_u32(&mut archive, crc);
    push_u32(&mut archive, csize);
    push_u32(&mut archive, usize);
    push_u16(&mut archive, name_len);
    push_u16(&mut archive, 0);
    archive.extend_from_slice(name_bytes);
    archive.extend_from_slice(&payload);
    let central_offset =
        u32::try_from(archive.len()).map_err(|_| Error::invalid("patch pak too large"))?;
    let central_start = archive.len();
    push_u32(&mut archive, CENTRAL_SIGNATURE);
    push_u16(&mut archive, 20);
    push_u16(&mut archive, 20);
    push_u16(&mut archive, flags);
    push_u16(&mut archive, method);
    push_u16(&mut archive, 0);
    push_u16(&mut archive, 0x0021);
    push_u32(&mut archive, crc);
    push_u32(&mut archive, csize);
    push_u32(&mut archive, usize);
    push_u16(&mut archive, name_len);
    push_u16(&mut archive, 0);
    push_u16(&mut archive, 0);
    push_u16(&mut archive, 0);
    push_u16(&mut archive, 0);
    push_u32(&mut archive, 0);
    push_u32(&mut archive, 0);
    archive.extend_from_slice(name_bytes);
    let central_size = archive.len() - central_start;
    push_u32(&mut archive, EOCD_SIGNATURE);
    push_u16(&mut archive, 0);
    push_u16(&mut archive, 0);
    push_u16(&mut archive, 1);
    push_u16(&mut archive, 1);
    push_u32(&mut archive, central_size as u32);
    push_u32(&mut archive, central_offset);
    push_u16(&mut archive, 0);
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)?;
    }
    let mut file = File::create(path)?;
    file.write_all(&archive)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;

    fn write_eocd(archive: &mut Vec<u8>, entries: u16, cd_size: u32, cd_offset: u32) {
        push_u32(archive, EOCD_SIGNATURE);
        push_u16(archive, 0);
        push_u16(archive, 0);
        push_u16(archive, entries);
        push_u16(archive, entries);
        push_u32(archive, cd_size);
        push_u32(archive, cd_offset);
        push_u16(archive, 0);
    }

    #[test]
    fn cp437_high_table_matches_python_codec() {
        assert_eq!(CP437_HIGH.chars().count(), 128);
        assert_eq!(decode_name(&[0x80], 0).expect("cp437"), "\u{c7}");
        assert_eq!(decode_name(&[0x7f], 0).expect("ascii"), "\u{7f}");
        assert_eq!(decode_name(&[0xff], 0).expect("cp437"), "\u{a0}");
    }

    #[test]
    fn absurd_central_directory_size_fails_before_allocating() {
        let temp = TempDir::new("zip-cd-bounds");
        let path = temp.path().join("bad.pak");
        let mut archive = Vec::new();
        write_eocd(&mut archive, 0, 0x8000_0000, 0);
        std::fs::write(&path, archive).expect("write pak");
        let error = read_central_directory(&path).expect_err("must reject");
        assert!(error.to_string().contains("runs past end of file"));
    }

    #[test]
    fn payload_past_end_of_file_is_rejected() {
        let temp = TempDir::new("zip-payload-bounds");
        let path = temp.path().join("bad.pak");
        let mut archive = Vec::new();
        push_u32(&mut archive, LOCAL_SIGNATURE);
        push_u16(&mut archive, 20);
        push_u16(&mut archive, 0);
        push_u16(&mut archive, 0);
        push_u16(&mut archive, 0);
        push_u16(&mut archive, 0x0021);
        push_u32(&mut archive, 0);
        push_u32(&mut archive, 0);
        push_u32(&mut archive, 0);
        push_u16(&mut archive, 1);
        push_u16(&mut archive, 0);
        archive.push(b'a');
        let central_start = archive.len();
        push_u32(&mut archive, CENTRAL_SIGNATURE);
        push_u16(&mut archive, 20);
        push_u16(&mut archive, 20);
        push_u16(&mut archive, 0);
        push_u16(&mut archive, 0);
        push_u16(&mut archive, 0);
        push_u16(&mut archive, 0x0021);
        push_u32(&mut archive, 0);
        push_u32(&mut archive, 100);
        push_u32(&mut archive, 100);
        push_u16(&mut archive, 1);
        push_u16(&mut archive, 0);
        push_u16(&mut archive, 0);
        push_u16(&mut archive, 0);
        push_u16(&mut archive, 0);
        push_u32(&mut archive, 0);
        push_u32(&mut archive, 0);
        archive.push(b'a');
        let central_size = archive.len() - central_start;
        write_eocd(&mut archive, 1, central_size as u32, central_start as u32);
        std::fs::write(&path, archive).expect("write pak");
        let entries = read_central_directory(&path).expect("central");
        assert_eq!(entries.len(), 1);
        let error = read_payload(&path, &entries[0]).expect_err("must reject");
        assert!(error.to_string().contains("runs past end of file"));
    }
}
