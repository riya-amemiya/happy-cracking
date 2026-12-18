const LSB: u64 = 0x0101_0101_0101_0101;
const MSB: u64 = 0x8080_8080_8080_8080;
const BLOCK: usize = 32;
const WIDE: usize = 64;
const LANE: usize = 16;
const WORD: usize = 8;
const SHORT: usize = 16;
const SPAN: usize = 8192;
const DENSE: usize = 256;
const START: usize = 1024;
#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
const GATHER: u64 = 0x0002_0408_1020_4081;
const DOWN: [u8; BLOCK] = {
    let mut down = [0; BLOCK];
    let mut i = 0;
    while i < BLOCK {
        down[i] = (BLOCK - i) as u8;
        i += 1;
    }
    down
};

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

#[derive(Clone, Debug)]
pub struct Finder {
    needle: Box<[u8]>,
    i1: usize,
    i2: usize,
    i3: usize,
    b1: u8,
    b2: u8,
    b3: u8,
    head: [u64; 2],
    mask: [u64; 2],
}

impl Finder {
    #[must_use]
    pub fn new(needle: &[u8]) -> Finder {
        let (i1, i2) = pair(needle);
        let i3 = third(needle, i1, i2);
        let byte = |i: usize| needle.get(i).copied().unwrap_or(0);
        Finder {
            needle: needle.into(),
            i1,
            i2,
            i3,
            b1: byte(i1),
            b2: byte(i2),
            b3: byte(i3),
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
        } else if n <= SHORT {
            self.short(hay, count)
        } else {
            self.blocks(hay, count)
        }
    }

    #[inline(never)]
    fn short(&self, hay: &[u8], count: usize) -> Option<usize> {
        let a = &hay[self.i1..self.i1 + count];
        let c = &hay[self.i2..self.i2 + count];
        let (b1, b2) = (self.b1, self.b2);
        let (xs, _) = a.as_chunks::<WIDE>();
        let (ys, _) = c.as_chunks::<WIDE>();
        let mut miss = 0;
        if let Some(i) = xs.iter().zip(ys).position(|(x, y)| hits!(x, y, b1, b2)) {
            let p = i * WIDE;
            if let Some(q) = self.earliest(hay, p, 0, raw(&xs[i], &ys[i], b1, b2), &mut miss) {
                return Some(q);
            }
            return self.short_from(hay, count, p + WIDE, miss);
        }
        let p = xs.len() * WIDE;
        if p == count {
            return None;
        }
        if count >= WIDE {
            let base = count - WIDE;
            let (x, y) = (
                a[base..].first_chunk::<WIDE>()?,
                c[base..].first_chunk::<WIDE>()?,
            );
            if !hits!(x, y, b1, b2) {
                return None;
            }
            return self.earliest(hay, base, p - base, raw(x, y, b1, b2), &mut miss);
        }
        let (x, y) = (a.first_chunk::<BLOCK>()?, c.first_chunk::<BLOCK>()?);
        let (z, w) = (a.last_chunk::<BLOCK>()?, c.last_chunk::<BLOCK>()?);
        if !hits!(x, y, b1, b2) && !hits!(z, w, b1, b2) {
            return None;
        }
        self.short_from(hay, count, p, miss)
    }

    #[inline(never)]
    fn short_from(&self, hay: &[u8], count: usize, mut p: usize, mut miss: usize) -> Option<usize> {
        let a = &hay[self.i1..self.i1 + count];
        let c = &hay[self.i2..self.i2 + count];
        let (b1, b2) = (self.b1, self.b2);
        let lim = count.min(hay.len() - SHORT);
        loop {
            let (xs, _) = a[p..].as_chunks::<WIDE>();
            let (ys, _) = c[p..].as_chunks::<WIDE>();
            let Some(i) = xs.iter().zip(ys).position(|(x, y)| hits!(x, y, b1, b2)) else {
                p += xs.len() * WIDE;
                break;
            };
            let m = raw(&xs[i], &ys[i], b1, b2);
            p += i * WIDE;
            if let Some(q) = self.earliest(hay, p, 0, m, &mut miss) {
                return Some(q);
            }
            p += WIDE;
            if miss * DENSE > p + START && self.i3 != self.i1 && p < lim {
                match self.dense(hay, lim, p) {
                    Ok(q) => return Some(q),
                    Err(end) => {
                        p = end;
                        break;
                    }
                }
            }
        }
        while p < count && count >= WIDE {
            let base = p.min(count - WIDE);
            let (x, y) = (a[base..].first_chunk::<WIDE>()?, c[base..].first_chunk()?);
            if hits!(x, y, b1, b2)
                && let Some(q) = self.earliest(hay, base, p - base, raw(x, y, b1, b2), &mut miss)
            {
                return Some(q);
            }
            p = base + WIDE;
        }
        while p < count {
            let base = p.min(count - BLOCK);
            let (x, y) = (a[base..].first_chunk::<BLOCK>()?, c[base..].first_chunk()?);
            if hits!(x, y, b1, b2) {
                let mut from = p - base;
                while any_from(x, y, b1, b2, from) {
                    let k = first_from(x, y, b1, b2, from);
                    if self.verify(hay, base + k, &mut 0) {
                        return Some(base + k);
                    }
                    from = k + 1;
                }
            }
            p = base + BLOCK;
        }
        None
    }

