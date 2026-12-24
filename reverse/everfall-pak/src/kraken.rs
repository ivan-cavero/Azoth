//! Safe Rust port of the Oodle Kraken decoder used by PAK method 15.
//!
//! Ported from `kraken.cpp` of ooz (<https://github.com/powzix/ooz>, commit
//! 1d1051adab00420707bc0b59f9002cac932d7985), Copyright (C) 2016 Powzix. That file is
//! licensed under the GNU GPL, version 3 or later, so this port and the crate that
//! contains it are too: see `LICENSE`. New World's 1,322,802 method-15 entries on client
//! 1.460.6033.6024067 all use decoder type 6 (Kraken) with no checksums, so
//! only that codec path is kept.
//!
//! Input is untrusted: every pointer is an index with bounds checks and every
//! failure returns an error instead of panicking.
//!
//! Compared with the crate `oozextract` 0.5.8 on 1,923 real entries (2026-12-24): this port
//! decodes 255, 368 and 476 MB/s for entries under 64 KB, under 1 MB and above; `oozextract`
//! 228, 408 and 516. Out of 40,000 damaged entries `oozextract` panicked on 2,448 and this port
//! on none, and it would add about 45 crates.

#![expect(
    clippy::cast_lossless,
    clippy::unreadable_literal,
    clippy::cast_possible_wrap,
    clippy::if_same_then_else,
    clippy::manual_ilog2,
    clippy::manual_range_contains,
    clippy::too_many_lines,
    reason = "direct port of the vendored byte-level Kraken decoder"
)]

use crate::error::{Error, Result};

type KResult<T> = std::result::Result<T, ()>;

fn err<T>() -> KResult<T> {
    Err(())
}

// ---- small bit and byte helpers -------------------------------------------------

fn shl32(value: u32, shift: i32) -> u32 {
    if shift >= 0 && shift < 32 {
        value << shift
    } else {
        0
    }
}

fn shr32(value: u32, shift: i32) -> u32 {
    if shift >= 0 && shift < 32 {
        value >> shift
    } else if shift >= 32 {
        0
    } else {
        0
    }
}

fn bsr(value: u32) -> u32 {
    if value == 0 {
        0
    } else {
        31 - value.leading_zeros()
    }
}

fn padded_byte(data: &[u8], pos: i64) -> u8 {
    if pos >= 0 && (pos as usize) < data.len() {
        data[pos as usize]
    } else {
        0
    }
}

fn padded_u16_le(data: &[u8], pos: i64) -> u16 {
    let lo = padded_byte(data, pos);
    let hi = padded_byte(data, pos + 1);
    u16::from_le_bytes([lo, hi])
}

fn padded_u32_le(data: &[u8], pos: i64) -> u32 {
    let mut bytes = [0u8; 4];
    for (index, slot) in bytes.iter_mut().enumerate() {
        *slot = padded_byte(data, pos + index as i64);
    }
    u32::from_le_bytes(bytes)
}

