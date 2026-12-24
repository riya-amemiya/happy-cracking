use super::{BLOCK, Finder, LANE, LSB, MSB, SHORT, WORD, load, zeros};

const WIDE: usize = 64;
const SPAN: usize = 8192;
const DENSE: usize = 256;
const START: usize = 1024;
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

impl Finder {
    #[inline]
    pub(super) fn far(&self, hay: &[u8], count: usize) -> Option<usize> {
        if self.needle.len() <= SHORT {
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
            if miss * DENSE > p + START && self.needle.len() > 2 && p < lim {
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
        let i3 = third(&self.needle, self.i1, self.i2);
        let a = &hay[self.i1..self.i1 + lim];
        let c = &hay[self.i2..self.i2 + lim];
        let e = &hay[i3..i3 + lim];
        let (b1, b2, b3) = (self.b1, self.b2, self.needle[i3]);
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
                    return self.two_way(hay, p + WIDE);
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
                    return self.two_way(hay, p + BLOCK);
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

    #[inline]
    pub(super) fn batch(&self, hay: &[u8], at: usize, out: &mut [usize]) -> (usize, usize) {
        match self.needle.len() {
            1 => self.batch_of_a_byte(hay, at, out),
            2..=SHORT => self.batch_of_a_pair(hay, at, out),
            _ => (0, at),
        }
    }

    #[inline]
    fn batch_of_a_pair(&self, hay: &[u8], at: usize, out: &mut [usize]) -> (usize, usize) {
        let Some(top) = hay.len().checked_sub(SHORT) else {
            return (0, at);
        };
        let lim = top.min(hay.len() + 1 - self.needle.len());
        let a = &hay[self.i1..self.i1 + lim];
        let c = &hay[self.i2..self.i2 + lim];
        let (b1, b2) = (self.b1, self.b2);
        let [h0, h1] = self.head;
        let [m0, m1] = self.mask;
        let (Some(sa), Some(sc)) = (a.get(at..), c.get(at..)) else {
            return (0, at);
        };
        let (xs, _) = sa.as_chunks::<WIDE>();
        let (ys, _) = sc.as_chunks::<WIDE>();
        let Some(first) = xs.iter().zip(ys).position(|(x, y)| hits!(x, y, b1, b2)) else {
            return (0, at + xs.len() * WIDE);
        };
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
        (found, at + stop * WIDE)
    }

    #[inline]
    fn batch_of_a_byte(&self, hay: &[u8], at: usize, out: &mut [usize]) -> (usize, usize) {
        let b = self.needle[0];
        let splat = LSB * u64::from(b);
        let (xs, _) = hay.get(at..).unwrap_or_default().as_chunks::<WIDE>();
        let Some(first) = xs.iter().position(|x| hits!(x, b)) else {
            return (0, at + xs.len() * WIDE);
        };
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
        (found, at + stop * WIDE)
    }
}

#[inline(never)]
fn both(x: &[u8; BLOCK], y: &[u8; BLOCK], b1: u8, b2: u8) -> [u8; BLOCK] {
    let mut v = [0; BLOCK];
    for (out, (&a, &c)) in v.iter_mut().zip(x.iter().zip(y)) {
        *out = 0u8.wrapping_sub(u8::from(a == b1) & u8::from(c == b2));
    }
    v
}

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

#[inline]
fn pack(v: &[u8; WIDE]) -> u64 {
    let mut m = 0;
    for (k, w) in v.as_chunks::<WORD>().0.iter().enumerate() {
        m |= (load(w, 0).wrapping_mul(GATHER) >> 56) << (k * WORD);
    }
    m
}

#[inline]
fn gather(v: &[u8; BLOCK]) -> u32 {
    let mut bits = 0;
    for (k, word) in v.as_chunks::<WORD>().0.iter().enumerate() {
        let high = load(word, 0) & MSB;
        bits |= ((high.wrapping_mul(GATHER) >> 56) as u32) << (k * WORD);
    }
    bits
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

fn third(needle: &[u8], i1: usize, i2: usize) -> usize {
    let last = needle.len().saturating_sub(1);
    [0, last]
        .into_iter()
        .chain(0..needle.len())
        .find(|&i| i != i1 && i != i2)
        .unwrap_or(i1)
}
