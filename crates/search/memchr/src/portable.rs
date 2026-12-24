use crate::{BLOCK, LANE, WIDE, exact_zeros, first_zero, load, splat};

pub(crate) const LEAST: usize = BLOCK;
const INDEX: [u8; BLOCK] = {
    let mut index = [0; BLOCK];
    let mut i = 0;
    while i < BLOCK {
        index[i] = i as u8;
        i += 1;
    }
    index
};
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

#[inline]
pub(crate) fn memchr(n: u8, hay: &[u8]) -> Option<usize> {
    find(hay, |b| b ^ n, |b| b == n, |w| first_zero(w ^ splat(n)))
}

#[inline]
pub(crate) fn memchr2(a: u8, b: u8, hay: &[u8]) -> Option<usize> {
    find(
        hay,
        |x| (x ^ a).min(x ^ b),
        |x| u8::from(x == a) | u8::from(x == b) != 0,
        |w| first_zero(w ^ splat(a)) | first_zero(w ^ splat(b)),
    )
}

#[inline]
pub(crate) fn memchr3(a: u8, b: u8, c: u8, hay: &[u8]) -> Option<usize> {
    find(
        hay,
        |x| (x ^ a).min(x ^ b).min(x ^ c),
        |x| u8::from(x == a) | u8::from(x == b) | u8::from(x == c) != 0,
        |w| first_zero(w ^ splat(a)) | first_zero(w ^ splat(b)) | first_zero(w ^ splat(c)),
    )
}

#[inline]
pub(crate) fn memrchr(n: u8, hay: &[u8]) -> Option<usize> {
    let hit = |b| b == n;
    let len = hay.len();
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

#[inline]
fn find(
    hay: &[u8],
    miss: impl Fn(u8) -> u8 + Copy,
    hit: impl Fn(u8) -> bool + Copy,
    zeros: impl Fn(u64) -> u64 + Copy,
) -> Option<usize> {
    let len = hay.len();
    let first = hay.first_chunk::<BLOCK>()?;
    if let Some(i) = head(first, miss, zeros) {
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

#[inline]
fn head(first: &[u8; BLOCK], miss: impl Fn(u8) -> u8, zeros: impl Fn(u64) -> u64) -> Option<usize> {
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

#[inline]
fn first_in(block: &[u8; BLOCK], hit: impl Fn(u8) -> bool) -> usize {
    let mut at = 0;
    for (&b, &i) in block.iter().zip(&DOWN) {
        at = at.max(if hit(b) { i } else { 0 });
    }
    BLOCK - usize::from(at)
}

#[inline]
fn last_in(block: &[u8; BLOCK], hit: impl Fn(u8) -> bool) -> usize {
    let mut at = 0;
    for (&b, &i) in block.iter().zip(&INDEX) {
        at = at.max(if hit(b) { i } else { 0 });
    }
    usize::from(at)
}
