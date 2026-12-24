const LSB: u64 = 0x0101_0101_0101_0101;
const MSB: u64 = 0x8080_8080_8080_8080;
const BLOCK: usize = 32;
const LANE: usize = 16;
const WORD: usize = 8;
pub(crate) const SHORT: usize = 16;

macro_rules! hits {
    ($x:expr, $b:expr) => {{
        let mut found = false;
        for &a in $x.iter() {
            found |= a == $b;
        }
        found
    }};
    ($x:expr, $y:expr, $b1:expr, $b2:expr) => {{
        let mut found = false;
        for (&a, &c) in $x.iter().zip($y) {
            found |= u8::from(a == $b1) & u8::from(c == $b2) != 0;
        }
        found
    }};
    ($x:expr, $y:expr, $z:expr, $b1:expr, $b2:expr, $b3:expr) => {{
        let mut found = false;
        for ((&a, &c), &e) in $x.iter().zip($y).zip($z) {
            found |= u8::from(a == $b1) & u8::from(c == $b2) & u8::from(e == $b3) != 0;
        }
        found
    }};
}

#[cfg(not(target_arch = "x86_64"))]
mod portable;

#[derive(Clone, Debug)]
pub struct Finder {
    needle: Box<[u8]>,
    pub(crate) i1: usize,
    pub(crate) i2: usize,
    pub(crate) b1: u8,
    pub(crate) b2: u8,
    head: [u64; 2],
    mask: [u64; 2],
}

impl Finder {
    #[must_use]
    pub fn new(needle: &[u8]) -> Finder {
        let (i1, i2) = pair(needle);
        let byte = |i: usize| needle.get(i).copied().unwrap_or(0);
        Finder {
            needle: needle.into(),
            i1,
            i2,
            b1: byte(i1),
            b2: byte(i2),
            head: [word(needle, 0), word(needle, WORD)],
            mask: [ones(needle.len()), ones(needle.len().saturating_sub(WORD))],
        }
    }

    #[must_use]
    pub fn needle(&self) -> &[u8] {
        &self.needle
    }

    #[must_use]
    #[inline]
    pub fn find(&self, hay: &[u8]) -> Option<usize> {
        let n = self.needle.len();
        if n < 2 {
            return if n == 0 {
                Some(0)
            } else {
                crate::memchr(self.needle[0], hay)
            };
        }
        let count = (hay.len() + 1).checked_sub(n)?;
        if count < BLOCK {
            self.near(hay, count)
        } else {
            self.far(hay, count)
        }
    }

    #[inline(never)]
    pub fn find_many(&self, hay: &[u8], at: usize, out: &mut [usize]) -> (usize, usize) {
        let (found, p) = self.batch(hay, at, out);
        if found > 0 {
            return (found, p);
        }
        let Some(slot) = out.first_mut() else {
            return (0, at);
        };
        match hay.get(p..).and_then(|rest| self.find(rest)) {
            Some(i) => {
                *slot = p + i;
                (1, p + i + 1)
            }
            None => (0, hay.len()),
        }
    }

    #[inline(never)]
    fn near(&self, hay: &[u8], count: usize) -> Option<usize> {
        let a = &hay[self.i1..self.i1 + count];
        let c = &hay[self.i2..self.i2 + count];
        if count >= LANE {
            self.lanes(hay, a, c, 0, &mut 0)
        } else if count >= WORD {
            self.words(hay, a, c)
        } else {
            (0..count).find(|&q| a[q] == self.b1 && c[q] == self.b2 && self.verify(hay, q, &mut 0))
        }
    }

    fn lanes(
        &self,
        hay: &[u8],
        a: &[u8],
        c: &[u8],
        mut p: usize,
        work: &mut usize,
    ) -> Option<usize> {
        let count = a.len();
        while let (Some(x), Some(y)) = (a[p..].first_chunk::<LANE>(), c[p..].first_chunk()) {
            if hits!(x, y, self.b1, self.b2)
                && let Some(q) = self.lane(hay, x, y, p, 0, work)
            {
                return Some(q);
            }
            p += LANE;
        }
        if p < count {
            let (x, y) = (a.last_chunk::<LANE>()?, c.last_chunk()?);
            if hits!(x, y, self.b1, self.b2) {
                return self.lane(hay, x, y, count - LANE, p, work);
            }
        }
        None
    }

