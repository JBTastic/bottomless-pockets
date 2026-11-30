//! The save file format of the Java mod: `NbtIo.writeCompressed`, i.e. a gzip stream holding one
//! named NBT root (`0x0A`, an empty name, the compound's payload).
//!
//! The SDK only exposes the nameless network form (`Tag::to_network_bytes`), and a mod cannot add
//! a compression crate without a launcher lock, so this module carries a small gzip writer (stored
//! deflate blocks, valid for every reader) and a complete inflater (stored, fixed and dynamic
//! Huffman blocks) for files written by Java.

use mod_api::{Compound, Tag};

/// Heap quota for reading a trusted save file (Java reads it with `NbtAccounter.unlimitedHeap`).
const READ_QUOTA: u64 = 1 << 40;

/// The compound as the bytes of a `.dat` file.
pub fn write(root: &Compound) -> Result<Vec<u8>, String> {
    let network = Tag::Compound(root.clone())
        .to_network_bytes()
        .map_err(|e| format!("{e:?}"))?;
    // nameless root [0x0A, payload…] -> named root [0x0A, 0x00, 0x00, payload…]
    let mut named = Vec::with_capacity(network.len() + 2);
    named.push(network[0]);
    named.extend_from_slice(&[0, 0]);
    named.extend_from_slice(&network[1..]);
    Ok(gzip(&named))
}

/// Reads a `.dat` file (gzip or, leniently, uncompressed) into its root compound.
pub fn read(bytes: &[u8]) -> Result<Compound, String> {
    let raw = if bytes.starts_with(&[0x1f, 0x8b]) {
        gunzip(bytes)?
    } else {
        bytes.to_vec()
    };
    if raw.len() < 3 || raw[0] != 0x0A {
        return Err("not an NBT compound".into());
    }
    let name_len = u16::from_be_bytes([raw[1], raw[2]]) as usize;
    let start = 3 + name_len;
    if raw.len() < start {
        return Err("truncated NBT name".into());
    }
    let mut network = Vec::with_capacity(raw.len() - start + 1);
    network.push(0x0A);
    network.extend_from_slice(&raw[start..]);
    match Tag::from_network_bytes(&network, Some(READ_QUOTA)) {
        Ok((Tag::Compound(c), _)) => Ok(c),
        Ok(_) => Err("root is not a compound".into()),
        Err(e) => Err(format!("{e:?}")),
    }
}

// ---- crc32 ---------------------------------------------------------------------------------

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

// ---- gzip writer ---------------------------------------------------------------------------

/// A gzip member with stored (uncompressed) deflate blocks.
pub fn gzip(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff];
    let mut chunks = data.chunks(0xFFFF).peekable();
    if chunks.peek().is_none() {
        out.extend_from_slice(&[1, 0, 0, 0xff, 0xff]);
    }
    while let Some(chunk) = chunks.next() {
        let last = chunks.peek().is_none();
        out.push(u8::from(last));
        let len = chunk.len() as u16;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(chunk);
    }
    out.extend_from_slice(&crc32(data).to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out
}

// ---- gzip reader ---------------------------------------------------------------------------

/// Decompresses a gzip stream (the first member), checking its CRC and size.
pub fn gunzip(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.len() < 18 || bytes[0] != 0x1f || bytes[1] != 0x8b || bytes[2] != 8 {
        return Err("not a gzip stream".into());
    }
    let flags = bytes[3];
    let mut pos = 10;
    if flags & 4 != 0 {
        let xlen = usize::from(*bytes.get(pos).ok_or("truncated")?)
            | usize::from(*bytes.get(pos + 1).ok_or("truncated")?) << 8;
        pos += 2 + xlen;
    }
    for flag in [8u8, 16] {
        if flags & flag != 0 {
            while *bytes.get(pos).ok_or("truncated")? != 0 {
                pos += 1;
            }
            pos += 1;
        }
    }
    if flags & 2 != 0 {
        pos += 2;
    }
    let (data, used) = inflate(bytes.get(pos..).ok_or("truncated")?)?;
    let trailer = bytes
        .get(pos + used..pos + used + 8)
        .ok_or("missing gzip trailer")?;
    let crc = u32::from_le_bytes(trailer[0..4].try_into().unwrap());
    let size = u32::from_le_bytes(trailer[4..8].try_into().unwrap());
    if crc != crc32(&data) || size != data.len() as u32 {
        return Err("gzip checksum mismatch".into());
    }
    Ok(data)
}

struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    bit: u32,
}

impl Bits<'_> {
    fn bit(&mut self) -> Result<u32, String> {
        let byte = *self.data.get(self.pos).ok_or("deflate stream truncated")?;
        let b = u32::from(byte >> self.bit) & 1;
        self.bit += 1;
        if self.bit == 8 {
            self.bit = 0;
            self.pos += 1;
        }
        Ok(b)
    }

    fn bits(&mut self, n: u32) -> Result<u32, String> {
        let mut v = 0;
        for i in 0..n {
            v |= self.bit()? << i;
        }
        Ok(v)
    }

    fn align(&mut self) {
        if self.bit != 0 {
            self.bit = 0;
            self.pos += 1;
        }
    }
}

/// Canonical Huffman decoding table: counts per length and symbols in code order.
struct Huffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Huffman {
    fn new(lengths: &[u8]) -> Self {
        let mut counts = [0u16; 16];
        for &l in lengths {
            counts[usize::from(l)] += 1;
        }
        counts[0] = 0;
        let mut offsets = [0u16; 16];
        for i in 1..16 {
            offsets[i] = offsets[i - 1] + counts[i - 1];
        }
        let mut symbols = vec![0u16; lengths.len()];
        for (s, &l) in lengths.iter().enumerate() {
            if l != 0 {
                symbols[usize::from(offsets[usize::from(l)])] = s as u16;
                offsets[usize::from(l)] += 1;
            }
        }
        Self { counts, symbols }
    }

