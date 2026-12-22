use std::array;
use std::iter;

use super::{DISTANCE_BASE, DISTANCE_EXTRA, LENGTH_BASE, LENGTH_EXTRA, ORDER, adler32};

const WINDOW: usize = 1 << 15;
const SLOTS: u32 = 15;
const SHORTEST: usize = 4;
const LONGEST: usize = 258;
const TRIES: usize = 24;
const LAZY: usize = 32;
const TOKENS: usize = 1 << 15;
const STORED: usize = 65535;
const MATCH: u32 = 1 << 31;
const LITERALS: usize = 288;
const DISTANCES: usize = 30;
const CLOSE: usize = 256;
const LENGTH_CODE: [u8; 256] = {
    let mut table = [28; 256];
    let mut code = 0;
    while code < 28 {
        let mut length = LENGTH_BASE[code] as usize - 3;
        while length < LENGTH_BASE[code + 1] as usize - 3 && length < 255 {
            table[length] = code as u8;
            length += 1;
        }
        code += 1;
    }
    table
};

#[derive(Default)]
struct Writer {
    bytes: Vec<u8>,
    hold: u64,
    count: u32,
}

impl Writer {
    #[inline]
    fn put(&mut self, value: u32, bits: u32) {
        self.hold |= u64::from(value) << self.count;
        self.count += bits;
        if self.count >= 32 {
            self.bytes
                .extend_from_slice(&(self.hold as u32).to_le_bytes());
            self.hold >>= 32;
            self.count -= 32;
        }
    }

    fn align(&mut self) {
        let used = self.count.div_ceil(8) as usize;
        self.bytes
            .extend_from_slice(&self.hold.to_le_bytes()[..used]);
        self.hold = 0;
        self.count = 0;
    }
}

struct Finder<'a> {
    data: &'a [u8],
    heads: Vec<u32>,
    links: Vec<u32>,
}