fn slice_u16(data: &[u8], pos: usize) -> KResult<u16> {
    let end = pos.checked_add(2).ok_or(())?;
    let bytes = data.get(pos..end).ok_or(())?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn slice_u32(data: &[u8], pos: usize) -> KResult<u32> {
    let end = pos.checked_add(4).ok_or(())?;
    let bytes = data.get(pos..end).ok_or(())?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

// ---- BitReader (kraken.cpp BitReader) ------------------------------------------

#[derive(Debug, Clone)]
struct BitReader<'a> {
    data: &'a [u8],
    p: i64,
    p_end: i64,
    bits: u32,
    bitpos: i32,
}

impl<'a> BitReader<'a> {
    fn forward(data: &'a [u8], start: i64, end: i64) -> Self {
        Self {
            data,
            p: start,
            p_end: end,
            bits: 0,
            bitpos: 24,
        }
    }

    fn backward(data: &'a [u8], end: i64, start: i64) -> Self {
        Self {
            data,
            p: end,
            p_end: start,
            bits: 0,
            bitpos: 24,
        }
    }

    fn refill(&mut self) {
        while self.bitpos > 0 {
            let byte = if self.p < self.p_end {
                padded_byte(self.data, self.p)
            } else {
                0
            };
            self.bits |= shl32(u32::from(byte), self.bitpos);
            self.bitpos -= 8;
            self.p += 1;
        }
    }

    fn refill_backwards(&mut self) {
        while self.bitpos > 0 {
            self.p -= 1;
            let byte = if self.p >= self.p_end {
                padded_byte(self.data, self.p)
            } else {
                0
            };
            self.bits |= shl32(u32::from(byte), self.bitpos);
            self.bitpos -= 8;
        }
    }

    fn read_bit_no_refill(&mut self) -> u32 {
        let value = self.bits >> 31;
        self.bits = self.bits.wrapping_shl(1);
        self.bitpos += 1;
        value
    }

    fn read_bit(&mut self) -> u32 {
        self.refill();
        self.read_bit_no_refill()
    }

    fn read_bits_no_refill(&mut self, count: u32) -> u32 {
        if count == 0 {
            return 0;
        }
        let value = shr32(self.bits, 32 - count as i32);
        self.bits = shl32(self.bits, count as i32);
        self.bitpos += count as i32;
        value
    }

    fn read_more_than_24_bits(&mut self, count: u32) -> u32 {
        let value = if count <= 24 {
            self.read_bits_no_refill(count)
        } else {
            let high = self.read_bits_no_refill(24).wrapping_shl(count - 24);
            self.refill();
            high.wrapping_add(self.read_bits_no_refill(count - 24))
        };
        self.refill();
        value
    }

    fn read_more_than_24_bits_backwards(&mut self, count: u32) -> u32 {
        let value = if count <= 24 {
            self.read_bits_no_refill(count)
        } else {
            let high = self.read_bits_no_refill(24).wrapping_shl(count - 24);
            self.refill_backwards();
            high.wrapping_add(self.read_bits_no_refill(count - 24))
        };
        self.refill_backwards();
        value
    }

    fn read_distance(&mut self, v: u32) -> u32 {
        let mut rv;
        if v < 0xf0 {
            let n = (v >> 4) + 4;
            let w = (self.bits | 1).rotate_left(n);
            self.bitpos += n as i32;
            let m = (2u32 << n) - 1;
            self.bits = w & !m;
            rv = ((w & m) << 4).wrapping_add(v & 0xf).wrapping_sub(248);
        } else {
            let n = v - 0xf0 + 4;
            let w = (self.bits | 1).rotate_left(n);
            self.bitpos += n as i32;
            let m = (2u32 << n) - 1;
            self.bits = w & !m;
            rv = 8_322_816u32.wrapping_add((w & m) << 12);
            self.refill();
            rv = rv.wrapping_add(self.bits >> 20);
            self.bitpos += 12;
            self.bits = shl32(self.bits, 12);
        }
        self.refill();
        rv
    }

    fn read_distance_backwards(&mut self, v: u32) -> u32 {
        let mut rv;
        if v < 0xf0 {
            let n = (v >> 4) + 4;
            let w = (self.bits | 1).rotate_left(n);
            self.bitpos += n as i32;
            let m = (2u32 << n) - 1;
            self.bits = w & !m;
            rv = ((w & m) << 4).wrapping_add(v & 0xf).wrapping_sub(248);
        } else {
            let n = v - 0xf0 + 4;
            let w = (self.bits | 1).rotate_left(n);
            self.bitpos += n as i32;
            let m = (2u32 << n) - 1;
            self.bits = w & !m;
            rv = 8_322_816u32.wrapping_add((w & m) << 12);
            self.refill_backwards();
            rv = rv.wrapping_add(self.bits >> 20);
            self.bitpos += 12;
            self.bits = shl32(self.bits, 12);
        }
        self.refill_backwards();
        rv
    }

    fn read_length(&mut self) -> KResult<u32> {
        if self.bits == 0 {
            return err();
        }
        let mut n = self.bits.leading_zeros() as i32;
        if n > 12 {
            return err();
        }
        self.bitpos += n;
        self.bits = shl32(self.bits, n);
        self.refill();
        n += 7;
        self.bitpos += n;
        let value = shr32(self.bits, 32 - n).wrapping_sub(64);
        self.bits = shl32(self.bits, n);
        self.refill();
        Ok(value)
    }

    fn read_length_backwards(&mut self) -> KResult<u32> {
        if self.bits == 0 {
            return err();
        }
        let mut n = self.bits.leading_zeros() as i32;
        if n > 12 {
            return err();
        }
        self.bitpos += n;
        self.bits = shl32(self.bits, n);
        self.refill_backwards();
        n += 7;
        self.bitpos += n;
        let value = shr32(self.bits, 32 - n).wrapping_sub(64);
        self.bits = shl32(self.bits, n);
        self.refill_backwards();
        Ok(value)
    }

    fn position_after_refill(&self) -> i64 {
        self.p - ((24 - self.bitpos) / 8) as i64
    }
}

// ---- Golomb-Rice code-length coding (kraken.cpp BitReader2 helpers) -------------

const RICE_VALUE: [u32; 256] = [
    0x80000000, 0x00000007, 0x10000006, 0x00000006, 0x20000005, 0x00000105, 0x10000005, 0x00000005,
    0x30000004, 0x00000204, 0x10000104, 0x00000104, 0x20000004, 0x00010004, 0x10000004, 0x00000004,
    0x40000003, 0x00000303, 0x10000203, 0x00000203, 0x20000103, 0x00010103, 0x10000103, 0x00000103,
    0x30000003, 0x00020003, 0x10010003, 0x00010003, 0x20000003, 0x01000003, 0x10000003, 0x00000003,
    0x50000002, 0x00000402, 0x10000302, 0x00000302, 0x20000202, 0x00010202, 0x10000202, 0x00000202,
    0x30000102, 0x00020102, 0x10010102, 0x00010102, 0x20000102, 0x01000102, 0x10000102, 0x00000102,
    0x40000002, 0x00030002, 0x10020002, 0x00020002, 0x20010002, 0x01010002, 0x10010002, 0x00010002,
    0x30000002, 0x02000002, 0x11000002, 0x01000002, 0x20000002, 0x00000012, 0x10000002, 0x00000002,
    0x60000001, 0x00000501, 0x10000401, 0x00000401, 0x20000301, 0x00010301, 0x10000301, 0x00000301,
    0x30000201, 0x00020201, 0x10010201, 0x00010201, 0x20000201, 0x01000201, 0x10000201, 0x00000201,
    0x40000101, 0x00030101, 0x10020101, 0x00020101, 0x20010101, 0x01010101, 0x10010101, 0x00010101,
    0x30000101, 0x02000101, 0x11000101, 0x01000101, 0x20000101, 0x00000111, 0x10000101, 0x00000101,
    0x50000001, 0x00040001, 0x10030001, 0x00030001, 0x20020001, 0x01020001, 0x10020001, 0x00020001,
    0x30010001, 0x02010001, 0x11010001, 0x01010001, 0x20010001, 0x00010011, 0x10010001, 0x00010001,
    0x40000001, 0x03000001, 0x12000001, 0x02000001, 0x21000001, 0x01000011, 0x11000001, 0x01000001,
    0x30000001, 0x00000021, 0x10000011, 0x00000011, 0x20000001, 0x00001001, 0x10000001, 0x00000001,
    0x70000000, 0x00000600, 0x10000500, 0x00000500, 0x20000400, 0x00010400, 0x10000400, 0x00000400,
    0x30000300, 0x00020300, 0x10010300, 0x00010300, 0x20000300, 0x01000300, 0x10000300, 0x00000300,
    0x40000200, 0x00030200, 0x10020200, 0x00020200, 0x20010200, 0x01010200, 0x10010200, 0x00010200,
    0x30000200, 0x02000200, 0x11000200, 0x01000200, 0x20000200, 0x00000210, 0x10000200, 0x00000200,
    0x50000100, 0x00040100, 0x10030100, 0x00030100, 0x20020100, 0x01020100, 0x10020100, 0x00020100,
    0x30010100, 0x02010100, 0x11010100, 0x01010100, 0x20010100, 0x00010110, 0x10010100, 0x00010100,
    0x40000100, 0x03000100, 0x12000100, 0x02000100, 0x21000100, 0x01000110, 0x11000100, 0x01000100,
    0x30000100, 0x00000120, 0x10000110, 0x00000110, 0x20000100, 0x00001100, 0x10000100, 0x00000100,
    0x60000000, 0x00050000, 0x10040000, 0x00040000, 0x20030000, 0x01030000, 0x10030000, 0x00030000,
    0x30020000, 0x02020000, 0x11020000, 0x01020000, 0x20020000, 0x00020010, 0x10020000, 0x00020000,
    0x40010000, 0x03010000, 0x12010000, 0x02010000, 0x21010000, 0x01010010, 0x11010000, 0x01010000,
    0x30010000, 0x00010020, 0x10010010, 0x00010010, 0x20010000, 0x00011000, 0x10010000, 0x00010000,
    0x50000000, 0x04000000, 0x13000000, 0x03000000, 0x22000000, 0x02000010, 0x12000000, 0x02000000,
    0x31000000, 0x01000020, 0x11000010, 0x01000010, 0x21000000, 0x01001000, 0x11000000, 0x01000000,
    0x40000000, 0x00000030, 0x10000020, 0x00000020, 0x20000010, 0x00001010, 0x10000010, 0x00000010,
    0x30000000, 0x00002000, 0x10001000, 0x00001000, 0x20000000, 0x00100000, 0x10000000, 0x00000000,
];

const RICE_LEN: [u8; 256] = [
    0, 1, 1, 2, 1, 2, 2, 3, 1, 2, 2, 3, 2, 3, 3, 4, 1, 2, 2, 3, 2, 3, 3, 4, 2, 3, 3, 4, 3, 4, 4, 5,
    1, 2, 2, 3, 2, 3, 3, 4, 2, 3, 3, 4, 3, 4, 4, 5, 2, 3, 3, 4, 3, 4, 4, 5, 3, 4, 4, 5, 4, 5, 5, 6,
    1, 2, 2, 3, 2, 3, 3, 4, 2, 3, 3, 4, 3, 4, 4, 5, 2, 3, 3, 4, 3, 4, 4, 5, 3, 4, 4, 5, 4, 5, 5, 6,
    2, 3, 3, 4, 3, 4, 4, 5, 3, 4, 4, 5, 4, 5, 5, 6, 3, 4, 4, 5, 4, 5, 5, 6, 4, 5, 5, 6, 5, 6, 6, 7,
    1, 2, 2, 3, 2, 3, 3, 4, 2, 3, 3, 4, 3, 4, 4, 5, 2, 3, 3, 4, 3, 4, 4, 5, 3, 4, 4, 5, 4, 5, 5, 6,
    2, 3, 3, 4, 3, 4, 4, 5, 3, 4, 4, 5, 4, 5, 5, 6, 3, 4, 4, 5, 4, 5, 5, 6, 4, 5, 5, 6, 5, 6, 6, 7,
    2, 3, 3, 4, 3, 4, 4, 5, 3, 4, 4, 5, 4, 5, 5, 6, 3, 4, 4, 5, 4, 5, 5, 6, 4, 5, 5, 6, 5, 6, 6, 7,
    3, 4, 4, 5, 4, 5, 5, 6, 4, 5, 5, 6, 5, 6, 6, 7, 4, 5, 5, 6, 5, 6, 6, 7, 5, 6, 6, 7, 6, 7, 7, 8,
];

#[derive(Debug, Clone, Copy)]
struct BitReader2 {
    p: i64,
    p_end: i64,
    bitpos: u32,
}

fn read_fluff(bits: &mut BitReader<'_>, num_symbols: usize) -> usize {
    if num_symbols == 0 || num_symbols == 256 {
        return 0;
    }
    let mut x = 257 - num_symbols;
    if x > num_symbols {
        x = num_symbols;
    }
    x *= 2;
    let y = bsr((x - 1) as u32) + 1;
    let v = bits.bits >> (32 - y);
    let z = (1u32 << y) - x as u32;
    if (v >> 1) >= z {
        bits.bits = shl32(bits.bits, y as i32);
        bits.bitpos += y as i32;
        (v - z) as usize
    } else {
        bits.bits = shl32(bits.bits, (y - 1) as i32);
        bits.bitpos += (y - 1) as i32;
        (v >> 1) as usize
    }
}

fn read_rice_byte(data: &[u8], p: &mut i64, p_end: i64) -> KResult<u8> {
    if *p >= p_end || *p < 0 {
        return err();
    }
    let byte = data.get(*p as usize).copied().ok_or(())?;
    *p += 1;
    Ok(byte)
}

fn decode_golomb_rice_lengths(data: &[u8], size: usize, br: &mut BitReader2) -> KResult<Vec<u8>> {
    let mut p = br.p;
    let p_end = br.p_end;
    let mut buffer = vec![0u8; size + 16];
    let mut count = -(br.bitpos as i32);
    let first = read_rice_byte(data, &mut p, p_end)?;
    let mut v = u32::from(first) & (255u32 >> br.bitpos);
    let mut dst = 0usize;
    loop {
        if v == 0 {
            count += 8;
        } else {
            let x = RICE_VALUE[v as usize];
            let first_word = (count as u32).wrapping_add(x & 0x0f0f_0f0f);
            let second_word = (x >> 4) & 0x0f0f_0f0f;
            let words = [first_word, second_word];
            let bytes = [words[0].to_le_bytes(), words[1].to_le_bytes()];
            for (chunk, block) in bytes.iter().enumerate() {
                for (index, byte) in block.iter().enumerate() {
                    let slot = dst + chunk * 4 + index;
                    if slot < buffer.len() {
                        buffer[slot] = *byte;
                    }
                }
            }
            dst += RICE_LEN[v as usize] as usize;
            if dst >= size {
                break;
            }
            count = (x >> 28) as i32;
        }
        let byte = read_rice_byte(data, &mut p, p_end)?;
        v = u32::from(byte);
    }
    if dst > size {
        let mut steps = dst - size;
        while steps > 0 {
            v = v & v.wrapping_sub(1);
            steps -= 1;
        }
    }
    let mut bitpos = 0u32;
    if v & 1 == 0 {
        p -= 1;
        if v == 0 {
            return err();
        }
        let q = v.trailing_zeros();
        bitpos = 8 - q;
    }
    br.p = p;
    br.bitpos = bitpos;
    for byte in &mut buffer[size..] {
        *byte = 0;
    }
    Ok(buffer)
}

fn read_unaligned_big(data: &[u8], p: i64, bitpos: u32, count_bits: u32) -> u64 {
    let byte0 = padded_byte(data, p);
    let byte1 = padded_byte(data, p + 1);
    let byte2 = padded_byte(data, p + 2);
    let byte3 = padded_byte(data, p + 3);
    let value = u32::from_be_bytes([byte0, byte1, byte2, byte3]);
    let shift = 32 - count_bits - bitpos;
    let raw = value >> shift;
    u64::from(raw & ((1u32 << count_bits) - 1))
}

fn decode_golomb_rice_bits(
    data: &[u8],
    dst: &mut [u8],
    size: usize,
    bitcount: u32,
    br: &mut BitReader2,
) -> KResult<()> {
    if bitcount == 0 {
        return Ok(());
    }
    if bitcount > 3 {
        return err();
    }
    let initial_bitpos = br.bitpos;
    let bits_required = initial_bitpos + bitcount * size as u32;
    let bytes_required = (bits_required + 7) >> 3;
    if i64::from(bytes_required) > br.p_end - br.p {
        return err();
    }
    let start_p = br.p;
    br.p += i64::from(bits_required >> 3);
    br.bitpos = bits_required & 7;
    let count_bits = bitcount * 8;
    let mut p = start_p;
    let mut offset = 0usize;
    while offset < size {
        let value = read_unaligned_big(data, p, initial_bitpos, count_bits);
        p += i64::from(bitcount);
        let mut word = value;
        match bitcount {
            1 => {
                word = (word | (word << 28)) & 0xF0000000F;
                word = (word | (word << 14)) & 0x3000300030003;
                word = (word | (word << 7)) & 0x0101010101010101;
            }
            2 => {
                word = (word | (word << 24)) & 0xFF000000FF;
                word = (word | (word << 12)) & 0xF000F000F000F;
                word = (word | (word << 6)) & 0x0303030303030303;
            }
            _ => {
                word = (word | (word << 20)) & 0xFFF00000FFF;
                word = (word | (word << 10)) & 0x3F003F003F003F;
                word = (word | (word << 5)) & 0x0707070707070707;
            }
        }
        let add = word.swap_bytes();
        let mut old_bytes = [0u8; 8];
        for (index, slot) in old_bytes.iter_mut().enumerate() {
            let position = offset + index;
            *slot = if position < dst.len() {
                dst[position]
            } else {
                0
            };
        }
        let old = u64::from_le_bytes(old_bytes);
        let new = old.wrapping_mul(1u64 << bitcount).wrapping_add(add);
        let bytes = new.to_le_bytes();
        for (index, byte) in bytes.iter().enumerate() {
            let position = offset + index;
            if position < size {
                dst[position] = *byte;
            }
        }
        offset += 8;
    }
    Ok(())
}

// ---- Huffman code lengths and 11-bit lookup table -------------------------------

fn huff_read_code_lengths_old(
    bits: &mut BitReader<'_>,
    syms: &mut [u8],
    code_prefix: &mut [u32; 12],
) -> KResult<i32> {
    if bits.read_bit_no_refill() != 0 {
        let mut sym: i32 = 0;
        let mut codelen: i32;
        let mut num_symbols: i32 = 0;
        let mut avg_bits_x4: i32 = 32;
        let forced_bits = bits.read_bits_no_refill(2);
        let threshold = 1u32 << (31 - (20u32 >> forced_bits));
        let mut skip_zeros = bits.read_bit() != 0;
        loop {
            if !skip_zeros {
                if bits.bits & 0xff00_0000 == 0 {
                    return err();
                }
                let lz = bits.bits.leading_zeros();
                let add = bits.read_bits_no_refill(2 * (lz + 1)) as i32 - 2 + 1;
                sym += add;
                if sym >= 256 {
                    break;
                }
            }
            bits.refill();
            if bits.bits & 0xff00_0000 == 0 {
                return err();
            }
            let lz = bits.bits.leading_zeros();
            let count = bits.read_bits_no_refill(2 * (lz + 1)) as i32 - 2 + 1;
            if sym + count > 256 {
                return err();
            }
            bits.refill();
            num_symbols += count;
            for _ in 0..count {
                if bits.bits < threshold {
                    return err();
                }
                let lz = bits.bits.leading_zeros() as i32;
                let v = bits.read_bits_no_refill((lz + forced_bits as i32 + 1) as u32) as i32
                    + ((lz - 1) << forced_bits);
                codelen = (-(v & 1) ^ (v >> 1)) + ((avg_bits_x4 + 2) >> 2);
                if !(1..=11).contains(&codelen) {
                    return err();
                }
                avg_bits_x4 = codelen + ((3 * avg_bits_x4 + 2) >> 2);
                bits.refill();
                let slot = code_prefix[codelen as usize] as usize;
                if slot >= syms.len() {
                    return err();
                }
                syms[slot] = sym as u8;
                code_prefix[codelen as usize] += 1;
                sym += 1;
            }
            skip_zeros = false;
            if sym == 256 {
                break;
            }
        }
        if sym == 256 && num_symbols >= 2 {
            Ok(num_symbols)
        } else {
            err()
        }
    } else {
        let num_symbols = bits.read_bits_no_refill(8) as i32;
        if num_symbols == 0 {
            return err();
        }
        if num_symbols == 1 {
            syms[0] = bits.read_bits_no_refill(8) as u8;
        } else {
            let codelen_bits = bits.read_bits_no_refill(3);
            if codelen_bits > 4 {
                return err();
            }
            for _ in 0..num_symbols {
                bits.refill();
                let sym = bits.read_bits_no_refill(8);
                let codelen = bits.read_bits_no_refill(codelen_bits) + 1;
                if codelen > 11 {
                    return err();
                }
                let slot = code_prefix[codelen as usize] as usize;
                if slot >= syms.len() {
                    return err();
                }
                syms[slot] = sym as u8;
                code_prefix[codelen as usize] += 1;
            }
        }
        Ok(num_symbols)
    }
}

struct HuffRange {
    symbol: u16,
    num: u16,
}

fn huff_convert_to_ranges(
    symlen: &[u8],
    num_symbols: usize,
    p: usize,
    bits: &mut BitReader<'_>,
) -> KResult<Vec<HuffRange>> {
    let num_ranges = p >> 1;
    let mut symlen_pos = 0usize;
    let mut sym_idx: i32 = 0;
    if p & 1 != 0 {
        bits.refill();
        let v = *symlen.get(symlen_pos).ok_or(())?;
        symlen_pos += 1;
        if v >= 8 {
            return err();
        }
        sym_idx = bits.read_bits_no_refill(u32::from(v) + 1) as i32 + (1 << (v + 1)) - 1;
    }
    let mut syms_used: i32 = 0;
    let mut ranges = Vec::with_capacity(num_ranges + 1);
    for _ in 0..num_ranges {
        bits.refill();
        let v0 = *symlen.get(symlen_pos).ok_or(())?;
        symlen_pos += 1;
        if v0 >= 9 {
            return err();
        }
        let num = bits.read_bits_no_refill(u32::from(v0)) as i32 + (1 << v0);
        let v1 = *symlen.get(symlen_pos).ok_or(())?;
        symlen_pos += 1;
        if v1 >= 8 {
            return err();
        }
        let space = bits.read_bits_no_refill(u32::from(v1) + 1) as i32 + (1 << (v1 + 1)) - 1;
        ranges.push(HuffRange {
            symbol: sym_idx as u16,
            num: num as u16,
        });
        syms_used += num;
        sym_idx += num + space;
    }
    if sym_idx >= 256
        || syms_used >= num_symbols as i32
        || sym_idx + num_symbols as i32 - syms_used > 256
    {
        return err();
    }
    ranges.push(HuffRange {
        symbol: sym_idx as u16,
        num: (num_symbols as i32 - syms_used) as u16,
    });
    Ok(ranges)
}

fn huff_read_code_lengths_new(
    data: &[u8],
    bits: &mut BitReader<'_>,
    syms: &mut [u8],
    code_prefix: &mut [u32; 12],
) -> KResult<i32> {
    let forced_bits = bits.read_bits_no_refill(2);
    let num_symbols = bits.read_bits_no_refill(8) as usize + 1;
    let fluff = read_fluff(bits, num_symbols);
    let mut br2 = BitReader2 {
        bitpos: ((bits.bitpos - 24) & 7) as u32,
        p_end: bits.p_end,
        p: bits.p - i64::from((24 - bits.bitpos + 7) >> 3),
    };
    let rice_size = num_symbols + fluff;
    let mut code_len = decode_golomb_rice_lengths(data, rice_size, &mut br2)?;
    decode_golomb_rice_bits(data, &mut code_len, num_symbols, forced_bits, &mut br2)?;
    bits.bitpos = 24;
    bits.p = br2.p;
    bits.bits = 0;
    bits.refill();
    bits.bits = shl32(bits.bits, br2.bitpos as i32);
    bits.bitpos += br2.bitpos as i32;
    let mut running_sum: u32 = 0x1e;
    for byte in code_len.iter_mut().take(num_symbols) {
        let v0 = i32::from(*byte);
        let v = (-(v0 & 1)) ^ (v0 >> 1);
        let decoded_length = ((v as u32).wrapping_add(running_sum >> 2).wrapping_add(1)) as u8;
        if !(1..=11).contains(&decoded_length) {
            return err();
        }
        *byte = decoded_length;
        running_sum = running_sum.wrapping_add(v as u32);
    }
    let tail = code_len.get(num_symbols..).ok_or(())?;
    let ranges = huff_convert_to_ranges(tail, num_symbols, fluff, bits)?;
    let mut cp = 0usize;
    for range in ranges {
        let mut sym = range.symbol;
        for _ in 0..range.num {
            let length = *code_len.get(cp).ok_or(())? as usize;
            cp += 1;
            if length == 0 || length > 11 {
                return err();
            }
            let slot = code_prefix[length] as usize;
            if slot >= syms.len() {
                return err();
            }
            syms[slot] = sym as u8;
            code_prefix[length] += 1;
            sym = sym.wrapping_add(1);
        }
    }
    Ok(num_symbols as i32)
}

const CODE_PREFIX_ORG: [u32; 12] = [0, 0, 2, 6, 0xe, 0x1e, 0x3e, 0x7e, 0xfe, 0x1fe, 0x2fe, 0x3fe];

fn huff_make_lut(
    prefix_org: &[u32; 12],
    prefix_cur: &[u32; 12],
    syms: &[u8],
) -> KResult<(Vec<u8>, Vec<u8>)> {
    let mut bits2len = vec![0u8; 2048 + 16];
    let mut bits2sym = vec![0u8; 2048 + 16];
    let mut currslot: usize = 0;
    for i in 1..11usize {
        let start = prefix_org[i] as usize;
        if prefix_cur[i] < prefix_org[i] {
            return err();
        }
        let count = (prefix_cur[i] - prefix_org[i]) as usize;
        if count != 0 {
            let stepsize = 1usize << (11 - i);
            let num_to_set = count << (11 - i);
            if currslot + num_to_set > 2048 {
                return err();
            }
            for byte in &mut bits2len[currslot..currslot + num_to_set] {
                *byte = i as u8;
            }
            for j in 0..count {
                let sym = *syms.get(start + j).ok_or(())?;
                let slot = currslot + j * stepsize;
                for byte in &mut bits2sym[slot..slot + stepsize] {
                    *byte = sym;
                }
            }
            currslot += num_to_set;
        }
    }
    if prefix_cur[11] < prefix_org[11] {
        return err();
    }
    let count = (prefix_cur[11] - prefix_org[11]) as usize;
    if count != 0 {
        if currslot + count > 2048 {
            return err();
        }
        for byte in &mut bits2len[currslot..currslot + count] {
            *byte = 11;
        }
        let start = prefix_org[11] as usize;
        let source = syms.get(start..start + count).ok_or(())?;
        bits2sym[currslot..currslot + count].copy_from_slice(source);
        currslot += count;
    }
    if currslot == 2048 {
        Ok((bits2len, bits2sym))
    } else {
        err()
    }
}

fn reverse_bits_11(value: usize) -> usize {
    ((value as u32).reverse_bits() >> (32 - 11)) as usize
}

fn reverse_bits_array_2048(input: &[u8], output: &mut [u8]) {
    for (index, value) in input.iter().enumerate().take(2048) {
        output[reverse_bits_11(index)] = *value;
    }
}

// ---- Type 1/2 Huffman byte decoder (kraken.cpp Kraken_DecodeBytes_Type12) -----

struct CoreStreams {
    src: i64,
    mid: i64,
    end: i64,
    mid_org: i64,
}

fn read_symbol(lut_len: &[u8], lut_sym: &[u8], bits: &mut u32, bitpos: &mut i32, k: usize) -> u8 {
    let n = i32::from(lut_len[k]);
    *bitpos -= n;
    *bits = shr32(*bits, n);
    lut_sym[k]
}

fn decode_bytes_core(
    data: &[u8],
    lut_len: &[u8],
    lut_sym: &[u8],
    streams: &mut CoreStreams,
    out: &mut [u8],
    dst_start: usize,
    dst_end: usize,
) -> KResult<()> {
    let mut src = streams.src;
    let mut src_mid = streams.mid;
    let mut src_end = streams.end;
    let mut src_bits = 0u32;
    let mut src_mid_bits = 0u32;
    let mut src_end_bits = 0u32;
    let mut src_bitpos = 0i32;
    let mut src_mid_bitpos = 0i32;
    let mut src_end_bitpos = 0i32;
    let mut dst = dst_start;
    if src > src_mid {
        return err();
    }
    if src_end - src_mid >= 4 && dst_end - dst >= 6 {
        let fast_end = dst_end - 5;
        let mut end_ptr = src_end - 4;
        while dst < fast_end && src <= src_mid && src_mid <= end_ptr {
            src_bits |= shl32(padded_u32_le(data, src), src_bitpos);
            src += i64::from((31 - src_bitpos) >> 3);
            src_end_bits |= shl32(padded_u32_le(data, end_ptr).swap_bytes(), src_end_bitpos);
            end_ptr -= i64::from((31 - src_end_bitpos) >> 3);
            src_mid_bits |= shl32(padded_u32_le(data, src_mid), src_mid_bitpos);
            src_mid += i64::from((31 - src_mid_bitpos) >> 3);
            src_bitpos |= 0x18;
            src_end_bitpos |= 0x18;
            src_mid_bitpos |= 0x18;
            if dst + 5 >= out.len() {
                return err();
            }
            let k = (src_bits & 0x7ff) as usize;
            out[dst] = read_symbol(lut_len, lut_sym, &mut src_bits, &mut src_bitpos, k);
            let k = (src_end_bits & 0x7ff) as usize;
            out[dst + 1] = read_symbol(lut_len, lut_sym, &mut src_end_bits, &mut src_end_bitpos, k);
            let k = (src_mid_bits & 0x7ff) as usize;
            out[dst + 2] = read_symbol(lut_len, lut_sym, &mut src_mid_bits, &mut src_mid_bitpos, k);
            let k = (src_bits & 0x7ff) as usize;
            out[dst + 3] = read_symbol(lut_len, lut_sym, &mut src_bits, &mut src_bitpos, k);
            let k = (src_end_bits & 0x7ff) as usize;
            out[dst + 4] = read_symbol(lut_len, lut_sym, &mut src_end_bits, &mut src_end_bitpos, k);
            let k = (src_mid_bits & 0x7ff) as usize;
            out[dst + 5] = read_symbol(lut_len, lut_sym, &mut src_mid_bits, &mut src_mid_bitpos, k);
            dst += 6;
        }
        src_end = end_ptr + 4 + i64::from(src_end_bitpos >> 3);
        src_end_bitpos &= 7;
        src -= i64::from(src_bitpos >> 3);
        src_bitpos &= 7;
        src_mid -= i64::from(src_mid_bitpos >> 3);
        src_mid_bitpos &= 7;
    }
    loop {
        if dst >= dst_end {
            break;
        }
        if src_mid - src <= 1 {
            if src_mid - src == 1 {
                src_bits |= shl32(u32::from(padded_byte(data, src)), src_bitpos);
            }
        } else {
            src_bits |= shl32(u32::from(padded_u16_le(data, src)), src_bitpos);
        }
        let k = (src_bits & 0x7ff) as usize;
        let symbol = read_symbol(lut_len, lut_sym, &mut src_bits, &mut src_bitpos, k);
        if dst >= out.len() {
            return err();
        }
        out[dst] = symbol;
        dst += 1;
        src += i64::from((7 - src_bitpos) >> 3);
        src_bitpos &= 7;
        if dst < dst_end {
            if src_end - src_mid <= 1 {
                if src_end - src_mid == 1 {
                    let byte = padded_byte(data, src_mid);
                    src_end_bits |= shl32(u32::from(byte), src_end_bitpos);
                    src_mid_bits |= shl32(u32::from(byte), src_mid_bitpos);
                }
            } else {
                let swapped = padded_u16_le(data, src_end - 2).swap_bytes();
                src_end_bits |= shl32(u32::from(swapped), src_end_bitpos);
                src_mid_bits |= shl32(u32::from(padded_u16_le(data, src_mid)), src_mid_bitpos);
            }
            let k = (src_end_bits & 0x7ff) as usize;
            let symbol = read_symbol(lut_len, lut_sym, &mut src_end_bits, &mut src_end_bitpos, k);
            if dst >= out.len() {
                return err();
            }
            out[dst] = symbol;
            dst += 1;
            src_end -= i64::from((7 - src_end_bitpos) >> 3);
            src_end_bitpos &= 7;
            if dst < dst_end {
                let k = (src_mid_bits & 0x7ff) as usize;
                let symbol =
                    read_symbol(lut_len, lut_sym, &mut src_mid_bits, &mut src_mid_bitpos, k);
                if dst >= out.len() {
                    return err();
                }
                out[dst] = symbol;
                dst += 1;
                src_mid += i64::from((7 - src_mid_bitpos) >> 3);
                src_mid_bitpos &= 7;
            }
        }
        if src > src_mid || src_mid > src_end {
            return err();
        }
    }
    if src != streams.mid_org || src_end != src_mid {
        return err();
    }
    Ok(())
}

// ---- TANS entropy tables and decoder (kraken.cpp Tans_*) -----------------------

struct TansData {
    a: Vec<u8>,
    b: Vec<u32>,
}

fn tans_decode_table(bits: &mut BitReader<'_>, data: &[u8], l_bits: i32) -> KResult<TansData> {
    bits.refill();
    if bits.read_bit_no_refill() != 0 {
        let q = bits.read_bits_no_refill(3);
        let num_symbols = bits.read_bits_no_refill(8) as usize + 1;
        if num_symbols < 2 || num_symbols > 256 {
            return err();
        }
        let fluff = read_fluff(bits, num_symbols);
        let total_rice = fluff + num_symbols;
        let mut br2 = BitReader2 {
            p: bits.p - i64::from((24 - bits.bitpos + 7) >> 3),
            p_end: bits.p_end,
            bitpos: ((bits.bitpos - 24) & 7) as u32,
        };
        let rice = decode_golomb_rice_lengths(data, total_rice, &mut br2)?;
        bits.bitpos = 24;
        bits.p = br2.p;
        bits.bits = 0;
        bits.refill();
        bits.bits = shl32(bits.bits, br2.bitpos as i32);
        bits.bitpos += br2.bitpos as i32;
        let tail = rice.get(num_symbols..).ok_or(())?;
        let ranges = huff_convert_to_ranges(tail, num_symbols, fluff, bits)?;
        bits.refill();
        let l = 1u32 << l_bits;
        let mut rice_pos = 0usize;
        let mut average: i32 = 6;
        let mut sum: i32 = 0;
        let mut table_a = Vec::new();
        let mut table_b = Vec::new();
        for range in ranges {
            for step in 0..range.num {
                let symbol = i32::from(range.symbol) + i32::from(step);
                bits.refill();
                let nextra = q + u32::from(*rice.get(rice_pos).ok_or(())?);
                rice_pos += 1;
                if nextra > 15 {
                    return err();
                }
                let mut v =
                    bits.read_bits_no_refill(nextra) as i32 + (1i32 << nextra) - (1i32 << q);
                let average_div4 = average >> 2;
                let mut limit = 2 * average_div4;
                if v <= limit {
                    let zig = (-(v & 1)) ^ ((v as u32 >> 1) as i32);
                    v = average_div4 + zig;
                }
                if limit > v {
                    limit = v;
                }
                v += 1;
                average += limit - average_div4;
                if table_a.len() >= 256 || table_b.len() >= 256 {
                    return err();
                }
                if v == 1 {
                    table_a.push(symbol as u8);
                } else if v >= 2 {
                    table_b.push(((symbol as u32) << 16).wrapping_add(v as u32));
                }
                sum += v;
            }
        }
        if sum != l as i32 {
            return err();
        }
        Ok(TansData {
            a: table_a,
            b: table_b,
        })
    } else {
        let mut seen = [false; 256];
        let l = 1u32 << l_bits;
        let count = bits.read_bits_no_refill(3) + 1;
        let bits_per_sym = bsr(l_bits as u32) + 1;
        let max_delta_bits = bits.read_bits_no_refill(bits_per_sym);
        if max_delta_bits == 0 || max_delta_bits as i32 > l_bits {
            return err();
        }
        let mut table_a = Vec::new();
        let mut table_b = Vec::new();
        let mut weight: i32 = 0;
        let mut total_weights: i32 = 0;
        for _ in 0..count {
            bits.refill();
            let symbol = bits.read_bits_no_refill(8) as usize;
            if seen[symbol] {
                return err();
            }
            let delta = bits.read_bits_no_refill(max_delta_bits) as i32;
            weight += delta;
            if weight == 0 {
                return err();
            }
            seen[symbol] = true;
            if weight == 1 {
                if table_a.len() >= 256 {
                    return err();
                }
                table_a.push(symbol as u8);
            } else {
                if table_b.len() >= 256 {
                    return err();
                }
                table_b.push(((symbol as u32) << 16).wrapping_add(weight as u32));
            }
            total_weights += weight;
        }
        bits.refill();
        let symbol = bits.read_bits_no_refill(8) as usize;
        if seen[symbol] {
            return err();
        }
        if (l as i32) - total_weights < weight || (l as i32) - total_weights <= 1 {
            return err();
        }
        if table_b.len() >= 256 {
            return err();
        }
        table_b.push(((symbol as u32) << 16).wrapping_add(((l as i32) - total_weights) as u32));
        table_a.sort_unstable();
        table_b.sort_unstable();
        Ok(TansData {
            a: table_a,
            b: table_b,
        })
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct TansLutEntry {
    x: u32,
    bits_x: u8,
    symbol: u8,
    w: u16,
}

#[expect(
    clippy::needless_range_loop,
    reason = "fixed four TANS LUT slot pointers"
)]
fn tans_init_lut(tans: &TansData, l_bits: i32) -> KResult<Vec<TansLutEntry>> {
    let l = 1usize << l_bits;
    let l_mask = (l as u32) - 1;
    let a_used = tans.a.len();
    if a_used > l {
        return err();
    }
    let mut lut = vec![TansLutEntry::default(); l];
    let slots_left = l - a_used;
    let sa = slots_left >> 2;
    let mut pointers = [0usize; 4];
    pointers[0] = 0;
    let mut sb = sa + usize::from((slots_left & 3) > 0);
    pointers[1] = sb;
    sb += sa + usize::from((slots_left & 3) > 1);
    pointers[2] = sb;
    sb += sa + usize::from((slots_left & 3) > 2);
    pointers[3] = sb;
    let mut single = TansLutEntry {
        w: 0,
        bits_x: l_bits as u8,
        symbol: 0,
        x: l_mask,
    };
    for (index, &symbol) in tans.a.iter().enumerate() {
        single.symbol = symbol;
        lut[slots_left + index] = single;
    }
    let mut weights_sum: i32 = 0;
    for &entry in &tans.b {
        let weight = (entry & 0xffff) as i32;
        let symbol = (entry >> 16) as u8;
        if weight <= 0 {
            return err();
        }
        if weight > 4 {
            let sym_bits = bsr(weight as u32) as i32;
            let mut z = l_bits - sym_bits;
            let mut item = TansLutEntry {
                symbol,
                bits_x: z as u8,
                x: (1u32 << z) - 1,
                w: (l_mask & ((weight as u32) << z)) as u16,
            };
            let mut what_to_add = 1i32 << z;
            let mut x = (1i32 << (sym_bits + 1)) - weight;
            for slot_index in 0..4 {
                let mut dst = pointers[slot_index];
                let y = (weight + ((weights_sum - slot_index as i32 - 1) & 3)) >> 2;
                if x >= y {
                    for _ in 0..y {
                        if dst >= l {
                            return err();
                        }
                        lut[dst] = item;
                        dst += 1;
                        item.w = item.w.wrapping_add(what_to_add as u16);
                    }
                    x -= y;
                } else {
                    for _ in 0..x {
                        if dst >= l {
                            return err();
                        }
                        lut[dst] = item;
                        dst += 1;
                        item.w = item.w.wrapping_add(what_to_add as u16);
                    }
                    z -= 1;
                    what_to_add >>= 1;
                    item.bits_x = z as u8;
                    item.w = 0;
                    item.x >>= 1;
                    for _ in 0..(y - x) {
                        if dst >= l {
                            return err();
                        }
                        lut[dst] = item;
                        dst += 1;
                        item.w = item.w.wrapping_add(what_to_add as u16);
                    }
                    x = weight;
                }
                pointers[slot_index] = dst;
            }
        } else {
            let mut spread: u32 = ((1u32 << weight) - 1) << (weights_sum & 3);
            spread |= spread >> 4;
            let mut count = weight;
            let mut ww = weight;
            loop {
                if spread == 0 {
                    return err();
                }
                let index = spread.trailing_zeros() as usize;
                if index > 3 {
                    return err();
                }
                spread &= spread - 1;
                let dst = pointers[index];
                if dst >= l {
                    return err();
                }
                pointers[index] += 1;
                let weight_bits = bsr(ww as u32) as i32;
                let shift = l_bits - weight_bits;
                lut[dst] = TansLutEntry {
                    symbol,
                    bits_x: shift as u8,
                    x: (1u32 << shift) - 1,
                    w: (l_mask & ((ww as u32) << shift)) as u16,
                };
                ww += 1;
                count -= 1;
                if count == 0 {
                    break;
                }
            }
        }
        weights_sum += weight;
    }
    Ok(lut)
}

#[expect(
    clippy::similar_names,
    clippy::too_many_arguments,
    reason = "ported TANS decoder state"
)]
fn tans_decode(
    data: &[u8],
    lut: &[TansLutEntry],
    out: &mut [u8],
    limit: usize,
    ptr_f: i64,
    ptr_b: i64,
    bits_f_in: u32,
    bits_b_in: u32,
    bitpos_f_in: i32,
    bitpos_b_in: i32,
    states_in: [u32; 5],
) -> KResult<()> {
    if ptr_f > ptr_b {
        return err();
    }
    let mut lf = ptr_f;
    let mut lb = ptr_b;
    let mut bits_f = bits_f_in;
    let mut bits_b = bits_b_in;
    let mut bitpos_f = bitpos_f_in;
    let mut bitpos_b = bitpos_b_in;
    let mut states = states_in;
    let mut pos = 0usize;
    macro_rules! forward_bits {
        () => {{
            bits_f |= shl32(padded_u32_le(data, lf), bitpos_f);
            lf += i64::from((31 - bitpos_f) >> 3);
            bitpos_f |= 0x18;
        }};
    }
    macro_rules! backward_bits {
        () => {{
            let swapped = padded_u32_le(data, lb - 4).swap_bytes();
            bits_b |= shl32(swapped, bitpos_b);
            lb -= i64::from((31 - bitpos_b) >> 3);
            bitpos_b |= 0x18;
        }};
    }
    macro_rules! forward_round {
        ($index:expr, $done:expr) => {{
            let slot = states[$index] as usize;
            let entry = *lut.get(slot).ok_or(())?;
            if pos >= out.len() {
                return err();
            }
            out[pos] = entry.symbol;
            pos += 1;
            bitpos_f -= i32::from(entry.bits_x);
            states[$index] = (bits_f & entry.x).wrapping_add(u32::from(entry.w));
            bits_f = shr32(bits_f, i32::from(entry.bits_x));
            if pos >= limit {
                $done = true;
            }
        }};
    }
    macro_rules! backward_round {
        ($index:expr, $done:expr) => {{
            let slot = states[$index] as usize;
            let entry = *lut.get(slot).ok_or(())?;
            if pos >= out.len() {
                return err();
            }
            out[pos] = entry.symbol;
            pos += 1;
            bitpos_b -= i32::from(entry.bits_x);
            states[$index] = (bits_b & entry.x).wrapping_add(u32::from(entry.w));
            bits_b = shr32(bits_b, i32::from(entry.bits_x));
            if pos >= limit {
                $done = true;
            }
        }};
    }
    if pos < limit {
        loop {
            let mut done = false;
            forward_bits!();
            forward_round!(0, done);
            if done {
                break;
            }
            forward_round!(1, done);
            if done {
                break;
            }
            forward_bits!();
            forward_round!(2, done);
            if done {
                break;
            }
            forward_round!(3, done);
            if done {
                break;
            }
            forward_bits!();
            forward_round!(4, done);
            if done {
                break;
            }
            backward_bits!();
            backward_round!(0, done);
            if done {
                break;
            }
            backward_round!(1, done);
            if done {
                break;
            }
            backward_bits!();
            backward_round!(2, done);
            if done {
                break;
            }
            backward_round!(3, done);
            if done {
                break;
            }
            backward_bits!();
            backward_round!(4, done);
            if done {
                break;
            }
        }
    }
    if lb - lf + i64::from(bitpos_f >> 3) + i64::from(bitpos_b >> 3) != 0 {
        return err();
    }
    let states_or = states[0] | states[1] | states[2] | states[3] | states[4];
    if states_or & !0xff != 0 {
        return err();
    }
    for (index, state) in states.iter().enumerate() {
        if limit + index >= out.len() {
            return err();
        }
        out[limit + index] = (*state & 0xff) as u8;
    }
    Ok(())
}

