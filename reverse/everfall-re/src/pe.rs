//! The parts of a PE32+ file the scanners need. Every read is bounds-checked.

use std::cell::OnceCell;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::bytes::{hex, u32_at, u64_at};
use crate::error::{Error, Result, read};

/// One section header.
#[derive(Debug, Clone)]
pub(crate) struct Section {
    pub(crate) name: String,
    /// Virtual address, image base included.
    pub(crate) va: u64,
    pub(crate) vsize: u64,
    pub(crate) raw: usize,
    pub(crate) rsize: usize,
}

impl Section {
    /// Whether `va` is inside the loaded section.
    pub(crate) fn contains_va(&self, va: u64) -> bool {
        va >= self.va && va - self.va < self.vsize
    }
}

/// An executable read whole from disk.
#[derive(Debug)]
pub(crate) struct Pe {
    data: Vec<u8>,
    pub(crate) image_base: u64,
    pub(crate) sections: Vec<Section>,
    sha256: OnceCell<String>,
    functions: OnceCell<Vec<(u64, u64)>>,
}

impl Pe {
    pub(crate) fn open(path: &Path) -> Result<Self> {
        Self::parse(read(path)?)
    }

    pub(crate) fn parse(data: Vec<u8>) -> Result<Self> {
        let bad = |what: &str| Error::new(format!("not a usable PE file: {what}"));
        let header = u32_at(&data, 0x3C).ok_or_else(|| bad("too short"))? as usize;
        if data.get(header..header.saturating_add(4)) != Some(b"PE\0\0") {
            return Err(bad("no PE signature"));
        }
        let u16_at = |at: usize| {
            data.get(at..at.saturating_add(2))
                .map(|b| usize::from(u16::from_le_bytes([b[0], b[1]])))
                .ok_or_else(|| bad("truncated header"))
        };
        let count = u16_at(header + 6)?;
        let optional = u16_at(header + 20)?;
        let image_base = u64_at(&data, header + 48).ok_or_else(|| bad("no image base"))?;
        let table = header + 24 + optional;
        let mut sections = Vec::with_capacity(count);
        for index in 0..count {
            let at = table + index * 40;
            let entry = data
                .get(at..at.saturating_add(40))
                .ok_or_else(|| bad("truncated section table"))?;
            let field = |o: usize| u32_at(entry, o).ok_or_else(|| bad("truncated section"));
            let name = crate::bytes::latin1(&entry[..8]);
            let (vsize, address) = (u64::from(field(8)?), u64::from(field(12)?));
            let (rsize, raw) = (field(16)? as usize, field(20)? as usize);
            if raw.checked_add(rsize).is_none_or(|end| end > data.len()) {
                return Err(bad("a section ends past the file"));
            }
            let va = image_base
                .checked_add(address)
                // Room for any offset inside the section, so later sums cannot overflow.
                .filter(|va| va.checked_add(u64::from(u32::MAX) * 2).is_some())
                .ok_or_else(|| bad("section address out of range"))?;
            sections.push(Section {
                name: name.trim_end_matches('\0').to_owned(),
                va,
                vsize,
                raw,
                rsize,
            });
        }
        Ok(Self {
            data,
            image_base,
            sections,
            sha256: OnceCell::new(),
            functions: OnceCell::new(),
        })
    }

    pub(crate) fn data(&self) -> &[u8] {
        &self.data
    }

    /// SHA-256 of the whole file, the build's identity.
    pub(crate) fn sha256(&self) -> &str {
        self.sha256.get_or_init(|| hex(&Sha256::digest(&self.data)))
    }

    pub(crate) fn section(&self, name: &str) -> Result<&Section> {
        self.sections
            .iter()
            .find(|s| s.name == name)
            .ok_or_else(|| Error::new(format!("the executable has no {name} section")))
    }

    /// The section's bytes on disk.
    pub(crate) fn bytes_of(&self, section: &Section) -> &[u8] {
        // `parse` rejected any section that ends past the file.
        &self.data[section.raw..section.raw + section.rsize]
    }

    /// File offset of an address that has bytes on disk.
    pub(crate) fn offset_of(&self, va: u64) -> Option<usize> {
        self.sections
            .iter()
            .find(|s| va >= s.va && va - s.va < s.rsize as u64)
            .map(|s| s.raw + (va - s.va) as usize)
    }

    pub(crate) fn va_of(&self, offset: usize) -> Option<u64> {
        self.sections
            .iter()
            .find(|s| offset >= s.raw && offset - s.raw < s.rsize)
            .map(|s| s.va + (offset - s.raw) as u64)
    }

    /// Up to `len` bytes at `va`; empty when the address has none on disk.
    pub(crate) fn read_va(&self, va: u64, len: usize) -> &[u8] {
        match self.offset_of(va) {
            Some(at) => &self.data[at..self.data.len().min(at.saturating_add(len))],
            None => &[],
        }
    }

    /// One past the last loaded address.
    pub(crate) fn image_end(&self) -> u64 {
        self.sections
            .iter()
            .map(|s| s.va + s.vsize)
            .max()
            .unwrap_or(self.image_base)
    }

