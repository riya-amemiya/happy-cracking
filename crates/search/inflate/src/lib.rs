use std::iter::{self, Empty};
use std::mem;

mod deflate;
#[cfg(test)]
mod tests;

pub use deflate::{deflate, zlib_deflate};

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
const ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];
const ADLER: u32 = 65521;
const WIDTH: u32 = 10;
const LANES: usize = 16;
const BLOCK: usize = 256;
const SPAN: usize = 4096;
const CHUNK: usize = 16;
const ROOM: usize = 258 + 2 * CHUNK;
const INITIAL: usize = 1 << 20;
const LITERAL: u32 = 1 << 4;
const VALUE: u32 = 1 << 5;
const END: u32 = 1 << 6;
const LINK: u32 = 1 << 7;

struct Bits<'a, R> {
    data: &'a [u8],
    at: usize,
    hold: u64,
    count: u32,
    rest: R,
}

impl<'a> Bits<'a, Empty<&'a [u8]>> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            at: 0,
            hold: 0,
            count: 0,
            rest: iter::empty(),
        }
    }
}

impl<'a, R: Iterator<Item = &'a [u8]>> Bits<'a, R> {
    #[inline]
    fn refill(&mut self) {
        if let Some(word) = self.data.get(self.at..).and_then(<[u8]>::first_chunk::<8>) {
            self.hold |= u64::from_le_bytes(*word) << self.count;
            self.at += ((63 - self.count) / 8) as usize;
            self.count |= 0x38;
        } else {
            self.tail();
        }
    }

    #[inline(never)]
    fn tail(&mut self) {
        while self.count < 56 {
            let Some(&byte) = self.data.get(self.at) else {
                let Some(next) = self.rest.next() else {
                    break;
                };
                self.data = next;
                self.at = 0;
                continue;
            };
            self.hold |= u64::from(byte) << self.count;
            self.at += 1;
            self.count += 8;
        }
    }

    #[inline]
    fn consume<const SAFE: bool>(&mut self, need: u32) -> Option<usize> {
        if SAFE && self.count < need {
            return None;
        }
        let value = self.hold & ((1 << need) - 1);
        self.hold >>= need;
        self.count -= need;
        Some(value as usize)
    }

    fn take(&mut self, need: u32) -> Option<usize> {
        if self.count < need {
            self.refill();
        }
        self.consume::<true>(need)
    }

    fn used(&self) -> usize {
        self.at - (self.count / 8) as usize
    }

    fn view(&self) -> Bits<'a, Empty<&'a [u8]>> {
        Bits {
            data: self.data,
            at: self.at,
            hold: self.hold,
            count: self.count,
            rest: iter::empty(),
        }
    }

    fn resume(&mut self, view: &Bits<'a, Empty<&'a [u8]>>) {
        self.at = view.at;
        self.hold = view.hold;
        self.count = view.count;
    }

    fn read(&mut self, mut into: &mut [u8]) -> bool {
        while self.count >= 8
            && let Some((first, rest)) = mem::take(&mut into).split_first_mut()
        {
            *first = self.hold as u8;
            self.hold >>= 8;
            self.count -= 8;
            into = rest;
        }
        loop {
            let ready = (self.data.len() - self.at).min(into.len());
            let (now, later) = mem::take(&mut into).split_at_mut(ready);
            now.copy_from_slice(&self.data[self.at..self.at + ready]);
            self.at += ready;
            into = later;
            if into.is_empty() {
                return true;
            }
            let Some(next) = self.rest.next() else {
                return false;
            };
            self.data = next;
            self.at = 0;
        }
    }
}

enum Symbol {
    Literal,
    Match(usize, usize),
    End,
}

fn spread(slots: &mut [u32], first: usize, stride: usize, entry: u32) {
    let mut slot = first;
    while slot < slots.len() {
        slots[slot] = entry;
        slot += stride;
    }
}

struct Table {
    entries: Vec<u32>,
    width: u32,
}