fn decode_tans(data: &[u8], dst_size: usize) -> KResult<Vec<u8>> {
    if data.len() < 8 || dst_size < 5 {
        return err();
    }
    let src_size = data.len();
    let mut br = BitReader::forward(data, 0, src_size as i64);
    br.refill();
    if br.read_bit_no_refill() != 0 {
        return err();
    }
    let l_bits = br.read_bits_no_refill(2) as i32 + 8;
    let tans = tans_decode_table(&mut br, data, l_bits)?;
    let mut src = br.p - i64::from((24 - br.bitpos) / 8);
    if src >= src_size as i64 || src < 0 {
        return err();
    }
    if l_bits > 11 {
        return err();
    }
    let lut = tans_init_lut(&tans, l_bits)?;
    let mut out = vec![0u8; dst_size];
    let limit = dst_size - 5;
    let l_mask = (1u32 << l_bits) - 1;
    let mut bits_f = padded_u32_le(data, src);
    src += 4;
    let src_end = src_size as i64 - 4;
    let mut bits_b = padded_u32_le(data, src_end).swap_bytes();
    let mut bitpos_f: i32 = 32;
    let mut bitpos_b: i32 = 32;
    let mut states = [0u32; 5];
    states[0] = bits_f & l_mask;
    states[1] = bits_b & l_mask;
    bits_f = shr32(bits_f, l_bits);
    bits_b = shr32(bits_b, l_bits);
    bitpos_f -= l_bits;
    bitpos_b -= l_bits;
    states[2] = bits_f & l_mask;
    states[3] = bits_b & l_mask;
    bits_f = shr32(bits_f, l_bits);
    bits_b = shr32(bits_b, l_bits);
    bitpos_f -= l_bits;
    bitpos_b -= l_bits;
    bits_f |= shl32(padded_u32_le(data, src), bitpos_f);
    src += i64::from((31 - bitpos_f) >> 3);
    bitpos_f |= 0x18;
    states[4] = bits_f & l_mask;
    bits_f = shr32(bits_f, l_bits);
    bitpos_f -= l_bits;
    let ptr_f = src - i64::from(bitpos_f >> 3);
    let ptr_b = src_end + i64::from(bitpos_b >> 3);
    let bitpos_f = bitpos_f & 7;
    let bitpos_b = bitpos_b & 7;
    tans_decode(
        data, &lut, &mut out, limit, ptr_f, ptr_b, bits_f, bits_b, bitpos_f, bitpos_b, states,
    )?;
    Ok(out)
}

