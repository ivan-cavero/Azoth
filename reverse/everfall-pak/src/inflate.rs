//! Raw DEFLATE (RFC 1951) decoder and stored-block encoder.
//!
//! Method 8 PAK entries are raw deflate with no zlib wrapper. The decoder is
//! the small canonical-code design of zlib's puff: bit-at-a-time decoding,
//! strict bounds checks, and no unsafe output writes.

use crate::error::{Error, Result};

const MAX_BITS: usize = 15;
const MAX_OUTPUT: usize = 1 << 34;

struct Bits<'a> {
    data: &'a [u8],
    byte: usize,
    bit: u8,
}

impl<'a> Bits<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte: 0,
            bit: 0,
        }
    }

    fn read_bit(&mut self) -> Result<u32> {
        if self.byte >= self.data.len() {
            return Err(Error::invalid("truncated deflate stream"));
        }
        let bit = u32::from((self.data[self.byte] >> self.bit) & 1);
        self.bit += 1;
        if self.bit == 8 {
            self.bit = 0;
            self.byte += 1;
        }
        Ok(bit)
    }

    fn read_bits(&mut self, count: u32) -> Result<u32> {
        let mut value = 0u32;
        let mut shift = 0u32;
        while shift < count {
            let take = (count - shift).min(u32::from(8 - self.bit));
            if self.byte >= self.data.len() {
                return Err(Error::invalid("truncated deflate stream"));
            }
            let mask = (1u32 << take) - 1;
            let bits = u32::from(self.data[self.byte] >> self.bit) & mask;
            value |= bits << shift;
            self.bit += take as u8;
            if self.bit == 8 {
                self.bit = 0;
                self.byte += 1;
            }
            shift += take;
        }
        Ok(value)
    }

    fn align_byte(&mut self) {
        if self.bit != 0 {
            self.bit = 0;
            self.byte += 1;
        }
    }

    fn take_bytes(&mut self, count: usize) -> Result<&'a [u8]> {
        if self.bit != 0 {
            return Err(Error::invalid("stored deflate block is not aligned"));
        }
        let end = self
            .byte
            .checked_add(count)
            .ok_or_else(|| Error::invalid("stored deflate length overflow"))?;
        if end > self.data.len() {
            return Err(Error::invalid("truncated deflate stored block"));
        }
        let slice = &self.data[self.byte..end];
        self.byte = end;
        Ok(slice)
    }
}

#[derive(Debug)]
struct Huffman {
    counts: [u16; MAX_BITS + 1],
    symbols: Vec<u16>,
}

impl Huffman {
    fn from_lengths(lengths: &[u8]) -> Result<Self> {
        let mut counts = [0u16; MAX_BITS + 1];
        for &length in lengths {
            if usize::from(length) > MAX_BITS {
                return Err(Error::invalid(format!(
                    "invalid deflate code length {length}"
                )));
            }
            counts[usize::from(length)] += 1;
        }
        counts[0] = 0;
        let mut left: i32 = 1;
        for count in &counts[1..] {
            left = (left << 1) - i32::from(*count);
            if left < 0 {
                return Err(Error::invalid("over-subscribed deflate Huffman tree"));
            }
        }
        let mut offsets = [0u16; MAX_BITS + 1];
        for length in 1..MAX_BITS {
            offsets[length + 1] = offsets[length] + counts[length];
        }
        let total: usize = counts.iter().map(|&c| usize::from(c)).sum();
        let mut symbols = vec![0u16; total];
        for (symbol, &length) in lengths.iter().enumerate() {
            let length = usize::from(length);
            if length > 0 {
                let index = usize::from(offsets[length]);
                symbols[index] = symbol as u16;
                offsets[length] += 1;
            }
        }
        Ok(Self { counts, symbols })
    }