impl Table {
    fn new(lengths: &[u8], payload: impl Fn(usize) -> u32) -> Option<Table> {
        let mut counts = [0_u16; 16];
        for &length in lengths {
            counts[usize::from(length)] += 1;
        }
        counts[0] = 0;
        counts[1..].iter().try_fold(1_i32, |left, &count| {
            Some((left << 1) - i32::from(count)).filter(|left| *left >= 0)
        })?;
        let mut next = [0_u32; 16];
        for length in 1..16 {
            next[length] = (next[length - 1] + u32::from(counts[length - 1])) << 1;
        }
        let longest = counts.iter().rposition(|&count| count != 0).unwrap_or(1);
        let width = (longest as u32).clamp(1, WIDTH);
        let mut entries = vec![0; 1 << width];
        let mut long = Vec::new();
        for (symbol, &length) in lengths.iter().enumerate() {
            if length == 0 {
                continue;
            }
            let bits = u32::from(length);
            let code = next[usize::from(length)].reverse_bits() >> (32 - bits);
            next[usize::from(length)] += 1;
            let entry = payload(symbol) | bits;
            if bits <= width {
                spread(&mut entries, code as usize, 1 << bits, entry);
            } else {
                long.push((code, bits, entry));
            }
        }
        let mask = (1 << width) - 1;
        long.sort_unstable_by_key(|&(code, bits, _)| (code & mask, bits));
        for group in long.chunk_by(|left, right| left.0 & mask == right.0 & mask) {
            let (first, _, _) = group[0];
            let (_, deepest, _) = group[group.len() - 1];
            let start = entries.len();
            entries[(first & mask) as usize] = LINK | (start as u32) << 16 | (deepest - width);
            entries.resize(start + (1 << (deepest - width)), 0);
            for &(code, bits, entry) in group {
                spread(
                    &mut entries[start..],
                    (code >> width) as usize,
                    1 << (bits - width),
                    entry,
                );
            }
        }
        Some(Table { entries, width })
    }

    #[inline]
    fn find(&self, hold: u64) -> u32 {
        let entry = self.entries[(hold & ((1 << self.width) - 1)) as usize];
        if entry & LINK == 0 {
            return entry;
        }
        let index =
            (entry >> 16) as usize + ((hold >> self.width) & ((1 << (entry & 15)) - 1)) as usize;
        self.entries[index]
    }

    fn decode<'a, R: Iterator<Item = &'a [u8]>>(&self, bits: &mut Bits<'a, R>) -> Option<usize> {
        bits.refill();
        let entry = self.find(bits.hold);
        bits.consume::<true>(entry & 15)?;
        (entry & VALUE != 0).then_some((entry >> 16) as usize)
    }
}

fn stored<'a, R: Iterator<Item = &'a [u8]>>(
    bits: &mut Bits<'a, R>,
    out: &mut Vec<u8>,
    at: &mut usize,
    limit: usize,
) -> Option<()> {
    bits.hold >>= bits.count % 8;
    bits.count -= bits.count % 8;
    if let Some(start) = bits.at.checked_sub((bits.count / 8) as usize) {
        bits.at = start;
        bits.hold = 0;
        bits.count = 0;
    }
    let start = bits.at;
    let mut header = [0; 4];
    if !bits.read(&mut header) {
        return None;
    }
    if header[0] != !header[2] || header[1] != !header[3] {
        bits.at = start;
        return None;
    }
    let length = usize::from(u16::from_le_bytes([header[0], header[1]]));
    let ready = (bits.count / 8) as usize + bits.data.len() - bits.at;
    if ready < length && bits.rest.size_hint().1 == Some(0) {
        bits.at = bits.data.len();
        return None;
    }
    if *at + length > limit {
        return None;
    }
    grow(out, *at + length, limit);
    if !bits.read(&mut out[*at..*at + length]) {
        return None;
    }
    *at += length;
    Some(())
}