// ---- Entropy and LZ primitives (kraken.cpp Kraken_DecodeBytes etc.) ------------

const SCRATCH_SIZE: usize = 0x6c000;

// ---- Recursive and RLE entropy decoders ---------------------------------------

fn decode_bytes(input: &[u8], output_size: usize, depth: u32) -> KResult<(usize, Vec<u8>)> {
    if depth > 64 || input.len() < 2 {
        return err();
    }
    let first = input[0];
    let chunk_type = (first >> 4) & 7;
    if chunk_type == 0 {
        let (src_size, header_len) = if first >= 0x80 {
            let size = ((usize::from(first) << 8) | usize::from(input[1])) & 0xfff;
            (size, 2usize)
        } else {
            if input.len() < 3 {
                return err();
            }
            let size =
                usize::from(first) << 16 | usize::from(input[1]) << 8 | usize::from(input[2]);
            if size & !0x3ffff != 0 {
                return err();
            }
            (size, 3usize)
        };
        if src_size > output_size || input.len() - header_len < src_size {
            return err();
        }
        let out = input[header_len..header_len + src_size].to_vec();
        return Ok((header_len + src_size, out));
    }
    let (src_size, dst_size, header_len) = if first >= 0x80 {
        if input.len() < 3 {
            return err();
        }
        let bits = usize::from(first) << 16 | usize::from(input[1]) << 8 | usize::from(input[2]);
        let src_size = bits & 0x3ff;
        let dst_size = src_size + ((bits >> 10) & 0x3ff) + 1;
        (src_size, dst_size, 3usize)
    } else {
        if input.len() < 5 {
            return err();
        }
        let bits = usize::from(input[1]) << 24
            | usize::from(input[2]) << 16
            | usize::from(input[3]) << 8
            | usize::from(input[4]);
        let src_size = bits & 0x3ffff;
        let dst_size = (((bits >> 18) | (usize::from(first) << 14)) & 0x3ffff) + 1;
        if src_size >= dst_size {
            return err();
        }
        (src_size, dst_size, 5usize)
    };
    if input.len() - header_len < src_size || dst_size > output_size {
        return err();
    }
    let segment = &input[header_len..header_len + src_size];
    let out = match chunk_type {
        1 => decode_tans(segment, dst_size)?,
        2 => decode_bytes_type12(segment, dst_size, 1)?,
        4 => decode_bytes_type12(segment, dst_size, 2)?,
        3 => decode_rle(segment, dst_size, depth + 1)?,
        5 => {
            let (consumed, out) = decode_recursive(segment, dst_size, depth + 1)?;
            if consumed != segment.len() {
                return err();
            }
            out
        }
        _ => return err(),
    };
    if out.len() != dst_size {
        return err();
    }
    Ok((header_len + src_size, out))
}