    #[inline]
    fn lane(
        &self,
        hay: &[u8],
        x: &[u8; LANE],
        y: &[u8; LANE],
        start: usize,
        skip: usize,
        work: &mut usize,
    ) -> Option<usize> {
        let mut m = self.mask(x, y);
        while m != 0 {
            let q = start + (m.trailing_zeros() / 8) as usize;
            if q >= skip && self.verify(hay, q, work) {
                return Some(q);
            }
            m &= m - 1;
        }
        None
    }

    #[inline]
    fn mask(&self, x: &[u8; LANE], y: &[u8; LANE]) -> u128 {
        let w1 = u64::from(self.b1) * LSB;
        let w2 = u64::from(self.b2) * LSB;
        let lo = zeros((load(x, 0) ^ w1) | (load(y, 0) ^ w2));
        let hi = zeros((load(x, WORD) ^ w1) | (load(y, WORD) ^ w2));
        u128::from(lo) | (u128::from(hi) << 64)
    }

    #[inline]
    fn words(&self, hay: &[u8], x: &[u8], y: &[u8]) -> Option<usize> {
        let w1 = u64::from(self.b1) * LSB;
        let w2 = u64::from(self.b2) * LSB;
        let tail = x.len() - WORD;
        for (at, skip) in [(0, 0), (tail, WORD)] {
            let mut z = zeros((load(x, at) ^ w1) | (load(y, at) ^ w2));
            while z != 0 {
                let q = at + (z.trailing_zeros() / 8) as usize;
                if q >= skip && self.verify(hay, q, &mut 0) {
                    return Some(q);
                }
                z &= z - 1;
            }
        }
        None
    }

    #[inline]
    fn verify(&self, hay: &[u8], q: usize, work: &mut usize) -> bool {
        let needle = &*self.needle;
        let n = needle.len();
        let h = &hay[q..q + n];
        if n <= SHORT {
            return short_eq(h, needle);
        }
        long_eq(h, needle, work)
    }

    #[cfg(target_arch = "x86_64")]
    #[inline]
    fn head_eq(&self, lo: u64, hi: u64) -> bool {
        let [h0, h1] = self.head;
        let [m0, m1] = self.mask;
        ((lo & m0) ^ h0) | ((hi & m1) ^ h1) == 0
    }

    #[cfg(target_arch = "x86_64")]
    #[inline]
    pub(crate) fn starts(&self, hay: &[u8], q: usize) -> bool {
        hay[q..]
            .first_chunk::<SHORT>()
            .is_some_and(|w| self.head_eq(load(w, 0), load(w, WORD)))
    }

    #[cfg(target_arch = "x86_64")]
    #[inline]
    pub(crate) fn check<const LONG: bool>(&self, hay: &[u8], q: usize, work: &mut usize) -> bool {
        let at = q.min(hay.len() - SHORT);
        let w = u128::from(load(hay, at)) | u128::from(load(hay, at + WORD)) << 64;
        let w = w >> (8 * (q - at));
        if !self.head_eq(w as u64, (w >> 64) as u64) {
            return false;
        }
        if !LONG {
            return true;
        }
        let n = self.needle.len();
        *work += n;
        hay[q + SHORT..q + n] == self.needle[SHORT..]
    }

    #[cold]
    #[inline(never)]
    pub(crate) fn two_way(&self, hay: &[u8], from: usize) -> Option<usize> {
        TwoWay::new(&self.needle).find(&self.needle, hay, from)
    }
}

fn long_eq(h: &[u8], needle: &[u8], work: &mut usize) -> bool {
    if load(h, 0) != load(needle, 0) || load(h, 8) != load(needle, 8) {
        *work += SHORT;
        return false;
    }
    *work += needle.len();
    h[SHORT..] == needle[SHORT..]
}

fn word(s: &[u8], at: usize) -> u64 {
    let mut w = [0; WORD];
    for (slot, &b) in w.iter_mut().zip(s.iter().skip(at)) {
        *slot = b;
    }
    u64::from_le_bytes(w)
}

fn ones(n: usize) -> u64 {
    if n >= WORD {
        u64::MAX
    } else {
        (1u64 << (8 * n)) - 1
    }
}

