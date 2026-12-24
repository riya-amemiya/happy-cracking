use crate::memmem::{Finder, SHORT};

pub(crate) const LEAST: usize = STEP;
const STEP: usize = 32;
const BLOCK: usize = 64;
const WIDE: usize = 128;
const SPAN: usize = 8192;

macro_rules! searches {
    (
        $name:ident, $feature:literal, $vector:ident, $bytes:literal,
        $splat:ident, $eq:ident, $or:ident, $and:ident,
        $($item:item)*
    ) => {
        mod $name {
            use super::{BLOCK, Finder, SPAN, STEP, WIDE};
            $($item)*

            type Vector = $vector;
            const BYTES: usize = $bytes;

            #[inline]
            #[target_feature(enable = $feature)]
            fn splat(b: u8) -> Vector {
                $splat(b.cast_signed())
            }

            #[inline]
            #[target_feature(enable = $feature)]
            fn step(b: &[u8; STEP], hit: impl Fn(Vector) -> Vector) -> u32 {
                let lanes = b.as_chunks::<BYTES>().0;
                bits32(core::array::from_fn(|k| hit(load(&lanes[k]))))
            }

            #[inline]
            #[target_feature(enable = $feature)]
            fn block(b: &[u8; BLOCK], hit: impl Fn(Vector) -> Vector) -> u64 {
                let lanes = b.as_chunks::<BYTES>().0;
                bits64(core::array::from_fn(|k| hit(load(&lanes[k]))))
            }

            #[inline]
            #[target_feature(enable = $feature)]
            fn any(b: &[u8; WIDE], hit: impl Fn(Vector) -> Vector) -> bool {
                let lanes = b.as_chunks::<BYTES>().0;
                let mut any = hit(load(&lanes[0]));
                for lane in &lanes[1..] {
                    any = $or(any, hit(load(lane)));
                }
                some(any)
            }

            #[inline]
            #[target_feature(enable = $feature)]
            fn first(hay: &[u8], hit: impl Fn(Vector) -> Vector + Copy) -> Option<usize> {
                let len = hay.len();
                let m = step(hay.first_chunk()?, hit);
                if m != 0 {
                    return Some(m.trailing_zeros() as usize);
                }
                let (wides, tail) = hay[STEP - hay.as_ptr().addr() % STEP..].as_chunks::<WIDE>();
                let mut iter = wides.iter();
                while let Some(wide) = iter.next() {
                    if any(wide, hit) {
                        let blocks = wide.as_chunks::<BLOCK>().0;
                        let at = len - tail.len() - iter.len() * WIDE - WIDE;
                        let m = block(&blocks[0], hit);
                        if m != 0 {
                            return Some(at + m.trailing_zeros() as usize);
                        }
                        let m = block(&blocks[1], hit);
                        return Some(at + BLOCK + m.trailing_zeros() as usize);
                    }
                }
                let mut rest = tail;
                while let Some((b, tail)) = rest.split_first_chunk() {
                    let m = step(b, hit);
                    if m != 0 {
                        return Some(len - rest.len() + m.trailing_zeros() as usize);
                    }
                    rest = tail;
                }
                let m = step(hay.last_chunk()?, hit);
                (m != 0).then(|| len - STEP + m.trailing_zeros() as usize)
            }

            #[inline]
            #[target_feature(enable = $feature)]
            fn last(hay: &[u8], hit: impl Fn(Vector) -> Vector + Copy) -> Option<usize> {
                let m = step(hay.last_chunk()?, hit);
                if m != 0 {
                    return Some(hay.len() - 1 - m.leading_zeros() as usize);
                }
                let end = hay.len() - STEP;
                let mut rest = &hay[..end + (STEP - (hay.as_ptr().addr() + end) % STEP) % STEP];
                while let Some((head, wide)) = rest.split_last_chunk::<WIDE>() {
                    if any(wide, hit) {
                        let blocks = wide.as_chunks::<BLOCK>().0;
                        let m = block(&blocks[1], hit);
                        if m != 0 {
                            return Some(rest.len() - 1 - m.leading_zeros() as usize);
                        }
                        let m = block(&blocks[0], hit);
                        return Some(rest.len() - BLOCK - 1 - m.leading_zeros() as usize);
                    }
                    rest = head;
                }
                while let Some((head, b)) = rest.split_last_chunk() {
                    let m = step(b, hit);
                    if m != 0 {
                        return Some(rest.len() - 1 - m.leading_zeros() as usize);
                    }
                    rest = head;
                }
                let m = step(hay.first_chunk()?, hit);
                (m != 0).then(|| STEP - 1 - m.leading_zeros() as usize)
            }

            #[target_feature(enable = $feature)]
            pub(super) fn memchr(n: u8, hay: &[u8]) -> Option<usize> {
                let n = splat(n);
                first(hay, |x| $eq(x, n))
            }

            #[target_feature(enable = $feature)]
            pub(super) fn memchr2(a: u8, b: u8, hay: &[u8]) -> Option<usize> {
                let (a, b) = (splat(a), splat(b));
                first(hay, |x| $or($eq(x, a), $eq(x, b)))
            }

            #[target_feature(enable = $feature)]
            pub(super) fn memchr3(a: u8, b: u8, c: u8, hay: &[u8]) -> Option<usize> {
                let (a, b, c) = (splat(a), splat(b), splat(c));
                first(hay, |x| $or($or($eq(x, a), $eq(x, b)), $eq(x, c)))
            }

            #[target_feature(enable = $feature)]
            pub(super) fn memrchr(n: u8, hay: &[u8]) -> Option<usize> {
                let n = splat(n);
                last(hay, |x| $eq(x, n))
            }

            #[inline]
            #[target_feature(enable = $feature)]
            fn pairs(x: &[u8; STEP], y: &[u8; STEP], [v1, v2]: [Vector; 2]) -> u32 {
                let (x, y) = (x.as_chunks::<BYTES>().0, y.as_chunks::<BYTES>().0);
                bits32(core::array::from_fn(|k| {
                    $and($eq(load(&x[k]), v1), $eq(load(&y[k]), v2))
                }))
            }

            #[inline]
            #[target_feature(enable = $feature)]
            fn union(hits: &[Vector]) -> bool {
                let mut any = hits[0];
                for hit in &hits[1..] {
                    any = $or(any, *hit);
                }
                some(any)
            }

            #[inline]
            #[target_feature(enable = $feature)]
            fn block_pairs(x: &[u8; BLOCK], y: &[u8; BLOCK], [v1, v2]: [Vector; 2]) -> u64 {
                let (x, y) = (x.as_chunks::<BYTES>().0, y.as_chunks::<BYTES>().0);
                let hits: [Vector; BLOCK / BYTES] =
                    core::array::from_fn(|k| $and($eq(load(&x[k]), v1), $eq(load(&y[k]), v2)));
                if union(&hits) { bits64(hits) } else { 0 }
            }

            #[inline]
            #[target_feature(enable = $feature)]
            fn wide_pairs(
                x: &[u8; WIDE],
                y: &[u8; WIDE],
                [v1, v2]: [Vector; 2],
            ) -> Option<u128> {
                let (x, y) = (x.as_chunks::<BYTES>().0, y.as_chunks::<BYTES>().0);
                let hits: [Vector; WIDE / BYTES] =
                    core::array::from_fn(|k| $and($eq(load(&x[k]), v1), $eq(load(&y[k]), v2)));
                if !union(&hits) {
                    return None;
                }
                let [lo, hi] =
                    [0, BLOCK / BYTES].map(|at| bits64(core::array::from_fn(|k| hits[at + k])));
                Some(u128::from(hi) << BLOCK | u128::from(lo))
            }

            #[inline]
            #[target_feature(enable = $feature)]
            fn search<const LONG: bool>(f: &Finder, hay: &[u8], count: usize) -> Option<usize> {
                let (a, c) = f.sides(hay, 0, count);
                let v = [splat(f.b1), splat(f.b2)];
                let mut work = 0;
                let (x, xs) = a.split_first_chunk()?;
                let (y, ys) = c.split_first_chunk()?;
                let m = pairs(x, y, v);
                if m != 0
                    && let Some(q) = f.first::<LONG>(hay, 0, u128::from(m), &mut work)
                {
                    return Some(q);
                }
                let (xs, ys) = (xs.as_chunks::<WIDE>().0, ys.as_chunks::<WIDE>().0);
                let mut iter = xs.iter().zip(ys);
                while let Some((x, y)) = iter.next() {
                    if let Some(m) = wide_pairs(x, y, v) {
                        let p = STEP + (xs.len() - 1 - iter.len()) * WIDE;
                        if let Some(q) = f.first::<LONG>(hay, p, m, &mut work) {
                            return Some(q);
                        }
                        if LONG && work > 4 * p + 1024 {
                            return f.two_way(hay, p + WIDE);
                        }
                    }
                }
                let mut p = STEP + xs.len() * WIDE;
                if p < count && count >= WIDE {
                    let base = count - WIDE;
                    let m = wide_pairs(a.last_chunk()?, c.last_chunk()?, v)?;
                    return f.first::<LONG>(hay, base, m >> (p - base) << (p - base), &mut work);
                }
                while p < count {
                    let base = p.min(count - STEP);
                    let m = pairs(a[base..].first_chunk()?, c[base..].first_chunk()?, v);
                    let m = m >> (p - base) << (p - base);
                    if m != 0
                        && let Some(q) = f.first::<LONG>(hay, base, u128::from(m), &mut work)
                    {
                        return Some(q);
                    }
                    p = base + STEP;
                }
                None
            }

            #[target_feature(enable = $feature)]
            pub(super) fn short(f: &Finder, hay: &[u8], count: usize) -> Option<usize> {
                search::<false>(f, hay, count)
            }

            #[target_feature(enable = $feature)]
            pub(super) fn long(f: &Finder, hay: &[u8], count: usize) -> Option<usize> {
                search::<true>(f, hay, count)
            }

            #[target_feature(enable = $feature)]
            pub(super) fn batch(
                f: &Finder,
                hay: &[u8],
                at: usize,
                lim: usize,
                out: &mut [usize],
            ) -> (usize, usize) {
                let (a, c) = f.sides(hay, at, lim);
                let v = [splat(f.b1), splat(f.b2)];
                let (xs, ys) = (a.as_chunks::<WIDE>().0, c.as_chunks::<WIDE>().0);
                let end = xs.len() * WIDE;
                let Some(i) = xs.iter().zip(ys).position(|(x, y)| wide_pairs(x, y, v).is_some())
                else {
                    return (0, at + end);
                };
                let from = i * WIDE;
                let to = end.min(from + SPAN);
                let xs = a[from..to].as_chunks::<BLOCK>().0;
                let ys = c[from..to].as_chunks::<BLOCK>().0;
                let mut found = 0;
                let mut p = at + from;
                for (x, y) in xs.iter().zip(ys) {
                    let mut m = block_pairs(x, y, v);
                    while m != 0 {
                        let q = p + m.trailing_zeros() as usize;
                        if f.starts(hay, q) {
                            let Some(slot) = out.get_mut(found) else {
                                return (found, q);
                            };
                            *slot = q;
                            found += 1;
                        }
                        m &= m - 1;
                    }
                    p += BLOCK;
                }
                (found, p)
            }
        }
    };
}