    #[inline]
    fn earliest(
        &self,
        hay: &[u8],
        base: usize,
        from: usize,
        mut m: u64,
        miss: &mut usize,
    ) -> Option<usize> {
        let [h0, h1] = self.head;
        let [m0, m1] = self.mask;
        let mut best = usize::MAX;
        while m != 0 {
            let b = m.trailing_zeros() as usize;
            m &= m - 1;
            let k = ((b & 7) << 3) | (b >> 3);
            let q = base + k;
            if k < from || q > best {
                continue;
            }
            let hit = match hay[q..].first_chunk::<SHORT>() {
                Some(w) => ((load(w, 0) & m0) ^ h0) | ((load(w, WORD) & m1) ^ h1) == 0,
                None => self.verify(hay, q, &mut 0),
            };
            if hit {
                best = q;
            } else {
                *miss += 1;
            }
        }
        (best != usize::MAX).then_some(best)
    }

    #[inline(never)]
    fn dense(&self, hay: &[u8], lim: usize, mut p: usize) -> Result<usize, usize> {
        let a = &hay[self.i1..self.i1 + lim];
        let c = &hay[self.i2..self.i2 + lim];
        let e = &hay[self.i3..self.i3 + lim];
        let (b1, b2, b3) = (self.b1, self.b2, self.b3);
        let [h0, h1] = self.head;
        let [m0, m1] = self.mask;
        loop {
            let (xs, _) = a[p..].as_chunks::<WIDE>();
            let (ys, _) = c[p..].as_chunks::<WIDE>();
            let (zs, _) = e[p..].as_chunks::<WIDE>();
            let Some(i) = xs
                .iter()
                .zip(ys)
                .zip(zs)
                .position(|((x, y), z)| hits!(x, y, z, b1, b2, b3))
            else {
                return Err(p + xs.len() * WIDE);
            };
            let mut m = triple(&xs[i], &ys[i], &zs[i], b1, b2, b3);
            p += i * WIDE;
            while m != 0 {
                let q = p + m.trailing_zeros() as usize;
                if let Some(w) = hay[q..].first_chunk::<SHORT>()
                    && ((load(w, 0) & m0) ^ h0) | ((load(w, WORD) & m1) ^ h1) == 0
                {
                    return Ok(q);
                }
                m &= m - 1;
            }
            p += WIDE;
        }
    }