    fn decode(&self, bits: &mut Bits<'_>) -> Result<u16, String> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..16 {
            code |= bits.bit()? as i32;
            let count = i32::from(self.counts[len]);
            if code - count < first {
                return Ok(self.symbols[(index + (code - first)) as usize]);
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        Err("invalid Huffman code".into())
    }
}

const LEN_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LEN_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

/// Raw deflate: the data and how many input bytes it used.
pub fn inflate(data: &[u8]) -> Result<(Vec<u8>, usize), String> {
    let mut bits = Bits {
        data,
        pos: 0,
        bit: 0,
    };
    let mut out = Vec::new();
    loop {
        let last = bits.bit()?;
        match bits.bits(2)? {
            0 => {
                bits.align();
                let header = data
                    .get(bits.pos..bits.pos + 4)
                    .ok_or("deflate stream truncated")?;
                let len = u16::from_le_bytes([header[0], header[1]]);
                let nlen = u16::from_le_bytes([header[2], header[3]]);
                if len != !nlen {
                    return Err("stored block length mismatch".into());
                }
                bits.pos += 4;
                let block = data
                    .get(bits.pos..bits.pos + usize::from(len))
                    .ok_or("deflate stream truncated")?;
                out.extend_from_slice(block);
                bits.pos += usize::from(len);
            }
            1 => {
                let mut lengths = [0u8; 288];
                lengths[..144].fill(8);
                lengths[144..256].fill(9);
                lengths[256..280].fill(7);
                lengths[280..].fill(8);
                let lit = Huffman::new(&lengths);
                let dist = Huffman::new(&[5u8; 30]);
                codes(&mut bits, &mut out, &lit, &dist)?;
            }
            2 => {
                let (lit, dist) = dynamic_tables(&mut bits)?;
                codes(&mut bits, &mut out, &lit, &dist)?;
            }
            _ => return Err("invalid deflate block type".into()),
        }
        if last == 1 {
            break;
        }
    }
    bits.align();
    Ok((out, bits.pos))
}

fn dynamic_tables(bits: &mut Bits<'_>) -> Result<(Huffman, Huffman), String> {
    const ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let nlen = bits.bits(5)? as usize + 257;
    let ndist = bits.bits(5)? as usize + 1;
    let ncode = bits.bits(4)? as usize + 4;
    let mut code_lengths = [0u8; 19];
    for &i in ORDER.iter().take(ncode) {
        code_lengths[i] = bits.bits(3)? as u8;
    }
    let code = Huffman::new(&code_lengths);
    let mut lengths = vec![0u8; nlen + ndist];
    let mut i = 0;
    while i < nlen + ndist {
        let sym = code.decode(bits)?;
        let (value, repeat) = match sym {
            0..=15 => (sym as u8, 1),
            16 => {
                let prev = *lengths[..i].last().ok_or("repeat without a length")?;
                (prev, 3 + bits.bits(2)? as usize)
            }
            17 => (0, 3 + bits.bits(3)? as usize),
            18 => (0, 11 + bits.bits(7)? as usize),
            _ => return Err("invalid code length symbol".into()),
        };
        if i + repeat > lengths.len() {
            return Err("too many code lengths".into());
        }
        lengths[i..i + repeat].fill(value);
        i += repeat;
    }
    Ok((
        Huffman::new(&lengths[..nlen]),
        Huffman::new(&lengths[nlen..]),
    ))
}

fn codes(
    bits: &mut Bits<'_>,
    out: &mut Vec<u8>,
    lit: &Huffman,
    dist: &Huffman,
) -> Result<(), String> {
    loop {
        let sym = lit.decode(bits)?;
        match sym {
            0..=255 => out.push(sym as u8),
            256 => return Ok(()),
            257..=285 => {
                let i = usize::from(sym - 257);
                let len = usize::from(LEN_BASE[i]) + bits.bits(u32::from(LEN_EXTRA[i]))? as usize;
                let d = usize::from(dist.decode(bits)?);
                if d >= 30 {
                    return Err("invalid distance symbol".into());
                }
                let distance =
                    usize::from(DIST_BASE[d]) + bits.bits(u32::from(DIST_EXTRA[d]))? as usize;
                if distance > out.len() {
                    return Err("distance before the start".into());
                }
                let start = out.len() - distance;
                for k in 0..len {
                    out.push(out[start + k]);
                }
            }
            _ => return Err("invalid literal/length symbol".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_of_known_text() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn gzip_round_trip_small_and_large() {
        for len in [0usize, 1, 100, 70_000, 200_000] {
            let data: Vec<u8> = (0..len).map(|i| (i * 7 % 251) as u8).collect();
            assert_eq!(gunzip(&gzip(&data)).unwrap(), data, "length {len}");
        }
    }

    /// `gzip.compress(b"hello hello hello hello\n", 9, mtime=0)` (Python): fixed Huffman codes
    /// with back references.
    #[test]
    fn reads_fixed_huffman_from_gzip() {
        let bytes = [
            0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0xff, 0xcb, 0x48, 0xcd, 0xc9,
            0xc9, 0x57, 0xc8, 0x40, 0x27, 0xb9, 0x00, 0x00, 0x88, 0x59, 0x0b, 0x18, 0x00, 0x00,
            0x00,
        ];
        assert_eq!(gunzip(&bytes).unwrap(), b"hello hello hello hello\n");
    }

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    /// A dynamic Huffman block, as Java's `GZIPOutputStream` writes for real save files.
    #[test]
    fn reads_dynamic_huffman_from_gzip() {
        let text: Vec<u8> = (0..400)
            .flat_map(|i: u32| format!("{}:minecraft:oak_planks;", i * i % 97).into_bytes())
            .collect();
        let bytes = hex(DYNAMIC);
        assert_eq!(bytes[10] & 7, 5, "final dynamic block");
        assert_eq!(gunzip(&bytes).unwrap(), text);
    }

    const DYNAMIC: &str = "1f8b08000000000002ffedd6514ec4300c84e12b6d9b364d97c3a00a2d125a5810707f71817e0f7e665eadc8998c1dfbbf5c3fde1eb797efe3f5f7fa79dc9fbfde8fc7fde7693a0f2fe7e11d49fa797c5ecfe30de717e4ef9033a0be410ed22cdb797c9b9107b7424dc7f95dee40fe7681fbc8bf22cf2ef75574f588f223cf0afd03b6c19e19d51ac8b342ce0cdb869a50cd069d13ce0fd8df5516bcab41ff243f512d5471e0591becd974be15e3c57ba553efea35d7e4b2aaa22aaaea53b1abd485ea5a75b97e857e917e9d7ee9a8cd00cd0cce98a938c37a6d466aa66a066b666bc6f7e20e996b1b4a1b4d1bb0d5f6abf6b1f6772bf28178622fc10ac45f024201a1805040282014100a080584024201a1805040282014100a080584024201a1805040282014100a080584024201a180d03f07a13f5ca24cc63f250000";

    #[test]
    fn rejects_garbage() {
        assert!(gunzip(b"not gzip at all, really").is_err());
        assert!(read(&[1, 2, 3]).is_err());
    }
}