searches! {
    avx2, "avx2", __m256i, 32,
    _mm256_set1_epi8, _mm256_cmpeq_epi8, _mm256_or_si256, _mm256_and_si256,
    use core::arch::x86_64::{
        __m256i, _mm256_and_si256, _mm256_cmpeq_epi8, _mm256_movemask_epi8, _mm256_or_si256,
        _mm256_set1_epi8, _mm256_setr_epi64x,
    };
    #[inline]
    #[target_feature(enable = "avx2")]
    fn load(lane: &[u8; 32]) -> __m256i {
        let words = lane.as_chunks().0;
        _mm256_setr_epi64x(
            i64::from_le_bytes(words[0]),
            i64::from_le_bytes(words[1]),
            i64::from_le_bytes(words[2]),
            i64::from_le_bytes(words[3]),
        )
    }
    #[inline]
    #[target_feature(enable = "avx2")]
    fn some(v: __m256i) -> bool {
        _mm256_movemask_epi8(v) != 0
    }
    #[inline]
    #[target_feature(enable = "avx2")]
    fn bits32([a]: [__m256i; 1]) -> u32 {
        _mm256_movemask_epi8(a).cast_unsigned()
    }
    #[inline]
    #[target_feature(enable = "avx2")]
    fn bits64([a, b]: [__m256i; 2]) -> u64 {
        u64::from(bits32([a])) | u64::from(bits32([b])) << 32
    }
}