fn grow(out: &mut Vec<u8>, end: usize, limit: usize) {
    if end > out.len() {
        out.resize((out.len() * 2).clamp(end, limit.saturating_add(ROOM)), 0);
    }
}

#[inline]
fn chunk(out: &mut [u8], from: usize, to: usize) {
    let bytes: [u8; CHUNK] = *out[from..].first_chunk().unwrap_or(&[0; CHUNK]);
    out[to..][..CHUNK].copy_from_slice(&bytes);
}

#[inline]
fn copy(out: &mut [u8], from: usize, to: usize, length: usize) {
    let distance = to - from;
    if distance >= CHUNK {
        let mut done = 0;
        loop {
            chunk(out, from + done, to + done);
            chunk(out, from + done + CHUNK, to + done + CHUNK);
            done += 2 * CHUNK;
            if done >= length {
                break;
            }
        }
    } else if distance == 1 {
        let bytes = [out[from]; 2 * CHUNK];
        let mut done = 0;
        loop {
            out[to + done..][..2 * CHUNK].copy_from_slice(&bytes);
            done += 2 * CHUNK;
            if done >= length {
                break;
            }
        }
    } else {
        let period = distance * CHUNK.div_ceil(distance);
        let head = period.min(length);
        for index in 0..head {
            out[to + index] = out[from + index];
        }
        let mut done = head;
        while done < length {
            chunk(out, to + done - period, to + done);
            done += CHUNK;
        }
    }
}

#[inline]
fn step<'a, const SAFE: bool, R: Iterator<Item = &'a [u8]>>(
    bits: &mut Bits<'a, R>,
    out: &mut [u8],
    at: &mut usize,
    limit: usize,
    literals: &Table,
    distances: &Table,
) -> Option<Symbol> {
    bits.refill();
    let entry = literals.find(bits.hold);
    bits.consume::<SAFE>(entry & 15)?;
    if entry & LITERAL != 0 {
        if SAFE && *at == limit {
            return None;
        }
        out[*at] = (entry >> 16) as u8;
        *at += 1;
        if !SAFE {
            let next = literals.entries[(bits.hold & ((1 << literals.width) - 1)) as usize];
            if next & (LITERAL | LINK) == LITERAL {
                bits.consume::<false>(next & 15);
                out[*at] = (next >> 16) as u8;
                *at += 1;
            }
        }
        return Some(Symbol::Literal);
    }
    if entry & VALUE == 0 {
        return (entry & END != 0).then_some(Symbol::End);
    }
    let length = (entry >> 16) as usize + bits.consume::<SAFE>((entry >> 8) & 15)?;
    let code = distances.find(bits.hold);
    bits.consume::<SAFE>(code & 15)?;
    if code & VALUE == 0 {
        return None;
    }
    let distance = (code >> 16) as usize + bits.consume::<SAFE>((code >> 8) & 15)?;
    Some(Symbol::Match(length, distance))
}

#[inline]
fn fast(
    bits: &mut Bits<'_, Empty<&[u8]>>,
    out: &mut [u8],
    at: &mut usize,
    limit: usize,
    literals: &Table,
    distances: &Table,
) -> Option<bool> {
    let mut local = Bits {
        data: bits.data,
        at: bits.at,
        hold: bits.hold,
        count: bits.count,
        rest: iter::empty(),
    };
    let mut position = *at;
    let room = limit.min(out.len());
    let result = loop {
        if local.at + 8 > local.data.len() || position + ROOM > room {
            break Some(false);
        }
        match step::<false, _>(&mut local, out, &mut position, limit, literals, distances) {
            Some(Symbol::Literal) => {}
            Some(Symbol::Match(length, distance)) if distance <= position => {
                copy(out, position - distance, position, length);
                position += length;
            }
            Some(Symbol::End) => break Some(true),
            _ => break None,
        }
    };
    bits.at = local.at;
    bits.hold = local.hold;
    bits.count = local.count;
    *at = position;
    result
}

