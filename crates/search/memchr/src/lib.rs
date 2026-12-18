pub mod memmem;
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
pub(crate) mod simd;

#[cfg(test)]
mod tests;

const LANE: usize = 16;
const BLOCK: usize = 64;
const WIDE: usize = 128;
const ROUNDS: usize = 255;
const LO: u64 = 0x0101_0101_0101_0101;
const HI: u64 = 0x8080_8080_8080_8080;
const LOW7: u64 = 0x7f7f_7f7f_7f7f_7f7f;
#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
const INDEX: [u8; BLOCK] = {
    let mut index = [0; BLOCK];
    let mut i = 0;
    while i < BLOCK {
        index[i] = i as u8;
        i += 1;
    }
    index
};
#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
const DOWN: [u8; BLOCK] = {
    let mut down = [0; BLOCK];
    let mut i = 0;
    while i < BLOCK {
        down[i] = (BLOCK - i) as u8;
        i += 1;
    }
    down
};

macro_rules! any {
    ($block:expr, $hit:expr) => {{
        let mut found = false;
        for &b in $block {
            found |= $hit(b);
        }
        found
    }};
}

#[must_use]
pub fn memchr(n: u8, hay: &[u8]) -> Option<usize> {
    find(hay, |b| b ^ n, |b| b == n, |w| first_zero(w ^ splat(n)))
}

#[must_use]
pub fn memchr2(a: u8, b: u8, hay: &[u8]) -> Option<usize> {
    find(
        hay,
        |x| (x ^ a).min(x ^ b),
        |x| u8::from(x == a) | u8::from(x == b) != 0,
        |w| first_zero(w ^ splat(a)) | first_zero(w ^ splat(b)),
    )
}

#[must_use]
pub fn memchr3(a: u8, b: u8, c: u8, hay: &[u8]) -> Option<usize> {
    find(
        hay,
        |x| (x ^ a).min(x ^ b).min(x ^ c),
        |x| u8::from(x == a) | u8::from(x == b) | u8::from(x == c) != 0,
        |w| first_zero(w ^ splat(a)) | first_zero(w ^ splat(b)) | first_zero(w ^ splat(c)),
    )
}

#[must_use]
pub fn memrchr(n: u8, hay: &[u8]) -> Option<usize> {
    let hit = |b| b == n;
    let len = hay.len();
    if len < 8 {
        return hay.iter().rposition(|&b| b == n);
    }
    if len < LANE {
        return last_word(hay, n);
    }
    if len < BLOCK {
        return windows(hay, |b| b ^ n).then(|| last_word(hay, n)).flatten();
    }
    let last = hay.last_chunk::<BLOCK>()?;
    if let Some(i) = tail(last, n) {
        return Some(len - BLOCK + i);
    }
    let end = len - BLOCK;
    let mut rest = &hay[..end + (BLOCK - (hay.as_ptr().addr() + end) % BLOCK) % BLOCK];
    while let Some((head, wide)) = rest.split_last_chunk::<WIDE>() {
        if any!(wide, hit) {
            let blocks = wide.as_chunks::<BLOCK>().0;
            let k = usize::from(any!(&blocks[1], hit));
            return Some(head.len() + k * BLOCK + last_in(&blocks[k], hit));
        }
        rest = head;
    }
    let mut end = rest.len();
    while let Some(block) = hay[..end].last_chunk::<BLOCK>() {
        if any!(block, hit) {
            return Some(end - BLOCK + last_in(block, hit));
        }
        end -= BLOCK;
    }
    if end == 0 {
        return None;
    }
    let block = hay.first_chunk::<BLOCK>()?;
    any!(block, hit).then(|| last_in(block, hit))
}

#[must_use]
pub fn count(n: u8, hay: &[u8]) -> usize {
    if hay.len() < BLOCK {
        return count_words(n, hay);
    }
    let skip = if hay.len() < 8 * WIDE {
        0
    } else {
        (BLOCK - hay.as_ptr().addr() % BLOCK) % BLOCK
    };
    let (head, body) = hay.split_at(skip);
    let (body, rest) = body.split_at(body.len() / BLOCK * BLOCK);
    let mut total = count_words(n, head) + count_words(n, rest);
    for group in body.chunks(BLOCK * ROUNDS) {
        let mut hits = [0u8; BLOCK];
        for block in group.as_chunks::<BLOCK>().0 {
            for (slot, &b) in hits.iter_mut().zip(block) {
                *slot = slot.wrapping_add(u8::from(b == n));
            }
        }
        total += sum(hits);
    }
    total
}

#[inline]
fn count_words(n: u8, bytes: &[u8]) -> usize {
    let Some(last) = bytes.last_chunk::<8>() else {
        return bytes.iter().map(|&b| usize::from(b == n)).sum();
    };
    let (words, rest) = bytes.as_chunks::<8>();
    let mut ones = 0;
    for word in words {
        ones += exact_zeros(load(word) ^ splat(n)) >> 7;
    }
    let tail = rest.len();
    if tail > 0 {
        ones += (exact_zeros(u64::from_le_bytes(*last) ^ splat(n)) >> 7) >> (8 * (8 - tail));
    }
    (ones.wrapping_mul(LO) >> 56) as usize
}