    #[inline(never)]
    pub fn find_many(&self, hay: &[u8], at: usize, out: &mut [usize]) -> (usize, usize) {
        let n = self.needle.len();
        let mut p = at;
        if (2..=SHORT).contains(&n)
            && let Some(count) = (hay.len() + 1).checked_sub(n)
            && let Some(top) = hay.len().checked_sub(SHORT)
        {
            let lim = count.min(top);
            let a = &hay[self.i1..self.i1 + lim];
            let c = &hay[self.i2..self.i2 + lim];
            let (b1, b2) = (self.b1, self.b2);
            let [h0, h1] = self.head;
            let [m0, m1] = self.mask;
            if let (Some(sa), Some(sc)) = (a.get(at..), c.get(at..)) {
                let (xs, _) = sa.as_chunks::<WIDE>();
                let (ys, _) = sc.as_chunks::<WIDE>();
                p += xs.len() * WIDE;
                if let Some(first) = xs.iter().zip(ys).position(|(x, y)| hits!(x, y, b1, b2)) {
                    let stop = xs.len().min(first + SPAN / WIDE);
                    let mut found = 0;
                    for (j, (x, y)) in xs[first..stop].iter().zip(&ys[first..stop]).enumerate() {
                        if !hits!(x, y, b1, b2) {
                            continue;
                        }
                        let base = at + (first + j) * WIDE;
                        let mut m = bits(x, y, b1, b2);
                        while m != 0 {
                            let q = base + m.trailing_zeros() as usize;
                            if let Some(w) = hay[q..].first_chunk::<SHORT>()
                                && ((load(w, 0) & m0) ^ h0) | ((load(w, WORD) & m1) ^ h1) == 0
                            {
                                let Some(slot) = out.get_mut(found) else {
                                    return (found, q);
                                };
                                *slot = q;
                                found += 1;
                            }
                            m &= m - 1;
                        }
                    }
                    p = at + stop * WIDE;
                    if found > 0 {
                        return (found, p);
                    }
                }
            }
        }
        if n == 1
            && let Some(sa) = hay.get(at..)
        {
            let b = self.needle[0];
            let splat = LSB * u64::from(b);
            let (xs, _) = sa.as_chunks::<WIDE>();
            p += xs.len() * WIDE;
            if let Some(first) = xs.iter().position(|x| hits!(x, b)) {
                let stop = xs.len().min(first + SPAN / WIDE);
                let mut found = 0;
                for (j, x) in xs[first..stop].iter().enumerate() {
                    if !hits!(x, b) {
                        continue;
                    }
                    let base = at + (first + j) * WIDE;
                    let (lanes, _) = x.as_chunks::<LANE>();
                    for (k, lane) in lanes.iter().enumerate() {
                        if !hits!(lane, b) {
                            continue;
                        }
                        for half in [0, WORD] {
                            let mut z = zeros(load(lane, half) ^ splat);
                            while z != 0 {
                                let q = base + k * LANE + half + (z.trailing_zeros() / 8) as usize;
                                let Some(slot) = out.get_mut(found) else {
                                    return (found, q);
                                };
                                *slot = q;
                                found += 1;
                                z &= z - 1;
                            }
                        }
                    }
                }
                return (found, at + stop * WIDE);
            }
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

    #[inline(never)]
    fn blocks(&self, hay: &[u8], count: usize) -> Option<usize> {
        let a = &hay[self.i1..self.i1 + count];
        let c = &hay[self.i2..self.i2 + count];
        let (b1, b2) = (self.b1, self.b2);
        let mut work = 0;
        let (xs, _) = a.as_chunks::<WIDE>();
        let (ys, _) = c.as_chunks::<WIDE>();
        for (i, (x, y)) in xs.iter().zip(ys).enumerate() {
            if hits!(x, y, b1, b2) {
                let p = i * WIDE;
                if let Some(q) = self.first(hay, bits(x, y, b1, b2), p, &mut work) {
                    return Some(q);
                }
                if work > 4 * p + 1024 {
                    return TwoWay::new(&self.needle).find(&self.needle, hay, p + WIDE);
                }
            }
        }
        let mut p = xs.len() * WIDE;
        while let (Some(x), Some(y)) = (a[p..].first_chunk::<BLOCK>(), c[p..].first_chunk()) {
            if hits!(x, y, b1, b2) {
                let bits = u64::from(gather(&both(x, y, b1, b2)));
                if let Some(q) = self.first(hay, bits, p, &mut work) {
                    return Some(q);
                }
                if work > 4 * p + 1024 {
                    return TwoWay::new(&self.needle).find(&self.needle, hay, p + BLOCK);
                }
            }
            p += BLOCK;
        }
        let (x, y) = (a.last_chunk::<BLOCK>()?, c.last_chunk::<BLOCK>()?);
        if p < count && hits!(x, y, b1, b2) {
            let shift = p + BLOCK - count;
            let bits = gather(&both(x, y, b1, b2)) >> shift << shift;
            return self.first(hay, u64::from(bits), count - BLOCK, &mut work);
        }
        None
    }

    #[inline]
    fn first(&self, hay: &[u8], mut bits: u64, start: usize, work: &mut usize) -> Option<usize> {
        while bits != 0 {
            let q = start + bits.trailing_zeros() as usize;
            if self.verify(hay, q, work) {
                return Some(q);
            }
            bits &= bits - 1;
        }
        None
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
}

fn long_eq(h: &[u8], needle: &[u8], work: &mut usize) -> bool {
    if load(h, 0) != load(needle, 0) || load(h, 8) != load(needle, 8) {
        *work += SHORT;
        return false;
    }
    *work += needle.len();
    h[SHORT..] == needle[SHORT..]
}

#[inline(never)]
fn both(x: &[u8; BLOCK], y: &[u8; BLOCK], b1: u8, b2: u8) -> [u8; BLOCK] {
    let mut v = [0; BLOCK];
    for (out, (&a, &c)) in v.iter_mut().zip(x.iter().zip(y)) {
        *out = 0u8.wrapping_sub(u8::from(a == b1) & u8::from(c == b2));
    }
    v
}

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[inline]
fn bits(x: &[u8; WIDE], y: &[u8; WIDE], b1: u8, b2: u8) -> u64 {
    let mut v = [0; WIDE];
    for (out, (&a, &c)) in v.iter_mut().zip(x.iter().zip(y)) {
        *out = 0u8.wrapping_sub(u8::from(a == b1) & u8::from(c == b2));
    }
    crate::simd::high_bits(&v)
}

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
#[inline]
fn bits(x: &[u8; WIDE], y: &[u8; WIDE], b1: u8, b2: u8) -> u64 {
    transpose(raw(x, y, b1, b2))
}

#[inline]
fn raw(x: &[u8; WIDE], y: &[u8; WIDE], b1: u8, b2: u8) -> u64 {
    let mut w = [0u8; LANE];
    for (j, slot) in w.iter_mut().enumerate() {
        let e = |k: usize| {
            0u8.wrapping_sub(u8::from(x[k * LANE + j] == b1) & u8::from(y[k * LANE + j] == b2))
        };
        *slot = e(0) & 1 | e(1) & 4 | e(2) & 16 | e(3) & 64;
    }
    load(&w, 0) | load(&w, WORD) << 1
}

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
#[inline]
fn transpose(mut x: u64) -> u64 {
    let t = (x ^ (x >> 7)) & 0x00AA_00AA_00AA_00AA;
    x ^= t ^ (t << 7);
    let t = (x ^ (x >> 14)) & 0x0000_CCCC_0000_CCCC;
    x ^= t ^ (t << 14);
    let t = (x ^ (x >> 28)) & 0x0000_0000_F0F0_F0F0;
    x ^ t ^ (t << 28)
}

#[inline]
fn triple(x: &[u8; WIDE], y: &[u8; WIDE], z: &[u8; WIDE], b1: u8, b2: u8, b3: u8) -> u64 {
    let mut v = [0; WIDE];
    for (out, ((&a, &c), &e)) in v.iter_mut().zip(x.iter().zip(y).zip(z)) {
        *out = (u8::from(a == b1) & u8::from(c == b2) & u8::from(e == b3)) << 7;
    }
    pack(&v)
}

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[inline]
fn pack(v: &[u8; WIDE]) -> u64 {
    crate::simd::high_bits(v)
}

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[inline]
fn gather(v: &[u8; BLOCK]) -> u32 {
    crate::simd::high_bits(v) as u32
}

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
#[inline]
fn pack(v: &[u8; WIDE]) -> u64 {
    let mut m = 0;
    for (k, w) in v.as_chunks::<WORD>().0.iter().enumerate() {
        m |= (load(w, 0).wrapping_mul(GATHER) >> 56) << (k * WORD);
    }
    m
}

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
#[inline]
fn gather(v: &[u8; BLOCK]) -> u32 {
    let mut bits = 0;
    for (k, word) in v.as_chunks::<WORD>().0.iter().enumerate() {
        let high = load(word, 0) & MSB;
        bits |= ((high.wrapping_mul(GATHER) >> 56) as u32) << (k * WORD);
    }
    bits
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
fn any_from(x: &[u8; BLOCK], y: &[u8; BLOCK], b1: u8, b2: u8, from: usize) -> bool {
    let top = BLOCK.saturating_sub(from) as u8;
    let mut found = false;
    for ((&a, &c), &d) in x.iter().zip(y).zip(&DOWN) {
        found |= u8::from(a == b1) & u8::from(c == b2) & u8::from(d <= top) != 0;
    }
    found
}

#[inline]
fn first_from(x: &[u8; BLOCK], y: &[u8; BLOCK], b1: u8, b2: u8, from: usize) -> usize {
    let top = (BLOCK - from) as u8;
    let mut at = 0;
    for ((&a, &c), &d) in x.iter().zip(y).zip(&DOWN) {
        let keep = u8::from(a == b1) & u8::from(c == b2) & u8::from(d <= top);
        at = at.max(d & 0u8.wrapping_sub(keep));
    }
    BLOCK - usize::from(at)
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

fn third(needle: &[u8], i1: usize, i2: usize) -> usize {
    let last = needle.len().saturating_sub(1);
    [0, last]
        .into_iter()
        .chain(0..needle.len())
        .find(|&i| i != i1 && i != i2)
        .unwrap_or(i1)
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