#[inline]
fn load(s: &[u8], i: usize) -> u64 {
    u64::from_le_bytes(s[i..i + 8].try_into().unwrap())
}

#[inline]
fn zeros(x: u64) -> u64 {
    !((x & !MSB).wrapping_add(!MSB) | x) & MSB
}

#[inline]
fn short_eq(a: &[u8], b: &[u8]) -> bool {
    let n = a.len();
    if n >= 8 {
        load(a, 0) == load(b, 0) && load(a, n - 8) == load(b, n - 8)
    } else if n >= 4 {
        let w = |s: &[u8], i: usize| u32::from_le_bytes(s[i..i + 4].try_into().unwrap());
        w(a, 0) == w(b, 0) && w(a, n - 4) == w(b, n - 4)
    } else {
        let w = |s: &[u8], i: usize| u16::from_le_bytes(s[i..i + 2].try_into().unwrap());
        w(a, 0) == w(b, 0) && w(a, n - 2) == w(b, n - 2)
    }
}

fn pair(needle: &[u8]) -> (usize, usize) {
    if needle.len() < 2 {
        return (0, 0);
    }
    let mut i1 = 0;
    let mut low = u32::MAX;
    for (i, &b) in needle.iter().enumerate() {
        let rank = crate::frequency(b);
        if rank < low {
            low = rank;
            i1 = i;
        }
    }
    let b1 = needle[i1];
    let mut i2 = usize::from(i1 == 0);
    let (mut low, mut far) = (u32::MAX, 0);
    for (i, &b) in needle.iter().enumerate() {
        let (rank, gap) = (crate::frequency(b), i.abs_diff(i1));
        if b != b1 && (rank < low || rank == low && gap > far) {
            (low, far, i2) = (rank, gap, i);
        }
    }
    (i1, i2)
}

#[derive(Clone, Copy, Debug)]
struct TwoWay {
    critical: usize,
    period: usize,
    periodic: bool,
    byteset: u64,
}

impl TwoWay {
    fn new(needle: &[u8]) -> TwoWay {
        let byteset = needle.iter().fold(0, |set, &b| set | (1 << (b & 63)));
        let lesser = suffix(needle, false);
        let greater = suffix(needle, true);
        let (critical, period) = if lesser.0 > greater.0 {
            lesser
        } else {
            greater
        };
        let n = needle.len();
        let periodic = critical < n
            && period + critical <= n
            && needle[..critical] == needle[period..period + critical];
        let period = if periodic {
            period
        } else {
            critical.max(n - critical) + 1
        };
        TwoWay {
            critical,
            period,
            periodic,
            byteset,
        }
    }

    fn find(&self, needle: &[u8], hay: &[u8], from: usize) -> Option<usize> {
        let n = needle.len();
        let crit = self.critical;
        let mut pos = from;
        let mut memory = 0;
        while pos + n <= hay.len() {
            if self.byteset & (1 << (hay[pos + n - 1] & 63)) == 0 {
                pos += n;
                memory = 0;
                continue;
            }
            let mut i = crit.max(memory);
            while i < n && needle[i] == hay[pos + i] {
                i += 1;
            }
            if i < n {
                pos += i - crit + 1;
                memory = 0;
                continue;
            }
            let mut j = crit;
            while j > memory && needle[j - 1] == hay[pos + j - 1] {
                j -= 1;
            }
            if j <= memory {
                return Some(pos);
            }
            pos += self.period;
            if self.periodic {
                memory = n - self.period;
            }
        }
        None
    }
}

fn suffix(needle: &[u8], greater: bool) -> (usize, usize) {
    let mut pos = 0;
    let mut period = 1;
    let mut start = 1;
    let mut offset = 0;
    while start + offset < needle.len() {
        let current = needle[pos + offset];
        let candidate = needle[start + offset];
        let accept = if greater {
            current < candidate
        } else {
            current > candidate
        };
        if accept {
            pos = start;
            period = 1;
            start += 1;
            offset = 0;
        } else if current == candidate {
            if offset + 1 == period {
                start += period;
                offset = 0;
            } else {
                offset += 1;
            }
        } else {
            start += offset + 1;
            offset = 0;
            period = start - pos;
        }
    }
    (pos, period)
}