fn block<'a, R: Iterator<Item = &'a [u8]>>(
    bits: &mut Bits<'a, R>,
    out: &mut Vec<u8>,
    at: &mut usize,
    limit: usize,
    literals: &Table,
    distances: &Table,
) -> Option<()> {
    loop {
        grow(out, *at + ROOM, limit);
        let mut view = bits.view();
        let done = fast(&mut view, out, at, limit, literals, distances);
        bits.resume(&view);
        if done? {
            return Some(());
        }
        grow(out, *at + ROOM, limit);
        match step::<true, _>(bits, out, at, limit, literals, distances)? {
            Symbol::Literal => {}
            Symbol::Match(length, distance) => {
                if distance > *at || *at + length > limit {
                    return None;
                }
                for index in *at..*at + length {
                    out[index] = out[index - distance];
                }
                *at += length;
            }
            Symbol::End => return Some(()),
        }
    }
}

fn literal(symbol: usize) -> u32 {
    match symbol {
        0..=255 => LITERAL | (symbol as u32) << 16,
        256 => END,
        257..=285 => {
            VALUE
                | u32::from(LENGTH_BASE[symbol - 257]) << 16
                | u32::from(LENGTH_EXTRA[symbol - 257]) << 8
        }
        _ => 0,
    }
}

fn distance(symbol: usize) -> u32 {
    DISTANCE_BASE.get(symbol).map_or(0, |&base| {
        VALUE | u32::from(base) << 16 | u32::from(DISTANCE_EXTRA[symbol]) << 8
    })
}

fn fixed() -> Option<(Table, Table)> {
    let mut lengths = [8_u8; 288];
    lengths[144..256].fill(9);
    lengths[256..280].fill(7);
    Some((
        Table::new(&lengths, literal)?,
        Table::new(&[5; 30], distance)?,
    ))
}

fn dynamic<'a, R: Iterator<Item = &'a [u8]>>(bits: &mut Bits<'a, R>) -> Option<(Table, Table)> {
    let literals = bits.take(5)? + 257;
    let distances = bits.take(5)? + 1;
    let codes = bits.take(4)? + 4;
    if literals > 286 || distances > 30 {
        return None;
    }
    let mut code_lengths = [0_u8; 19];
    for &index in &ORDER[..codes] {
        code_lengths[index] = bits.take(3)? as u8;
    }
    let code = Table::new(&code_lengths, |symbol| VALUE | (symbol as u32) << 16)?;
    let mut lengths = [0_u8; 316];
    let mut index = 0;
    while index < literals + distances {
        let (value, repeat) = match code.decode(bits)? {
            symbol @ 0..=15 => (symbol as u8, 1),
            16 => (*lengths.get(index.checked_sub(1)?)?, 3 + bits.take(2)?),
            17 => (0, 3 + bits.take(3)?),
            _ => (0, 11 + bits.take(7)?),
        };
        if index + repeat > literals + distances {
            return None;
        }
        lengths[index..index + repeat].fill(value);
        index += repeat;
    }
    if lengths[256] == 0 {
        return None;
    }
    Some((
        Table::new(&lengths[..literals], literal)?,
        Table::new(&lengths[literals..literals + distances], distance)?,
    ))
}

fn blocks<'a, R: Iterator<Item = &'a [u8]>>(
    bits: &mut Bits<'a, R>,
    out: &mut Vec<u8>,
    at: &mut usize,
    limit: usize,
) -> Option<()> {
    loop {
        let last = bits.take(1)? == 1;
        match bits.take(2)? {
            0 => stored(bits, out, at, limit)?,
            1 => {
                let (literals, distances) = fixed()?;
                block(bits, out, at, limit, &literals, &distances)?;
            }
            2 => {
                let (literals, distances) = dynamic(bits)?;
                block(bits, out, at, limit, &literals, &distances)?;
            }
            _ => return None,
        }
        if last {
            return Some(());
        }
    }
}