fn decode_recursive(input: &[u8], output_size: usize, depth: u32) -> KResult<(usize, Vec<u8>)> {
    if input.len() < 6 {
        return err();
    }
    let count = (input[0] & 0x7f) as usize;
    if count < 2 {
        return err();
    }
    if input[0] & 0x80 == 0 {
        let mut pos = 1usize;
        let mut out = Vec::new();
        for _ in 0..count {
            let capacity = output_size.saturating_sub(out.len());
            let (consumed, chunk) = decode_bytes(&input[pos..], capacity, depth + 1)?;
            if consumed == 0 || consumed > input.len() - pos {
                return err();
            }
            pos += consumed;
            out.extend_from_slice(&chunk);
        }
        if out.len() != output_size {
            return err();
        }
        Ok((pos, out))
    } else {
        err()
    }
}

fn decode_rle(input: &[u8], dst_size: usize, depth: u32) -> KResult<Vec<u8>> {
    if input.len() <= 1 {
        if input.len() != 1 {
            return err();
        }
        return Ok(vec![input[0]; dst_size]);
    }
    let mut cmd = Vec::new();
    if input[0] != 0 {
        let (consumed, decoded) = decode_bytes(input, SCRATCH_SIZE, depth + 1)?;
        if consumed == 0 || consumed > input.len() {
            return err();
        }
        let cmd_len = input.len() - consumed + decoded.len();
        if cmd_len > SCRATCH_SIZE {
            return err();
        }
        cmd.extend_from_slice(&decoded);
        cmd.extend_from_slice(&input[consumed..]);
    } else {
        cmd.extend_from_slice(&input[1..]);
    }
    let mut out = vec![0u8; dst_size];
    let mut dst = 0usize;
    let mut cmd_pos = 0usize;
    let mut cmd_end = cmd.len();
    let mut rle_byte = 0u8;
    while cmd_pos < cmd_end {
        let command = u32::from(cmd[cmd_end - 1]);
        if command.wrapping_sub(1) >= 0x2f {
            cmd_end -= 1;
            let bytes_to_copy = ((!command) & 0xf) as usize;
            let bytes_to_rle = (command >> 4) as usize;
            if dst_size - dst < bytes_to_copy + bytes_to_rle || cmd_end - cmd_pos < bytes_to_copy {
                return err();
            }
            out[dst..dst + bytes_to_copy].copy_from_slice(&cmd[cmd_pos..cmd_pos + bytes_to_copy]);
            cmd_pos += bytes_to_copy;
            dst += bytes_to_copy;
            for byte in &mut out[dst..dst + bytes_to_rle] {
                *byte = rle_byte;
            }
            dst += bytes_to_rle;
        } else if command >= 0x10 {
            if cmd_end - cmd_pos < 2 {
                return err();
            }
            let raw = u32::from(u16::from_le_bytes([cmd[cmd_end - 2], cmd[cmd_end - 1]]));
            let data = (raw as i32 - 4096) as u32;
            cmd_end -= 2;
            let bytes_to_copy = (data & 0x3f) as usize;
            let bytes_to_rle = (data >> 6) as usize;
            if dst_size - dst < bytes_to_copy + bytes_to_rle || cmd_end - cmd_pos < bytes_to_copy {
                return err();
            }
            out[dst..dst + bytes_to_copy].copy_from_slice(&cmd[cmd_pos..cmd_pos + bytes_to_copy]);
            cmd_pos += bytes_to_copy;
            dst += bytes_to_copy;
            for byte in &mut out[dst..dst + bytes_to_rle] {
                *byte = rle_byte;
            }
            dst += bytes_to_rle;
        } else if command == 1 {
            if cmd_pos >= cmd_end {
                return err();
            }
            rle_byte = cmd[cmd_pos];
            cmd_pos += 1;
            cmd_end -= 1;
        } else if command >= 9 {
            if cmd_end - cmd_pos < 2 {
                return err();
            }
            let raw = i32::from(u16::from_le_bytes([cmd[cmd_end - 2], cmd[cmd_end - 1]]));
            let bytes_to_rle = ((raw - 0x8ff) * 128) as u32 as usize;
            cmd_end -= 2;
            if dst_size - dst < bytes_to_rle {
                return err();
            }
            for byte in &mut out[dst..dst + bytes_to_rle] {
                *byte = rle_byte;
            }
            dst += bytes_to_rle;
        } else {
            if cmd_end - cmd_pos < 2 {
                return err();
            }
            let raw = i32::from(u16::from_le_bytes([cmd[cmd_end - 2], cmd[cmd_end - 1]]));
            let bytes_to_copy = ((raw - 511) * 64) as u32 as usize;
            cmd_end -= 2;
            if cmd_end - cmd_pos < bytes_to_copy || dst_size - dst < bytes_to_copy {
                return err();
            }
            out[dst..dst + bytes_to_copy].copy_from_slice(&cmd[cmd_pos..cmd_pos + bytes_to_copy]);
            dst += bytes_to_copy;
            cmd_pos += bytes_to_copy;
        }
    }
    if cmd_pos != cmd_end || dst != dst_size {
        return err();
    }
    Ok(out)
}