#[must_use]
#[inline]
pub fn frequency(byte: u8) -> u32 {
    u32::from(RANKS[usize::from(byte)])
}

const RANKS: [u8; 256] = {
    let mut ranks = [0; 256];
    let mut i = 0;
    while i < ranks.len() {
        ranks[i] = rank(i as u8);
        i += 1;
    }
    ranks
};

const fn rank(byte: u8) -> u8 {
    match byte {
        b' ' => 150,
        b'e' => 90,
        b't' => 65,
        b'a' => 60,
        b'o' | b'i' | b'n' => 55,
        b's' | b'r' => 50,
        b'h' => 35,
        b'l' => 32,
        b'd' => 30,
        b'c' => 25,
        b'u' => 22,
        b'm' | b'\n' => 20,
        b'f' => 18,
        b'p' => 16,
        b'g' => 15,
        b'w' => 13,
        b'y' => 12,
        b'b' => 11,
        b'0'..=b'9' => 10,
        b'v' => 8,
        b'A'..=b'Z' => rank(byte.to_ascii_lowercase()) / 10 + 1,
        b'k' | b'.' | b',' | b'_' | b'-' | b'/' | b':' | b'(' | b')' | b'=' => 5,
        b'!'..=b'~' => 2,
        _ => 1,
    }
}

#[inline]
fn find(
    hay: &[u8],
    miss: impl Fn(u8) -> u8 + Copy,
    hit: impl Fn(u8) -> bool + Copy,
    zeros: impl Fn(u64) -> u64 + Copy,
) -> Option<usize> {
    let len = hay.len();
    let Some(first) = hay.first_chunk::<BLOCK>() else {
        return small(hay, miss, hit, zeros);
    };
    if let Some(i) = head(first, miss, hit, zeros) {
        return Some(i);
    }
    let mut rest = &hay[BLOCK - (hay.as_ptr().addr() + BLOCK) % BLOCK..];
    while let Some((wide, tail)) = rest.split_first_chunk::<WIDE>() {
        if any!(wide, hit) {
            let blocks = wide.as_chunks::<BLOCK>().0;
            let k = usize::from(!any!(&blocks[0], hit));
            return Some(len - rest.len() + k * BLOCK + first_in(&blocks[k], hit));
        }
        rest = tail;
    }
    let mut at = len - rest.len();
    while let Some(block) = hay[at..].first_chunk::<BLOCK>() {
        if any!(block, hit) {
            return Some(at + first_in(block, hit));
        }
        at += BLOCK;
    }
    if at == len {
        return None;
    }
    let last = len - BLOCK;
    let block = hay[last..].first_chunk::<BLOCK>()?;
    any!(block, hit).then(|| last + first_in(block, hit))
}

#[inline(never)]
fn small(
    hay: &[u8],
    miss: impl Fn(u8) -> u8 + Copy,
    hit: impl Fn(u8) -> bool + Copy,
    zeros: impl Fn(u64) -> u64 + Copy,
) -> Option<usize> {
    if hay.len() < LANE {
        if hay.len() < 8 {
            return hay.iter().position(|&b| hit(b));
        }
        return first_word(hay, zeros);
    }
    windows(hay, miss).then(|| first_word(hay, zeros)).flatten()
}

#[inline]
fn windows(hay: &[u8], miss: impl Fn(u8) -> u8 + Copy) -> bool {
    if hay.len() < 2 * LANE {
        ends::<LANE>(hay, miss)
    } else {
        ends::<{ 2 * LANE }>(hay, miss)
    }
}

#[inline]
fn ends<const W: usize>(hay: &[u8], miss: impl Fn(u8) -> u8) -> bool {
    let (Some(first), Some(last)) = (hay.first_chunk::<W>(), hay.last_chunk::<W>()) else {
        return false;
    };
    let mut low = [u8::MAX; W];
    for (slot, (&a, &b)) in low.iter_mut().zip(first.iter().zip(last)) {
        *slot = miss(a).min(miss(b));
    }
    low.iter().fold(0, |found, &b| found | u8::from(b == 0)) != 0
}

#[inline]
fn first_word(hay: &[u8], zeros: impl Fn(u64) -> u64) -> Option<usize> {
    let mut at = 0;
    while let Some(word) = hay[at..].first_chunk::<8>() {
        let z = zeros(u64::from_le_bytes(*word));
        if z != 0 {
            return Some(at + (z.trailing_zeros() / 8) as usize);
        }
        at += 8;
    }
    if at == hay.len() {
        return None;
    }
    let last = hay.len() - 8;
    let z = zeros(u64::from_le_bytes(*hay[last..].first_chunk::<8>()?));
    (z != 0).then(|| last + (z.trailing_zeros() / 8) as usize)
}