searches! {
    sse2, "sse2", __m128i, 16,
    _mm_set1_epi8, _mm_cmpeq_epi8, _mm_or_si128, _mm_and_si128,
    use core::arch::x86_64::{
        __m128i, _mm_and_si128, _mm_cmpeq_epi8, _mm_movemask_epi8, _mm_or_si128, _mm_set_epi64x,
        _mm_set1_epi8,
    };
    #[inline]
    #[target_feature(enable = "sse2")]
    fn load(lane: &[u8; 16]) -> __m128i {
        let words = lane.as_chunks().0;
        _mm_set_epi64x(i64::from_le_bytes(words[1]), i64::from_le_bytes(words[0]))
    }
    #[inline]
    #[target_feature(enable = "sse2")]
    fn some(v: __m128i) -> bool {
        _mm_movemask_epi8(v) != 0
    }
    #[inline]
    #[target_feature(enable = "sse2")]
    fn bits32([a, b]: [__m128i; 2]) -> u32 {
        (_mm_movemask_epi8(a) | _mm_movemask_epi8(b) << 16).cast_unsigned()
    }
    #[inline]
    #[target_feature(enable = "sse2")]
    fn bits64([a, b, c, d]: [__m128i; 4]) -> u64 {
        u64::from(bits32([a, b])) | u64::from(bits32([c, d])) << 32
    }
}