fn decode_bytes_type12(data: &[u8], output_size: usize, kind: i32) -> KResult<Vec<u8>> {
    let src_size = data.len();
    let mut bits = BitReader::forward(data, 0, src_size as i64);
    bits.refill();
    let mut syms = vec![0u8; 1280];
    let mut code_prefix = CODE_PREFIX_ORG;
    let first = bits.read_bit_no_refill();
    let num_syms = if first == 0 {
        huff_read_code_lengths_old(&mut bits, &mut syms, &mut code_prefix)?
    } else if bits.read_bit_no_refill() == 0 {
        huff_read_code_lengths_new(data, &mut bits, &mut syms, &mut code_prefix)?
    } else {
        return err();
    };
    if num_syms < 1 {
        return err();
    }
    let src_pos = bits.position_after_refill();
    if src_pos < 0 || src_pos as usize > src_size {
        return err();
    }
    if num_syms == 1 {
        return err();
    }
    let (lut_len_raw, lut_sym_raw) = huff_make_lut(&CODE_PREFIX_ORG, &code_prefix, &syms)?;
    let mut lut_len = vec![0u8; 2048 + 16];
    let mut lut_sym = vec![0u8; 2048 + 16];
    reverse_bits_array_2048(&lut_len_raw, &mut lut_len);
    reverse_bits_array_2048(&lut_sym_raw, &mut lut_sym);
    let mut src_pos = src_pos as usize;
    if kind == 1 {
        if src_pos + 3 > src_size {
            return err();
        }
        let split_mid = i64::from(slice_u16(data, src_pos)?);
        src_pos += 2;
        let mut out = vec![0u8; output_size];
        let start = src_pos as i64;
        let mut streams = CoreStreams {
            src: start,
            mid: start + split_mid,
            end: src_size as i64,
            mid_org: start + split_mid,
        };
        decode_bytes_core(
            data,
            &lut_len,
            &lut_sym,
            &mut streams,
            &mut out,
            0,
            output_size,
        )?;
        Ok(out)
    } else {
        if src_pos + 6 > src_size {
            return err();
        }
        let half_output_size = (output_size + 1) >> 1;
        let split_mid = (slice_u32(data, src_pos)? & 0xff_ffff) as usize;
        src_pos += 3;
        if split_mid > src_size - src_pos {
            return err();
        }
        let src_mid = src_pos + split_mid;
        let split_left = usize::from(slice_u16(data, src_pos)?);
        src_pos += 2;
        if (src_mid as usize).saturating_sub(src_pos) < split_left + 2 || src_size - src_mid < 3 {
            return err();
        }
        let split_right = usize::from(slice_u16(data, src_mid)?);
        if src_size - (src_mid + 2) < split_right + 2 {
            return err();
        }
        let mut out = vec![0u8; output_size];
        let start = src_pos as i64;
        let mut first = CoreStreams {
            src: start,
            mid: start + split_left as i64,
            end: src_mid as i64,
            mid_org: start + split_left as i64,
        };
        decode_bytes_core(
            data,
            &lut_len,
            &lut_sym,
            &mut first,
            &mut out,
            0,
            half_output_size,
        )?;
        let second_start = (src_mid + 2) as i64;
        let mut second = CoreStreams {
            src: second_start,
            mid: second_start + split_right as i64,
            end: src_size as i64,
            mid_org: second_start + split_right as i64,
        };
        decode_bytes_core(
            data,
            &lut_len,
            &lut_sym,
            &mut second,
            &mut out,
            half_output_size,
            output_size,
        )?;
        Ok(out)
    }
}