impl<'a> Finder<'a> {
    fn new(data: &'a [u8]) -> Finder<'a> {
        Finder {
            data,
            heads: vec![0; 1 << SLOTS],
            links: vec![0; WINDOW],
        }
    }

    #[inline]
    fn slot(&self, at: usize) -> Option<usize> {
        let word = self.data.get(at..)?.first_chunk::<SHORTEST>()?;
        Some((u32::from_le_bytes(*word).wrapping_mul(0x9E37_79B1) >> (32 - SLOTS)) as usize)
    }

    #[inline]
    fn insert(&mut self, at: usize) {
        if let Some(slot) = self.slot(at) {
            self.links[at % WINDOW] = self.heads[slot];
            self.heads[slot] = at as u32;
        }
    }

    #[inline]
    fn search(&self, at: usize, floor: usize) -> Option<(usize, usize)> {
        let mut from = self.heads[self.slot(at)?] as usize;
        let target = &self.data[at..self.data.len().min(at + LONGEST)];
        let mut best = None;
        let mut length = floor;
        let mut distance = 0;
        for _ in 0..TRIES {
            let farther = at.wrapping_sub(from);
            if farther <= distance || farther > WINDOW || length >= target.len() {
                break;
            }
            distance = farther;
            let source = &self.data[from..from + target.len()];
            if source[length] == target[length] {
                let found = common(source, target);
                if found > length {
                    length = found;
                    best = Some((length, distance));
                }
            }
            from = self.links[from % WINDOW] as usize;
        }
        best
    }
}

#[inline]
fn common(left: &[u8], right: &[u8]) -> usize {
    let ((left, left_rest), (right, right_rest)) = (left.as_chunks::<8>(), right.as_chunks::<8>());
    for (index, (left, right)) in left.iter().zip(right).enumerate() {
        let difference = u64::from_le_bytes(*left) ^ u64::from_le_bytes(*right);
        if difference != 0 {
            return 8 * index + (difference.trailing_zeros() / 8) as usize;
        }
    }
    8 * left.len()
        + left_rest
            .iter()
            .zip(right_rest)
            .take_while(|(left, right)| left == right)
            .count()
}

fn distance_code(distance: u32) -> usize {
    if distance < 4 {
        return distance as usize;
    }
    let top = distance.ilog2();
    (2 * top + (distance >> (top - 1) & 1)) as usize
}

fn lengths<const N: usize>(weights: &[u32; N], longest: usize) -> [u8; N] {
    let mut lengths = [0; N];
    let mut leaves: Vec<(u32, usize)> = weights
        .iter()
        .copied()
        .zip(0..)
        .filter(|&(weight, _)| weight > 0)
        .collect();
    leaves.sort_unstable();
    let count = leaves.len();
    if count < 2 {
        for (_, symbol) in leaves {
            lengths[symbol] = 1;
        }
        return lengths;
    }
    let mut nodes: Vec<u32> = leaves.iter().map(|&(weight, _)| weight).collect();
    let mut parents = vec![0; 2 * count - 1];
    let (mut leaf, mut node) = (0, count);
    for parent in count..2 * count - 1 {
        let mut weight = 0;
        for _ in 0..2 {
            let least = if leaf < count && nodes.get(node).is_none_or(|&other| nodes[leaf] <= other)
            {
                &mut leaf
            } else {
                &mut node
            };
            weight += nodes[*least];
            parents[*least] = parent;
            *least += 1;
        }
        nodes.push(weight);
    }
    let mut depths = vec![0; 2 * count - 1];
    for index in (0..2 * count - 2).rev() {
        depths[index] = depths[parents[index]] + 1;
    }
    let mut counts = [0_usize; 16];
    for &depth in &depths[..count] {
        counts[longest.min(depth)] += 1;
    }
    let full = 1 << longest;
    let used: usize = (1..=longest)
        .map(|length| counts[length] << (longest - length))
        .sum();
    for _ in full..used {
        if let Some(length) = (1..longest).rev().find(|&length| counts[length] > 0) {
            counts[longest] -= 1;
            counts[length] -= 1;
            counts[length + 1] += 2;
        }
    }
    let descending = (1..=longest)
        .rev()
        .flat_map(|length| iter::repeat_n(length as u8, counts[length]));
    for ((_, symbol), length) in leaves.into_iter().zip(descending) {
        lengths[symbol] = length;
    }
    lengths
}

fn codes<const N: usize>(lengths: &[u8; N]) -> [(u32, u32); N] {
    let mut counts = [0_u16; 16];
    for &length in lengths {
        counts[usize::from(length)] += 1;
    }
    counts[0] = 0;
    let mut next = [0_u16; 16];
    for length in 1..16 {
        next[length] = (next[length - 1] + counts[length - 1]) << 1;
    }
    lengths.map(|length| {
        if length == 0 {
            return (0, 0);
        }
        let code = next[usize::from(length)];
        next[usize::from(length)] += 1;
        (
            u32::from(code.reverse_bits() >> (16 - length)),
            u32::from(length),
        )
    })
}

fn runs(lengths: &[u8]) -> Vec<(usize, u32, u32)> {
    let mut runs = Vec::new();
    for run in lengths.chunk_by(|left, right| left == right) {
        let symbol = usize::from(run[0]);
        let mut left = run.len();
        if symbol > 0 {
            runs.push((symbol, 0, 0));
            left -= 1;
        }
        while left > 2 {
            let (code, bits, base, most) = match (symbol, left) {
                (0, 11..) => (18, 7, 11, 138),
                (0, _) => (17, 3, 3, 10),
                _ => (16, 2, 3, 6),
            };
            let taken = left.min(most);
            runs.push((code, (taken - base) as u32, bits));
            left -= taken;
        }
        runs.extend(iter::repeat_n((symbol, 0, 0), left));
    }
    runs
}

fn size<const N: usize>(weights: &[u32; N], lengths: &[u8; N]) -> usize {
    weights
        .iter()
        .zip(lengths)
        .map(|(&weight, &length)| weight as usize * usize::from(length))
        .sum()
}

struct Codes {
    literals: [u8; LITERALS],
    distances: [u8; DISTANCES],
}

struct Header {
    literals: usize,
    distances: usize,
    runs: Vec<(usize, u32, u32)>,
    lengths: [u8; 19],
    kept: usize,
    size: usize,
}

impl Header {
    fn new(codes: &Codes) -> Header {
        let literals = codes
            .literals
            .iter()
            .rposition(|&length| length > 0)
            .map_or(257, |last| 257.max(last + 1));
        let distances = codes
            .distances
            .iter()
            .rposition(|&length| length > 0)
            .map_or(1, |last| last + 1);
        let runs = runs(&[&codes.literals[..literals], &codes.distances[..distances]].concat());
        let mut weights = [0; 19];
        for &(symbol, _, _) in &runs {
            weights[symbol] += 1;
        }
        let lengths = lengths(&weights, 7);
        let kept = ORDER
            .iter()
            .rposition(|&symbol| lengths[symbol] > 0)
            .map_or(4, |last| 4.max(last + 1));
        let extra: u32 = runs.iter().map(|&(_, _, bits)| bits).sum();
        Header {
            literals,
            distances,
            size: 14 + 3 * kept + size(&weights, &lengths) + extra as usize,
            runs,
            lengths,
            kept,
        }
    }