    #[expect(clippy::cast_possible_wrap, reason = "read_bit is 0 or 1")]
    fn decode(&self, bits: &mut Bits<'_>) -> Result<u16> {
        let mut code: i32 = 0;
        let mut first: i32 = 0;
        let mut index: i32 = 0;
        for length in 1..=MAX_BITS {
            code |= bits.read_bit()? as i32;
            let count = i32::from(self.counts[length]);
            if code - count < first {
                let slot = (index + (code - first)) as usize;
                return self
                    .symbols
                    .get(slot)
                    .copied()
                    .ok_or_else(|| Error::invalid("invalid deflate Huffman code"));
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        Err(Error::invalid("invalid deflate Huffman code"))
    }
}

fn fixed_trees() -> Result<(Huffman, Huffman)> {
    let mut litlen = [0u8; 288];
    for (index, length) in litlen.iter_mut().enumerate() {
        *length = match index {
            144..=255 => 9,
            256..=279 => 7,
            _ => 8,
        };
    }
    let distance = [5u8; 32];
    Ok((
        Huffman::from_lengths(&litlen)?,
        Huffman::from_lengths(&distance)?,
    ))
}

fn dynamic_trees(bits: &mut Bits<'_>) -> Result<(Huffman, Huffman)> {
    const ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let literal_count = bits.read_bits(5)? as usize + 257;
    let distance_count = bits.read_bits(5)? as usize + 1;
    let code_count = bits.read_bits(4)? as usize + 4;
    if literal_count > 286 || distance_count > 32 {
        return Err(Error::invalid("invalid deflate dynamic header counts"));
    }
    let mut code_lengths = [0u8; 19];
    for &index in ORDER.iter().take(code_count) {
        code_lengths[index] = bits.read_bits(3)? as u8;
    }
    let code_tree = Huffman::from_lengths(&code_lengths)?;
    let total = literal_count + distance_count;
    let mut lengths = Vec::with_capacity(total);
    while lengths.len() < total {
        let symbol = code_tree.decode(bits)?;
        match symbol {
            0..=15 => lengths.push(symbol as u8),
            16 => {
                let previous = *lengths
                    .last()
                    .ok_or_else(|| Error::invalid("deflate repeat without previous code length"))?;
                let repeat = bits.read_bits(2)? as usize + 3;
                if lengths.len() + repeat > total {
                    return Err(Error::invalid("deflate code length repeat overflow"));
                }
                lengths.resize(lengths.len() + repeat, previous);
            }
            17 => {
                let repeat = bits.read_bits(3)? as usize + 3;
                if lengths.len() + repeat > total {
                    return Err(Error::invalid("deflate code length repeat overflow"));
                }
                lengths.resize(lengths.len() + repeat, 0);
            }
            18 => {
                let repeat = bits.read_bits(7)? as usize + 11;
                if lengths.len() + repeat > total {
                    return Err(Error::invalid("deflate code length repeat overflow"));
                }
                lengths.resize(lengths.len() + repeat, 0);
            }
            _ => return Err(Error::invalid("invalid deflate code-length symbol")),
        }
    }
    let literal = Huffman::from_lengths(&lengths[..literal_count])?;
    let distance = Huffman::from_lengths(&lengths[literal_count..])?;
    Ok((literal, distance))
}

const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DISTANCE_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DISTANCE_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

fn decode_block(
    bits: &mut Bits<'_>,
    literal: &Huffman,
    distance: &Huffman,
    out: &mut Vec<u8>,
    max_out: usize,
) -> Result<()> {
    loop {
        let symbol = literal.decode(bits)?;
        if symbol < 256 {
            if max_out > 0 && out.len() >= max_out {
                return Err(Error::invalid("deflate output exceeds expected size"));
            }
            if out.len() >= MAX_OUTPUT {
                return Err(Error::invalid("deflate output too large"));
            }
            out.push(symbol as u8);
            continue;
        }
        if symbol == 256 {
            return Ok(());
        }
        let code = usize::from(symbol - 257);
        if code >= LENGTH_BASE.len() {
            return Err(Error::invalid("invalid deflate length symbol"));
        }
        let length = usize::from(LENGTH_BASE[code])
            + bits.read_bits(u32::from(LENGTH_EXTRA[code]))? as usize;
        let distance_symbol = usize::from(distance.decode(bits)?);
        if distance_symbol >= DISTANCE_BASE.len() {
            return Err(Error::invalid("invalid deflate distance symbol"));
        }
        let dist = usize::from(DISTANCE_BASE[distance_symbol])
            + bits.read_bits(u32::from(DISTANCE_EXTRA[distance_symbol]))? as usize;
        if dist == 0 || dist > out.len() {
            return Err(Error::invalid("deflate distance past output start"));
        }
        if max_out > 0 && out.len().saturating_add(length) > max_out {
            return Err(Error::invalid("deflate output exceeds expected size"));
        }
        if out.len().saturating_add(length) > MAX_OUTPUT {
            return Err(Error::invalid("deflate output too large"));
        }
        let start = out.len() - dist;
        for index in 0..length {
            let byte = out[start + index];
            out.push(byte);
        }
    }
}

/// Inflate one raw DEFLATE stream. If `max_out` is non-zero, growing past it fails.
pub(crate) fn inflate_raw(data: &[u8], max_out: usize) -> Result<Vec<u8>> {
    let mut bits = Bits::new(data);
    let mut out = Vec::new();
    loop {
        let final_block = bits.read_bit()? == 1;
        let kind = bits.read_bits(2)?;
        match kind {
            0 => {
                bits.align_byte();
                let length = bits.read_bits(16)? as usize;
                let complement = bits.read_bits(16)?;
                if (length as u32) ^ 0xffff != complement {
                    return Err(Error::invalid("invalid stored deflate block length"));
                }
                if max_out > 0 && out.len().saturating_add(length) > max_out {
                    return Err(Error::invalid("deflate output exceeds expected size"));
                }
                let bytes = bits.take_bytes(length)?;
                out.extend_from_slice(bytes);
            }
            1 | 2 => {
                let (literal, distance) = if kind == 1 {
                    fixed_trees()?
                } else {
                    dynamic_trees(&mut bits)?
                };
                decode_block(&mut bits, &literal, &distance, &mut out, max_out)?;
            }
            _ => return Err(Error::invalid("invalid deflate block type")),
        }
        if final_block {
            return Ok(out);
        }
    }
}

/// Encode bytes as a raw DEFLATE stream made of stored blocks.
pub(crate) fn deflate_stored(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + data.len() / 65_535 * 5 + 5);
    let mut offset = 0usize;
    loop {
        let remaining = data.len() - offset;
        let length = remaining.min(65_535);
        let final_block = offset + length == data.len();
        out.push(u8::from(final_block));
        let len = length as u16;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(&data[offset..offset + length]);
        offset += length;
        if final_block {
            break;
        }
    }
    out
}