// ---- LZ table unpacking and run copying ----------------------------------------

fn unpack_offsets(
    data: &[u8],
    packed_offs: &[u8],
    packed_extra: Option<&[u8]>,
    multi_dist_scale: i32,
    packed_lens: &[u8],
) -> KResult<(Vec<i32>, Vec<i32>)> {
    let len = data.len() as i64;
    let mut bits_a = BitReader::forward(data, 0, len);
    bits_a.refill();
    let mut bits_b = BitReader::backward(data, len, 0);
    bits_b.refill_backwards();
    if bits_b.bits < 0x2000 {
        return err();
    }
    let mut n = 31 - bsr(bits_b.bits) as i32;
    bits_b.bitpos += n;
    bits_b.bits = shl32(bits_b.bits, n);
    bits_b.refill_backwards();
    n += 1;
    let length_count = shr32(bits_b.bits, 32 - n) as i32 - 1;
    if length_count < 0 || length_count > 512 {
        return err();
    }
    bits_b.bitpos += n;
    bits_b.bits = shl32(bits_b.bits, n);
    bits_b.refill_backwards();
    let mut offsets = Vec::new();
    if multi_dist_scale == 0 {
        let mut pos = 0usize;
        while pos < packed_offs.len() {
            let code = packed_offs[pos];
            pos += 1;
            let value = bits_a.read_distance(u32::from(code)) as i32;
            offsets.push(value.wrapping_neg());
            if pos == packed_offs.len() {
                break;
            }
            let code = packed_offs[pos];
            pos += 1;
            let value = bits_b.read_distance_backwards(u32::from(code)) as i32;
            offsets.push(value.wrapping_neg());
        }
    } else {
        let start = offsets.len();
        let mut pos = 0usize;
        while pos < packed_offs.len() {
            let code = u32::from(packed_offs[pos]);
            pos += 1;
            let bits = code >> 3;
            if bits > 26 {
                return err();
            }
            let value = ((8u32 + (code & 7)) << bits) | bits_a.read_more_than_24_bits(bits);
            offsets.push((8i32).wrapping_sub(value as i32));
            if pos == packed_offs.len() {
                break;
            }
            let code = u32::from(packed_offs[pos]);
            pos += 1;
            let bits = code >> 3;
            if bits > 26 {
                return err();
            }
            let value =
                ((8u32 + (code & 7)) << bits) | bits_b.read_more_than_24_bits_backwards(bits);
            offsets.push((8i32).wrapping_sub(value as i32));
        }
        if multi_dist_scale != 1 {
            let extra = packed_extra.ok_or(())?;
            if extra.len() < offsets.len() - start {
                return err();
            }
            for (index, value) in offsets[start..].iter_mut().enumerate() {
                *value = multi_dist_scale
                    .wrapping_mul(*value)
                    .wrapping_sub(i32::from(extra[index]));
            }
        }
    }
    let mut length_codes = Vec::with_capacity(length_count as usize);
    let mut index = 0usize;
    while index + 1 < length_count as usize {
        length_codes.push(bits_a.read_length()?);
        length_codes.push(bits_b.read_length_backwards()?);
        index += 2;
    }
    if index < length_count as usize {
        length_codes.push(bits_a.read_length()?);
    }
    bits_a.p -= i64::from((24 - bits_a.bitpos) >> 3);
    bits_b.p += i64::from((24 - bits_b.bitpos) >> 3);
    if bits_a.p != bits_b.p {
        return err();
    }
    let mut lengths = Vec::with_capacity(packed_lens.len());
    let mut code_pos = 0usize;
    for &packed in packed_lens {
        let mut value = u32::from(packed);
        if value == 255 {
            let extra = *length_codes.get(code_pos).ok_or(())?;
            code_pos += 1;
            value = extra.wrapping_add(255);
        }
        lengths.push(value.wrapping_add(3) as i32);
    }
    if code_pos != length_codes.len() {
        return err();
    }
    Ok((offsets, lengths))
}

struct LzTable {
    lit: Vec<u8>,
    cmd: Vec<u8>,
    offs: Vec<i32>,
    lens: Vec<i32>,
}

fn read_lz_table(
    mode: usize,
    body: &[u8],
    chunk_start: usize,
    chunk_len: usize,
    offset_abs: usize,
    out: &mut [u8],
) -> KResult<LzTable> {
    if mode > 1 || body.len() < 13 {
        return err();
    }
    let mut pos = 0usize;
    if offset_abs == 0 {
        if body.len() < 8 || chunk_start + 8 > out.len() {
            return err();
        }
        out[chunk_start..chunk_start + 8].copy_from_slice(&body[0..8]);
        pos = 8;
    }
    if pos >= body.len() {
        return err();
    }
    if body[pos] & 0x80 != 0 {
        return err();
    }
    let (used, lit) = decode_bytes(&body[pos..], chunk_len, 0)?;
    if used == 0 || used > body.len() - pos {
        return err();
    }
    pos += used;
    let (used, cmd) = decode_bytes(&body[pos..], chunk_len, 0)?;
    if used == 0 || used > body.len() - pos {
        return err();
    }
    pos += used;
    if body.len() - pos < 3 {
        return err();
    }
    let mut offs_scaling = 0i32;
    let mut packed_extra: Option<Vec<u8>> = None;
    let packed_offs: Vec<u8>;
    if body[pos] & 0x80 != 0 {
        offs_scaling = i32::from(body[pos]) - 127;
        pos += 1;
        let (used, decoded) = decode_bytes(&body[pos..], cmd.len(), 0)?;
        if used == 0 || used > body.len() - pos {
            return err();
        }
        pos += used;
        packed_offs = decoded;
        if offs_scaling != 1 {
            let (used, extra) = decode_bytes(&body[pos..], packed_offs.len(), 0)?;
            if used == 0 || used > body.len() - pos || extra.len() != packed_offs.len() {
                return err();
            }
            pos += used;
            packed_extra = Some(extra);
        }
    } else {
        let (used, decoded) = decode_bytes(&body[pos..], cmd.len(), 0)?;
        if used == 0 || used > body.len() - pos {
            return err();
        }
        pos += used;
        packed_offs = decoded;
    }
    let (used, packed_lens) = decode_bytes(&body[pos..], chunk_len >> 2, 0)?;
    if used == 0 || used > body.len() - pos {
        return err();
    }
    pos += used;
    let (offs, lens) = unpack_offsets(
        &body[pos..],
        &packed_offs,
        packed_extra.as_deref(),
        offs_scaling,
        &packed_lens,
    )?;
    Ok(LzTable {
        lit,
        cmd,
        offs,
        lens,
    })
}