    /// Function ranges from `.pdata`, sorted by start.
    pub(crate) fn functions(&self) -> Result<&[(u64, u64)]> {
        if let Some(found) = self.functions.get() {
            return Ok(found);
        }
        let table = self.bytes_of(self.section(".pdata")?);
        let mut found: Vec<(u64, u64)> = table
            .as_chunks::<12>()
            .0
            .iter()
            .filter_map(|entry| {
                let start = self.image_base.checked_add(u32_at(entry, 0)?.into())?;
                let end = self.image_base.checked_add(u32_at(entry, 4)?.into())?;
                Some((start, end))
            })
            .collect();
        found.sort_unstable();
        Ok(self.functions.get_or_init(|| found))
    }

    /// The function that contains `va`.
    pub(crate) fn function_at(&self, va: u64) -> Result<Option<(u64, u64)>> {
        let functions = self.functions()?;
        let after = functions.partition_point(|&(start, _)| start <= va);
        Ok(after
            .checked_sub(1)
            .map(|i| functions[i])
            .filter(|&(_, end)| va < end))
    }
}

/// Small PE images built in memory, for tests.
#[cfg(test)]
pub(crate) mod synthetic {
    use super::Pe;

    pub(crate) const BASE: u64 = 0x1_4000_0000;

    /// Sections are `(name, rva, bytes)`; each one's virtual size is its length.
    pub(crate) fn image(sections: &[(&str, u32, Vec<u8>)]) -> Vec<u8> {
        let header = 0x80;
        let table = header + 24 + 40;
        let mut out = vec![0_u8; 0x400];
        out[0x3C..0x40].copy_from_slice(&(header as u32).to_le_bytes());
        out[header..header + 4].copy_from_slice(b"PE\0\0");
        out[header + 6..header + 8].copy_from_slice(&(sections.len() as u16).to_le_bytes());
        out[header + 20..header + 22].copy_from_slice(&40_u16.to_le_bytes());
        out[header + 48..header + 56].copy_from_slice(&BASE.to_le_bytes());
        for (index, (name, rva, bytes)) in sections.iter().enumerate() {
            let at = table + index * 40;
            let raw = out.len() as u32;
            let size = bytes.len() as u32;
            out[at..at + name.len()].copy_from_slice(name.as_bytes());
            for (o, value) in [(8, size), (12, *rva), (16, size), (20, raw)] {
                out[at + o..at + o + 4].copy_from_slice(&value.to_le_bytes());
            }
            out.extend_from_slice(bytes);
        }
        out
    }

    pub(crate) fn pe(sections: &[(&str, u32, Vec<u8>)]) -> Pe {
        Pe::parse(image(sections)).expect("synthetic image parses")
    }
}

#[cfg(test)]
mod tests {
    use super::synthetic::{BASE, image, pe};
    use super::*;

    fn pdata(entries: &[(u32, u32)]) -> Vec<u8> {
        entries
            .iter()
            .flat_map(|&(a, b)| [a, b, 0].into_iter().flat_map(u32::to_le_bytes))
            .collect()
    }

    #[test]
    fn maps_addresses_and_finds_functions() {
        let pe = pe(&[
            (".text", 0x1000, vec![0x90; 0x40]),
            (
                ".pdata",
                0x2000,
                pdata(&[(0x1020, 0x1030), (0x1000, 0x1010)]),
            ),
        ]);
        assert_eq!(pe.va_of(0x400), Some(BASE + 0x1000));
        assert_eq!(pe.offset_of(BASE + 0x1001), Some(0x401));
        assert_eq!(pe.offset_of(BASE + 0x1040), None);
        assert_eq!(pe.read_va(BASE, 4), [0_u8; 0]);
        let at = |va| pe.function_at(va).expect("has .pdata");
        assert_eq!(at(BASE + 0x1005), Some((BASE + 0x1000, BASE + 0x1010)));
        assert_eq!(at(BASE + 0x1015), None);
        assert_eq!(at(BASE + 0x102F), Some((BASE + 0x1020, BASE + 0x1030)));
        assert_eq!(at(0), None);
        assert_eq!(pe.sha256().len(), 64);
    }

    #[test]
    fn malformed_input_is_an_error_not_a_panic() {
        let good = image(&[(".text", 0x1000, vec![0; 16])]);
        for length in 0..good.len() {
            assert!(
                Pe::parse(good[..length].to_vec()).is_err(),
                "{length} bytes"
            );
        }
        for (at, value) in [(0x3C_usize, u32::MAX), (0x80 + 6, u32::MAX)] {
            let mut broken = good.clone();
            broken[at..at + 4].copy_from_slice(&value.to_le_bytes());
            assert!(Pe::parse(broken).is_err(), "offset {at:#x}");
        }
        let mut huge_base = good.clone();
        huge_base[0x80 + 48..0x80 + 56].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(Pe::parse(huge_base).is_err());
        let none = Pe::parse(good).expect("good image");
        assert!(none.functions().is_err());
        assert!(none.section(".rdata").is_err());
    }
}