#[cfg(test)]
thread_local! {
    pub(crate) static NARROW: core::cell::Cell<bool> = const { core::cell::Cell::new(false) };
}

#[inline]
fn wide() -> bool {
    #[cfg(test)]
    if NARROW.get() {
        return false;
    }
    std::arch::is_x86_feature_detected!("avx2")
}

macro_rules! pick {
    ($search:ident($($arg:ident),*)) => {
        unsafe {
            if wide() {
                avx2::$search($($arg),*)
            } else {
                sse2::$search($($arg),*)
            }
        }
    };
}

#[inline]
pub(crate) fn memchr(n: u8, hay: &[u8]) -> Option<usize> {
    pick!(memchr(n, hay))
}

#[inline]
pub(crate) fn memchr2(a: u8, b: u8, hay: &[u8]) -> Option<usize> {
    pick!(memchr2(a, b, hay))
}

#[inline]
pub(crate) fn memchr3(a: u8, b: u8, c: u8, hay: &[u8]) -> Option<usize> {
    pick!(memchr3(a, b, c, hay))
}

#[inline]
pub(crate) fn memrchr(n: u8, hay: &[u8]) -> Option<usize> {
    pick!(memrchr(n, hay))
}

impl Finder {
    #[inline]
    pub(crate) fn far(&self, hay: &[u8], count: usize) -> Option<usize> {
        if self.needle().len() <= SHORT {
            pick!(short(self, hay, count))
        } else {
            pick!(long(self, hay, count))
        }
    }

    #[inline]
    pub(crate) fn batch(&self, hay: &[u8], at: usize, out: &mut [usize]) -> (usize, usize) {
        let n = self.needle().len();
        let lim = (hay.len() + 1).saturating_sub(n.max(SHORT + 1));
        if !(1..=SHORT).contains(&n) || lim < at + WIDE {
            return (0, at);
        }
        pick!(batch(self, hay, at, lim, out))
    }

    #[inline]
    fn sides<'a>(&self, hay: &'a [u8], from: usize, to: usize) -> (&'a [u8], &'a [u8]) {
        let (i1, i2) = (self.i1, self.i2);
        (&hay[i1 + from..i1 + to], &hay[i2 + from..i2 + to])
    }

    #[inline]
    fn first<const LONG: bool>(
        &self,
        hay: &[u8],
        base: usize,
        mut m: u128,
        work: &mut usize,
    ) -> Option<usize> {
        while m != 0 {
            let q = base + m.trailing_zeros() as usize;
            if self.check::<LONG>(hay, q, work) {
                return Some(q);
            }
            m &= m - 1;
        }
        None
    }
}