    fn write(&self, out: &mut Writer) {
        out.put((self.literals - 257) as u32, 5);
        out.put((self.distances - 1) as u32, 5);
        out.put((self.kept - 4) as u32, 4);
        for &symbol in &ORDER[..self.kept] {
            out.put(u32::from(self.lengths[symbol]), 3);
        }
        let codes = codes(&self.lengths);
        for &(symbol, extra, bits) in &self.runs {
            out.put(codes[symbol].0, codes[symbol].1);
            out.put(extra, bits);
        }
    }
}

fn split(token: u32) -> (usize, usize, u32, u32) {
    let (length, distance) = (token >> 16 & 0xFF, token & 0x7FFF);
    let code = usize::from(LENGTH_CODE[length as usize]);
    let far = distance_code(distance);
    (
        code,
        far,
        length + 3 - u32::from(LENGTH_BASE[code]),
        distance + 1 - u32::from(DISTANCE_BASE[far]),
    )
}

fn stored(out: &mut Writer, data: &[u8], last: bool) {
    let length = data.len() as u16;
    out.put(u32::from(last), 3);
    out.align();
    out.bytes.extend_from_slice(&length.to_le_bytes());
    out.bytes.extend_from_slice(&(!length).to_le_bytes());
    out.bytes.extend_from_slice(data);
}

fn block(out: &mut Writer, tokens: &[u32], data: &[u8], last: bool) {
    let mut literals = [0; LITERALS];
    let mut distances = [0; DISTANCES];
    literals[CLOSE] = 1;
    let mut extra = 0;
    for &token in tokens {
        if token & MATCH == 0 {
            literals[token as usize] += 1;
        } else {
            let (code, far, _, _) = split(token);
            literals[257 + code] += 1;
            distances[far] += 1;
            extra += usize::from(LENGTH_EXTRA[code]) + usize::from(DISTANCE_EXTRA[far]);
        }
    }
    let own = Codes {
        literals: lengths(&literals, 15),
        distances: lengths(&distances, 15),
    };
    let header = Header::new(&own);
    let fixed = Codes {
        literals: array::from_fn(|symbol| match symbol {
            144..=255 => 9,
            256..=279 => 7,
            _ => 8,
        }),
        distances: [5; DISTANCES],
    };
    let cost = |codes: &Codes| {
        size(&literals, &codes.literals) + size(&distances, &codes.distances) + extra
    };
    let (dynamic, preset) = (header.size + cost(&own), cost(&fixed));
    if (1..=STORED).contains(&data.len()) && 8 * (data.len() + 5) < dynamic.min(preset) {
        stored(out, data, last);
        return;
    }
    let chosen = if dynamic < preset {
        out.put(u32::from(last) | 2 << 1, 3);
        header.write(out);
        own
    } else {
        out.put(u32::from(last) | 1 << 1, 3);
        fixed
    };
    let literals = codes(&chosen.literals);
    let distances = codes(&chosen.distances);
    for &token in tokens {
        if token & MATCH == 0 {
            let (code, bits) = literals[token as usize];
            out.put(code, bits);
        } else {
            let (code, far, length, distance) = split(token);
            let (value, bits) = literals[257 + code];
            out.put(value | length << bits, bits + u32::from(LENGTH_EXTRA[code]));
            let (value, bits) = distances[far];
            out.put(
                value | distance << bits,
                bits + u32::from(DISTANCE_EXTRA[far]),
            );
        }
    }
    out.put(literals[CLOSE].0, literals[CLOSE].1);
}

fn compress(out: &mut Writer, data: &[u8]) {
    let mut finder = Finder::new(data);
    let mut tokens = Vec::with_capacity(TOKENS);
    let (mut start, mut at) = (0, 0);
    let mut next = None;
    while at < data.len() {
        if tokens.len() == TOKENS {
            block(out, &tokens, &data[start..at], false);
            tokens.clear();
            start = at;
        }
        let found = next.take().or_else(|| finder.search(at, SHORTEST - 1));
        finder.insert(at);
        if let Some((length, _)) = found
            && length < LAZY
        {
            next = finder.search(at + 1, length);
        }
        match found {
            Some((length, distance)) if next.is_none() => {
                tokens.push(MATCH | ((length - 3) as u32) << 16 | (distance - 1) as u32);
                for position in at + 1..at + length {
                    finder.insert(position);
                }
                at += length;
            }
            _ => {
                tokens.push(u32::from(data[at]));
                at += 1;
            }
        }
    }
    block(out, &tokens, &data[start..], true);
    out.align();
}

#[must_use]
pub fn deflate(data: &[u8]) -> Vec<u8> {
    let mut out = Writer::default();
    compress(&mut out, data);
    out.bytes
}

#[must_use]
pub fn zlib_deflate(data: &[u8]) -> Vec<u8> {
    let mut out = Writer {
        bytes: vec![0x78, 0x9C],
        ..Writer::default()
    };
    compress(&mut out, data);
    out.bytes.extend_from_slice(&adler32(data).to_be_bytes());
    out.bytes
}