fn process_lz_runs(
    mode: usize,
    lzt: &LzTable,
    chunk_start: usize,
    chunk_len: usize,
    offset_abs: usize,
    out: &mut [u8],
) -> KResult<()> {
    if mode > 1 {
        return err();
    }
    let is_type0 = mode == 0;
    let start = chunk_start + usize::from(offset_abs == 0) * 8;
    let end = chunk_start + chunk_len;
    if end > out.len() || start > end {
        return err();
    }
    let mut pos = start;
    let mut cmd_pos = 0usize;
    let mut lit_pos = 0usize;
    let mut len_pos = 0usize;
    let mut offs_pos = 0usize;
    let mut recent = [-8i32; 7];
    let mut last_offset = -8i32;
    while cmd_pos < lzt.cmd.len() {
        let flags = u32::from(lzt.cmd[cmd_pos]);
        cmd_pos += 1;
        let lit_code = flags & 3;
        let offs_index = (flags >> 6) as usize;
        let match_code = (flags >> 2) & 0xf;
        let mut litlen = lit_code as usize;
        if lit_code == 3 {
            let value = *lzt.lens.get(len_pos).ok_or(())?;
            len_pos += 1;
            if value < 0 {
                return err();
            }
            litlen = value as usize;
        }
        if offs_index == 3 {
            recent[6] = *lzt.offs.get(offs_pos).ok_or(())?;
            offs_pos += 1;
        }
        if litlen != 0 {
            if lit_pos + litlen > lzt.lit.len() || pos + litlen > end {
                return err();
            }
            if is_type0 {
                for j in 0..litlen {
                    let source = pos as i64 + i64::from(last_offset) + j as i64;
                    if source < 0 || source as usize >= out.len() {
                        return err();
                    }
                    out[pos + j] = lzt.lit[lit_pos + j].wrapping_add(out[source as usize]);
                }
            } else {
                out[pos..pos + litlen].copy_from_slice(&lzt.lit[lit_pos..lit_pos + litlen]);
            }
            pos += litlen;
            lit_pos += litlen;
        }
        let offset = recent[offs_index + 3];
        let mut index = offs_index + 3;
        while index > 3 {
            recent[index] = recent[index - 1];
            index -= 1;
        }
        recent[3] = offset;
        if is_type0 {
            last_offset = offset;
        }
        let copy_index = pos as i64 + i64::from(offset);
        if copy_index < 0 || copy_index as usize > out.len() {
            return err();
        }
        let copy_index = copy_index as usize;
        let length = if match_code == 15 {
            let extra = *lzt.lens.get(len_pos).ok_or(())?;
            len_pos += 1;
            let length_i = 14i64 + i64::from(extra);
            if length_i < 0 {
                return err();
            }
            let length = length_i as usize;
            if length > end - pos {
                return err();
            }
            length
        } else {
            let length = match_code as usize + 2;
            if pos + length > end {
                return err();
            }
            length
        };
        for j in 0..length {
            let source = copy_index + j;
            if source >= out.len() {
                return err();
            }
            out[pos + j] = out[source];
        }
        pos += length;
    }
    if offs_pos != lzt.offs.len() || len_pos != lzt.lens.len() {
        return err();
    }
    if pos > end {
        return err();
    }
    let final_len = end - pos;
    if final_len != lzt.lit.len() - lit_pos {
        return err();
    }
    if is_type0 {
        for j in 0..final_len {
            let source = pos as i64 + i64::from(last_offset) + j as i64;
            if source < 0 || source as usize >= out.len() {
                return err();
            }
            out[pos + j] = lzt.lit[lit_pos + j].wrapping_add(out[source as usize]);
        }
    } else {
        out[pos..pos + final_len].copy_from_slice(&lzt.lit[lit_pos..lit_pos + final_len]);
    }
    Ok(())
}

fn decode_quantum(
    out: &mut [u8],
    block_start: usize,
    block_len: usize,
    body: &[u8],
) -> KResult<usize> {
    let block_end = block_start + block_len;
    let mut cur = block_start;
    let mut pos = 0usize;
    while cur < block_end {
        let mut dst_count = block_end - cur;
        if dst_count > 0x20000 {
            dst_count = 0x20000;
        }
        if body.len() - pos < 4 {
            return err();
        }
        let chunkhdr = (u32::from(body[pos]) << 16)
            | (u32::from(body[pos + 1]) << 8)
            | u32::from(body[pos + 2]);
        if chunkhdr & 0x80_0000 == 0 {
            let (used, decoded) = decode_bytes(&body[pos..], dst_count, 0)?;
            if used == 0 || used > body.len() - pos || decoded.len() != dst_count {
                return err();
            }
            out[cur..cur + dst_count].copy_from_slice(&decoded);
            pos += used;
        } else {
            pos += 3;
            let src_used = (chunkhdr & 0x7ffff) as usize;
            let mode = ((chunkhdr >> 19) & 0xf) as usize;
            if body.len() - pos < src_used {
                return err();
            }
            if src_used < dst_count {
                let table =
                    read_lz_table(mode, &body[pos..pos + src_used], cur, dst_count, cur, out)?;
                process_lz_runs(mode, &table, cur, dst_count, cur, out)?;
            } else if src_used > dst_count || mode != 0 {
                return err();
            } else {
                out[cur..cur + dst_count].copy_from_slice(&body[pos..pos + dst_count]);
            }
            pos += src_used;
        }
        cur += dst_count;
    }
    Ok(pos)
}

#[derive(Debug, Clone, Copy, Default)]
struct KrakenHeader {
    decoder_type: u8,
    uncompressed: bool,
    use_checksums: bool,
}

fn parse_kraken_header(data: &[u8]) -> KResult<(KrakenHeader, usize)> {
    if data.len() < 2 {
        return err();
    }
    let first = data[0];
    if first & 0xf != 0xc || (first >> 4) & 3 != 0 {
        return err();
    }
    let header = KrakenHeader {
        uncompressed: first & 0x40 != 0,
        decoder_type: data[1] & 0x7f,
        use_checksums: data[1] & 0x80 != 0,
    };
    if !matches!(header.decoder_type, 5 | 6 | 10 | 11 | 12) {
        return err();
    }
    Ok((header, 2))
}

struct QuantumHeader {
    compressed_size: u32,
    checksum: u32,
}

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "ported quantum header flag"
)]
fn parse_quantum_header(data: &[u8], use_checksum: bool) -> KResult<(QuantumHeader, usize)> {
    if data.len() < 3 {
        return err();
    }
    let v = (u32::from(data[0]) << 16) | (u32::from(data[1]) << 8) | u32::from(data[2]);
    let size = v & 0x3ffff;
    if size != 0x3ffff {
        let mut header = QuantumHeader {
            compressed_size: size + 1,
            checksum: 0,
        };
        if use_checksum {
            if data.len() < 6 {
                return err();
            }
            header.checksum =
                (u32::from(data[3]) << 16) | (u32::from(data[4]) << 8) | u32::from(data[5]);
            return Ok((header, 6));
        }
        return Ok((header, 3));
    }
    if v >> 18 == 1 {
        if data.len() < 4 {
            return err();
        }
        return Ok((
            QuantumHeader {
                compressed_size: 0,
                checksum: u32::from(data[3]),
            },
            4,
        ));
    }
    err()
}

fn decode_inner(src: &[u8], dst_len: usize) -> KResult<Vec<u8>> {
    let mut out = vec![0u8; dst_len];
    let mut header = KrakenHeader::default();
    let mut src_pos = 0usize;
    let mut offset = 0usize;
    while offset < dst_len {
        if offset.is_multiple_of(0x40000) {
            let (parsed, used) = parse_kraken_header(&src[src_pos..])?;
            header = parsed;
            src_pos += used;
        }
        let is_kraken = matches!(header.decoder_type, 6 | 10 | 12);
        let limit = if is_kraken { 0x40000 } else { 0x4000 };
        let dst_bytes_left = limit.min(dst_len - offset);
        if header.uncompressed {
            if src.len() - src_pos < dst_bytes_left {
                return err();
            }
            out[offset..offset + dst_bytes_left]
                .copy_from_slice(&src[src_pos..src_pos + dst_bytes_left]);
            src_pos += dst_bytes_left;
            offset += dst_bytes_left;
            continue;
        }
        if !is_kraken {
            return err();
        }
        let (quantum, used) = parse_quantum_header(&src[src_pos..], header.use_checksums)?;
        src_pos += used;
        if src.len() - src_pos < quantum.compressed_size as usize {
            return err();
        }
        if quantum.compressed_size as usize > dst_bytes_left {
            return err();
        }
        if quantum.compressed_size == 0 {
            let value = (quantum.checksum & 0xff) as u8;
            for byte in &mut out[offset..offset + dst_bytes_left] {
                *byte = value;
            }
            offset += dst_bytes_left;
            continue;
        }
        if header.use_checksums && quantum.checksum != 0 {
            return err();
        }
        let compressed_size = quantum.compressed_size as usize;
        if compressed_size == dst_bytes_left {
            out[offset..offset + dst_bytes_left]
                .copy_from_slice(&src[src_pos..src_pos + dst_bytes_left]);
            src_pos += compressed_size;
            offset += dst_bytes_left;
            continue;
        }
        if header.decoder_type != 6 {
            return err();
        }
        let body = &src[src_pos..src_pos + compressed_size];
        let used_in_quantum = decode_quantum(&mut out, offset, dst_bytes_left, body)?;
        if used_in_quantum != compressed_size {
            return err();
        }
        src_pos += compressed_size;
        offset += dst_bytes_left;
    }
    if src_pos != src.len() {
        return err();
    }
    Ok(out)
}

/// Decode one method-15 (Oodle Kraken) payload to exactly `dst_len` bytes.
pub(crate) fn decompress(src: &[u8], dst_len: usize) -> Result<Vec<u8>> {
    if dst_len > crate::pakread::MAX_DECODED_BYTES {
        return Err(Error::invalid("entry too large"));
    }
    decode_inner(src, dst_len).map_err(|()| Error::invalid("ooz decode failed (rc=-1)"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Random bodies behind a valid type 6 header must come back as an error or as
    /// `dst_len` bytes, never as a panic.
    #[test]
    fn damaged_input_never_panics() {
        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for round in 0..20_000usize {
            let body_len = 8 + (next() % 600) as usize;
            let dst_len = body_len + 1 + (next() % 4_000) as usize;
            let size = (body_len - 1) as u32;
            let mut src = vec![
                0x8c,
                0x06,
                (size >> 16) as u8,
                (size >> 8) as u8,
                size as u8,
            ];
            src.extend((0..body_len).map(|_| next() as u8));
            // Half of the rounds use a plausible chunk header, to get further in.
            if round.is_multiple_of(2) {
                src[5] = 0x80 | (src[5] & 0x0f);
            }
            if let Ok(out) = decompress(&src, dst_len) {
                assert_eq!(out.len(), dst_len);
            }
        }
    }

    #[test]
    fn empty_and_cut_input_is_an_error() {
        assert!(decompress(&[], 1).is_err());
        assert!(decompress(&[0x8c, 0x06], 16).is_err());
        assert!(decompress(&[0x8c, 0x06, 0, 0, 9, 1, 2], 16).is_err());
    }

    /// A two-byte command with one byte left once underflowed.
    #[test]
    fn a_cut_run_length_command_is_an_error() {
        for command in [0x20, 0x09, 0x02] {
            assert!(decode_rle(&[0, 7, command, 0x3e], 100, 0).is_err());
        }
    }
}