#[inline]
fn last_word(hay: &[u8], n: u8) -> Option<usize> {
    let mut end = hay.len();
    while let Some(word) = hay[..end].last_chunk::<8>() {
        let z = exact_zeros(u64::from_le_bytes(*word) ^ splat(n));
        if z != 0 {
            return Some(end - 1 - (z.leading_zeros() / 8) as usize);
        }
        end -= 8;
    }
    if end == 0 {
        return None;
    }
    let z = exact_zeros(u64::from_le_bytes(*hay.first_chunk::<8>()?) ^ splat(n));
    (z != 0).then(|| 7 - (z.leading_zeros() / 8) as usize)
}

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[inline]
fn head(
    first: &[u8; BLOCK],
    _: impl Fn(u8) -> u8,
    hit: impl Fn(u8) -> bool,
    _: impl Fn(u64) -> u64,
) -> Option<usize> {
    let (halves, _) = first.as_chunks::<{ BLOCK / 2 }>();
    for (k, half) in halves.iter().enumerate() {
        let m = marks(half, &hit);
        if m != 0 {
            return Some(k * BLOCK / 2 + m.trailing_zeros() as usize);
        }
    }
    None
}

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
#[inline]
fn head(
    first: &[u8; BLOCK],
    miss: impl Fn(u8) -> u8,
    _: impl Fn(u8) -> bool,
    zeros: impl Fn(u64) -> u64,
) -> Option<usize> {
    let (lanes, _) = first.as_chunks::<LANE>();
    for (k, lane) in lanes.iter().enumerate() {
        if any!(lane, |b| miss(b) == 0) {
            let (lo, hi) = lane.split_at(8);
            let z = zeros(load(lo));
            let bit = if z == 0 {
                64 + zeros(load(hi)).trailing_zeros()
            } else {
                z.trailing_zeros()
            };
            return Some(k * LANE + (bit / 8) as usize);
        }
    }
    None
}

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[inline]
fn tail(last: &[u8; BLOCK], n: u8) -> Option<usize> {
    let (halves, _) = last.as_chunks::<{ BLOCK / 2 }>();
    for (k, half) in halves.iter().enumerate().rev() {
        let m = marks(half, |b| b == n);
        if m != 0 {
            return Some(k * BLOCK / 2 + 63 - m.leading_zeros() as usize);
        }
    }
    None
}

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
#[inline]
fn tail(last: &[u8; BLOCK], n: u8) -> Option<usize> {
    let (lanes, _) = last.as_chunks::<LANE>();
    for (k, lane) in lanes.iter().enumerate().rev() {
        if any!(lane, |b| b == n) {
            let (lo, hi) = lane.split_at(8);
            let z = exact_zeros(load(hi) ^ splat(n));
            let bit = if z == 0 {
                64 + exact_zeros(load(lo) ^ splat(n)).leading_zeros()
            } else {
                z.leading_zeros()
            };
            return Some(k * LANE + LANE - 1 - (bit / 8) as usize);
        }
    }
    None
}

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[inline]
fn first_in(block: &[u8; BLOCK], hit: impl Fn(u8) -> bool) -> usize {
    marks(block, hit).trailing_zeros() as usize
}

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[inline]
fn last_in(block: &[u8; BLOCK], hit: impl Fn(u8) -> bool) -> usize {
    BLOCK - 1 - marks(block, hit).leading_zeros() as usize
}

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
#[inline]
fn first_in(block: &[u8; BLOCK], hit: impl Fn(u8) -> bool) -> usize {
    let mut at = 0;
    for (&b, &i) in block.iter().zip(&DOWN) {
        at = at.max(if hit(b) { i } else { 0 });
    }
    BLOCK - usize::from(at)
}

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
#[inline]
fn last_in(block: &[u8; BLOCK], hit: impl Fn(u8) -> bool) -> usize {
    let mut at = 0;
    for (&b, &i) in block.iter().zip(&INDEX) {
        at = at.max(if hit(b) { i } else { 0 });
    }
    usize::from(at)
}

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[inline]
fn marks<const N: usize>(block: &[u8; N], hit: impl Fn(u8) -> bool) -> u64 {
    let mut v = [0u8; N];
    for (slot, &b) in v.iter_mut().zip(block) {
        *slot = 0u8.wrapping_sub(u8::from(hit(b)));
    }
    simd::high_bits(&v)
}

#[inline]
fn sum(hits: [u8; BLOCK]) -> usize {
    let mut total = 0;
    for word in hits.as_chunks::<8>().0 {
        let w = load(word);
        let pairs = (w & 0x00ff_00ff_00ff_00ff) + ((w >> 8) & 0x00ff_00ff_00ff_00ff);
        total += (pairs.wrapping_mul(0x0001_0001_0001_0001) >> 48) as usize;
    }
    total
}

#[inline]
fn load(word: &[u8]) -> u64 {
    let mut bytes = [0; 8];
    bytes.copy_from_slice(word);
    u64::from_le_bytes(bytes)
}

#[inline]
const fn splat(n: u8) -> u64 {
    LO * n as u64
}

#[inline]
const fn first_zero(x: u64) -> u64 {
    x.wrapping_sub(LO) & !x & HI
}

#[inline]
const fn exact_zeros(x: u64) -> u64 {
    !(((x & LOW7) + LOW7) | x | LOW7)
}