fn raw(data: &[u8], limit: usize, initial: usize) -> Option<(Vec<u8>, usize)> {
    let mut bits = Bits::new(data);
    let mut out = vec![0; limit.min(initial) + ROOM];
    let mut at = 0;
    blocks(&mut bits, &mut out, &mut at, limit)?;
    out.truncate(at);
    Some((out, bits.used()))
}

fn adler32(data: &[u8]) -> u32 {
    let (low, high) = data.chunks(SPAN).fold((1, 0), |(low, high), chunk| {
        let (blocks, rest) = chunk.as_chunks::<BLOCK>();
        let mut sums = [0_u32; LANES];
        let mut totals = [0_u32; LANES];
        for block in blocks {
            let mut inner = [0_u16; LANES];
            let mut running = [0_u16; LANES];
            for group in block.as_chunks::<LANES>().0 {
                for ((sum, run), &byte) in inner.iter_mut().zip(&mut running).zip(group) {
                    *sum += u16::from(byte);
                    *run += *sum;
                }
            }
            for (((sum, total), &inner), &running) in
                sums.iter_mut().zip(&mut totals).zip(&inner).zip(&running)
            {
                *total += *sum * (BLOCK / LANES) as u32 + u32::from(running);
                *sum += u32::from(inner);
            }
        }
        let low = u64::from(low);
        let high = u64::from(high)
            + (blocks.len() * BLOCK) as u64 * low
            + LANES as u64 * totals.iter().map(|&total| u64::from(total)).sum::<u64>()
            - sums
                .iter()
                .zip(0..)
                .map(|(&sum, lane)| u64::from(sum) * lane)
                .sum::<u64>();
        let low = low + sums.iter().map(|&sum| u64::from(sum)).sum::<u64>();
        let (low, high) = rest.iter().fold((low, high), |(low, high), &byte| {
            (low + u64::from(byte), high + low + u64::from(byte))
        });
        (
            (low % u64::from(ADLER)) as u32,
            (high % u64::from(ADLER)) as u32,
        )
    });
    high << 16 | low
}

#[must_use]
pub fn inflate(data: &[u8], limit: usize) -> Option<Vec<u8>> {
    raw(data, limit, INITIAL).map(|(out, _)| out)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Prefix {
    Complete(Vec<u8>),
    Truncated,
    Invalid,
}

#[must_use]
pub fn inflate_prefix(data: &[u8], limit: usize, size: usize) -> Prefix {
    let mut bits = Bits::new(data);
    let mut out = vec![0; limit.min(size) + ROOM];
    let mut at = 0;
    if blocks(&mut bits, &mut out, &mut at, limit).is_some() {
        out.truncate(at);
        Prefix::Complete(out)
    } else if bits.at >= data.len() {
        Prefix::Truncated
    } else {
        Prefix::Invalid
    }
}

#[must_use]
pub fn inflate_pieces<'a>(
    pieces: impl IntoIterator<Item = &'a [u8]>,
    limit: usize,
    size: usize,
) -> Option<Vec<u8>> {
    let mut rest = pieces.into_iter();
    let mut bits = Bits {
        data: rest.next().unwrap_or_default(),
        at: 0,
        hold: 0,
        count: 0,
        rest,
    };
    let mut out = vec![0; limit.min(size) + ROOM];
    let mut at = 0;
    blocks(&mut bits, &mut out, &mut at, limit)?;
    out.truncate(at);
    Some(out)
}

#[must_use]
pub fn zlib(data: &[u8], limit: usize) -> Option<Vec<u8>> {
    let (header, rest) = data.split_first_chunk::<2>()?;
    if header[0] & 0x0F != 8 || u16::from_be_bytes(*header) % 31 != 0 || header[1] & 0x20 != 0 {
        return None;
    }
    let (out, used) = raw(rest, limit, INITIAL)?;
    let (check, _) = rest.get(used..)?.split_first_chunk::<4>()?;
    (u32::from_be_bytes(*check) == adler32(&out)).then_some(out)
}
