use std::cmp::Ordering;

pub(crate) const KARATSUBA: usize = 32;
pub(crate) const TOOM3: usize = 256;
const CHAINED: usize = 8;
const SHORT: usize = 4;

pub(crate) fn trim(v: &mut Vec<u64>) {
    while v.last() == Some(&0) {
        v.pop();
    }
}

pub(crate) fn trimmed(v: &[u64]) -> &[u64] {
    let len = v.iter().rposition(|&x| x != 0).map_or(0, |i| i + 1);
    &v[..len]
}

pub(crate) fn cmp(a: &[u64], b: &[u64]) -> Ordering {
    a.len()
        .cmp(&b.len())
        .then_with(|| a.iter().rev().cmp(b.iter().rev()))
}

#[inline]
fn step4(
    x: [u64; 4],
    y: [u64; 4],
    carry: bool,
    op: &impl Fn(u64, u64, bool) -> (u64, bool),
) -> ([u64; 4], bool) {
    let (r0, c) = op(x[0], y[0], carry);
    let (r1, c) = op(x[1], y[1], c);
    let (r2, c) = op(x[2], y[2], c);
    let (r3, c) = op(x[3], y[3], c);
    ([r0, r1, r2, r3], c)
}

#[inline]
fn chain(acc: &mut [u64], b: &[u64], op: impl Fn(u64, u64, bool) -> (u64, bool)) -> bool {
    let mut carry = false;
    if b.len() < CHAINED {
        for (x, &y) in acc.iter_mut().zip(b) {
            (*x, carry) = op(*x, y, carry);
        }
        return carry;
    }
    let (xs, xr) = acc.as_chunks_mut::<4>();
    let (ys, yr) = b.as_chunks::<4>();
    let end = ys.len() - 1;
    let mut cur = xs[0];
    for (i, &y) in ys[..end].iter().enumerate() {
        let next = xs[i + 1];
        (xs[i], carry) = step4(cur, y, carry, &op);
        cur = next;
    }
    (xs[end], carry) = step4(cur, ys[end], carry, &op);
    for (x, &y) in xr.iter_mut().zip(yr) {
        (*x, carry) = op(*x, y, carry);
    }
    carry
}

pub(crate) fn add_into(acc: &mut [u64], b: &[u64]) -> bool {
    let (lo, hi) = acc.split_at_mut(b.len());
    if chain(lo, b, u64::carrying_add) {
        for x in hi {
            let (s, c) = x.overflowing_add(1);
            *x = s;
            if !c {
                return false;
            }
        }
        return true;
    }
    false
}

#[inline]
pub(crate) fn add_small(acc: &mut [u64], y: u128) -> bool {
    let (first, rest) = acc.split_first_mut().expect("at least one limb");
    let (sum, overflow) = first.overflowing_add(y as u64);
    *first = sum;
    let mut carry = (y >> 64) + u128::from(overflow);
    for x in rest {
        if carry == 0 {
            return false;
        }
        let s = u128::from(*x) + carry;
        *x = s as u64;
        carry = s >> 64;
    }
    carry != 0
}

pub(crate) fn sub_into(acc: &mut [u64], b: &[u64]) -> bool {
    let (lo, hi) = acc.split_at_mut(b.len());
    if chain(lo, b, u64::borrowing_sub) {
        for x in hi {
            let (s, b) = x.overflowing_sub(1);
            *x = s;
            if !b {
                return false;
            }
        }
        return true;
    }
    false
}

pub(crate) fn add(a: &[u64], b: &[u64]) -> Vec<u64> {
    let (a, b) = if a.len() >= b.len() { (a, b) } else { (b, a) };
    let mut out = Vec::with_capacity(a.len() + 1);
    out.extend_from_slice(a);
    let carry = add_into(&mut out, b);
    out.push(u64::from(carry));
    out
}

pub(crate) fn sub(a: &[u64], b: &[u64]) -> Vec<u64> {
    let mut out = a.to_vec();
    let borrow = sub_into(&mut out, b);
    debug_assert!(!borrow);
    out
}

#[inline]
pub(crate) fn mac_row(acc: &mut [u64], b: &[u64], c: u64) -> u64 {
    let mut carry = 0u64;
    for (x, &y) in acc.iter_mut().zip(b) {
        let t = u128::from(y) * u128::from(c) + u128::from(*x) + u128::from(carry);
        *x = t as u64;
        carry = (t >> 64) as u64;
    }
    carry
}

fn schoolbook(out: &mut [u64], a: &[u64], b: &[u64]) {
    out.fill(0);
    for (i, &ai) in a.iter().enumerate() {
        if ai != 0 {
            let carry = mac_row(&mut out[i..], b, ai);
            out[i + b.len()] = carry;
        }
    }
}

fn schoolbook_square(out: &mut [u64], a: &[u64]) {
    let n = a.len();
    out.fill(0);
    for i in 0..n {
        let carry = mac_row(&mut out[2 * i + 1..], &a[i + 1..], a[i]);
        out[i + n] = carry;
    }
    let mut top = 0u64;
    for x in out.iter_mut() {
        let next = *x >> 63;
        *x = (*x << 1) | top;
        top = next;
    }
    let mut carry = 0u128;
    for (i, &ai) in a.iter().enumerate() {
        let sq = u128::from(ai) * u128::from(ai);
        let t = u128::from(out[2 * i]) + u128::from(sq as u64) + carry;
        out[2 * i] = t as u64;
        let t = u128::from(out[2 * i + 1]) + (sq >> 64) + (t >> 64);
        out[2 * i + 1] = t as u64;
        carry = t >> 64;
    }
}

pub(crate) fn mul_to(out: &mut [u64], a: &[u64], b: &[u64]) {
    debug_assert_eq!(out.len(), a.len() + b.len());
    if a.as_ptr() == b.as_ptr() && a.len() == b.len() {
        square_to(out, a);
        return;
    }
    let (a, b) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    if a.is_empty() {
        out.fill(0);
        return;
    }
    if a.len() <= KARATSUBA {
        schoolbook(out, a, b);
        return;
    }
    if 2 * a.len() <= b.len() {
        out.fill(0);
        let mut part = vec![0u64; 2 * a.len()];
        for (i, chunk) in b.chunks(a.len()).enumerate() {
            let part = &mut part[..a.len() + chunk.len()];
            mul_to(part, a, chunk);
            add_into(&mut out[i * a.len()..], part);
        }
        return;
    }
    if a.len() > TOOM3 {
        toom3(out, a, b);
        return;
    }
    let m = b.len() / 2;
    let (a0, a1) = a.split_at(m);
    let (b0, b1) = b.split_at(m);
    let (lo, hi) = out.split_at_mut(2 * m);
    mul_to(lo, a0, b0);
    mul_to(hi, a1, b1);
    let (da, a_negative) = difference(a1, a0);
    let (db, b_negative) = difference(b1, b0);
    let mut middle = add(trimmed(lo), trimmed(hi));
    if !da.is_empty() && !db.is_empty() {
        let product = mul(&da, &db);
        let product = trimmed(&product);
        if a_negative == b_negative {
            sub_into(&mut middle, product);
        } else {
            if middle.len() < product.len() {
                middle.resize(product.len(), 0);
            }
            if add_into(&mut middle, product) {
                middle.push(1);
            }
        }
    }
    add_into(&mut out[m..], trimmed(&middle));
}

fn difference(x: &[u64], y: &[u64]) -> (Vec<u64>, bool) {
    let (x, y) = (trimmed(x), trimmed(y));
    let (mut d, negative) = if cmp(x, y) == Ordering::Less {
        (sub(y, x), true)
    } else {
        (sub(x, y), false)
    };
    trim(&mut d);
    (d, negative)
}

pub(crate) fn square_to(out: &mut [u64], a: &[u64]) {
    debug_assert_eq!(out.len(), 2 * a.len());
    if a.len() <= KARATSUBA {
        schoolbook_square(out, a);
        return;
    }
    if a.len() > TOOM3 {
        toom3_square(out, a);
        return;
    }
    let m = a.len() / 2;
    let (a0, a1) = a.split_at(m);
    let (lo, hi) = out.split_at_mut(2 * m);
    square_to(lo, a0);
    square_to(hi, a1);
    let d = difference(a1, a0).0;
    let mut middle = add(trimmed(lo), trimmed(hi));
    sub_into(&mut middle, trimmed(&square(&d)));
    add_into(&mut out[m..], trimmed(&middle));
}

struct Signed {
    negative: bool,
    magnitude: Vec<u64>,
}

impl Signed {
    fn new(negative: bool, mut magnitude: Vec<u64>) -> Self {
        trim(&mut magnitude);
        Self {
            negative: negative && !magnitude.is_empty(),
            magnitude,
        }
    }

    fn of(limbs: &[u64]) -> Self {
        Self::new(false, limbs.to_vec())
    }

    fn combine(&self, negative: bool, other: &Self) -> Self {
        let (a, b) = (self.magnitude.as_slice(), other.magnitude.as_slice());
        if self.negative == negative {
            return Self::new(negative, add(a, b));
        }
        if cmp(a, b) == Ordering::Less {
            Self::new(negative, sub(b, a))
        } else {
            Self::new(self.negative, sub(a, b))
        }
    }

    fn plus(&self, other: &Self) -> Self {
        self.combine(other.negative, other)
    }

    fn minus(&self, other: &Self) -> Self {
        self.combine(!other.negative, other)
    }

    fn double(&self) -> Self {
        Self::new(self.negative, shl(&self.magnitude, 1))
    }

    fn half(mut self) -> Self {
        shr_in_place(&mut self.magnitude, 1);
        Self::new(self.negative, self.magnitude)
    }

    fn third(mut self) -> Self {
        let rest = Reciprocal::new(3).div_rem_in_place(&mut self.magnitude);
        debug_assert_eq!(rest, 0);
        Self::new(self.negative, self.magnitude)
    }

    fn times(&self, other: &Self) -> Self {
        Self::new(
            self.negative != other.negative,
            mul(&self.magnitude, &other.magnitude),
        )
    }

    fn squared(&self) -> Self {
        Self::new(false, square(&self.magnitude))
    }
}

fn thirds(x: &[u64], k: usize) -> (&[u64], &[u64], &[u64]) {
    let low = x.len().min(k);
    let middle = x.len().min(2 * k);
    (
        trimmed(&x[..low]),
        trimmed(&x[low..middle]),
        trimmed(&x[middle..]),
    )
}

fn evaluate(m0: &[u64], m1: &[u64], m2: &[u64]) -> (Signed, Signed, Signed) {
    let even = Signed::of(&add(m0, m2));
    let odd = Signed::of(m1);
    let at_one = even.plus(&odd);
    let at_minus_one = even.minus(&odd);
    let at_minus_two = at_minus_one
        .plus(&Signed::of(m2))
        .double()
        .minus(&Signed::of(m0));
    (at_one, at_minus_one, at_minus_two)
}

fn interpolate(out: &mut [u64], k: usize, values: [Signed; 5]) {
    let [r0, r1, rm1, rm2, r4] = values;
    let r3 = rm2.minus(&r1).third();
    let r1 = r1.minus(&rm1).half();
    let r2 = rm1.minus(&r0);
    let r3 = r2.minus(&r3).half().plus(&r4.double());
    let r2 = r2.plus(&r1).minus(&r4);
    let r1 = r1.minus(&r3);
    debug_assert!(!r1.negative && !r2.negative && !r3.negative);
    out.fill(0);
    for (i, part) in [r0, r1, r2, r3, r4].iter().enumerate() {
        if !part.magnitude.is_empty() {
            add_into(&mut out[i * k..], &part.magnitude);
        }
    }
}

fn toom3(out: &mut [u64], a: &[u64], b: &[u64]) {
    let k = b.len().div_ceil(3);
    let (a0, a1, a2) = thirds(a, k);
    let (b0, b1, b2) = thirds(b, k);
    let (p1, pm1, pm2) = evaluate(a0, a1, a2);
    let (q1, qm1, qm2) = evaluate(b0, b1, b2);
    interpolate(
        out,
        k,
        [
            Signed::new(false, mul(a0, b0)),
            p1.times(&q1),
            pm1.times(&qm1),
            pm2.times(&qm2),
            Signed::new(false, mul(a2, b2)),
        ],
    );
}

fn toom3_square(out: &mut [u64], a: &[u64]) {
    let k = a.len().div_ceil(3);
    let (a0, a1, a2) = thirds(a, k);
    let (p1, pm1, pm2) = evaluate(a0, a1, a2);
    interpolate(
        out,
        k,
        [
            Signed::new(false, square(a0)),
            p1.squared(),
            pm1.squared(),
            pm2.squared(),
            Signed::new(false, square(a2)),
        ],
    );
}

fn square(a: &[u64]) -> Vec<u64> {
    let mut out = vec![0u64; 2 * a.len()];
    square_to(&mut out, a);
    out
}

#[inline]
fn mul_limb(a: &[u64], c: u64, capacity: usize) -> Vec<u64> {
    let mut out = Vec::with_capacity(capacity);
    let mut carry = 0u64;
    out.extend(a.iter().map(|&x| {
        let t = u128::from(x) * u128::from(c) + u128::from(carry);
        carry = (t >> 64) as u64;
        t as u64
    }));
    out.push(carry);
    out
}

fn mul_short(a: &[u64], b: &[u64]) -> Vec<u64> {
    let mut out = [0u64; 2 * SHORT];
    for (i, &x) in a.iter().enumerate() {
        let mut carry = 0u64;
        for (o, &y) in out[i..].iter_mut().zip(b) {
            let product = u128::from(x) * u128::from(y) + u128::from(*o);
            let (low, over) = (product as u64).overflowing_add(carry);
            *o = low;
            carry = (product >> 64) as u64 + u64::from(over);
        }
        out[i + b.len()] = carry;
    }
    out[..a.len() + b.len()].to_vec()
}

pub(crate) fn mul(a: &[u64], b: &[u64]) -> Vec<u64> {
    let len = a.len() + b.len();
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    match short {
        [c] => mul_limb(long, *c, len),
        [_, ..] if long.len() <= SHORT && a.as_ptr() != b.as_ptr() => mul_short(short, long),
        [c, rest @ ..] if short.len() <= KARATSUBA && a.as_ptr() != b.as_ptr() => {
            let mut out = mul_limb(long, *c, len);
            for (i, &x) in rest.iter().enumerate() {
                let carry = if x == 0 {
                    0
                } else {
                    mac_row(&mut out[i + 1..], long, x)
                };
                out.push(carry);
            }
            out
        }
        _ => {
            let mut out = vec![0u64; len];
            mul_to(&mut out, a, b);
            out
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Reciprocal {
    divisor: u64,
    shift: u32,
    inverse: u64,
}

impl Reciprocal {
    pub(crate) const fn new(divisor: u64) -> Self {
        debug_assert!(divisor != 0);
        let shift = divisor.leading_zeros();
        let divisor = divisor << shift;
        let inverse = (u128::MAX / divisor as u128) as u64;
        Self {
            divisor,
            shift,
            inverse,
        }
    }

    #[inline]
    pub(crate) fn divide(self, high: u64, low: u64) -> (u64, u64) {
        let q = u128::from(self.inverse) * u128::from(high);
        let q = q.wrapping_add((u128::from(high) << 64) | u128::from(low));
        let mut q1 = ((q >> 64) as u64).wrapping_add(1);
        let q0 = q as u64;
        let r = low.wrapping_sub(q1.wrapping_mul(self.divisor));
        let mask = u64::from(r > q0).wrapping_neg();
        q1 = q1.wrapping_add(mask);
        let mut r = r.wrapping_add(self.divisor & mask);
        if r >= self.divisor {
            q1 += 1;
            r -= self.divisor;
        }
        (q1, r)
    }

    pub(crate) fn div_rem_in_place(self, a: &mut [u64]) -> u64 {
        let s = self.shift;
        let Some(&top) = a.last() else {
            return 0;
        };
        if s == 0 {
            let mut r = 0;
            for x in a.iter_mut().rev() {
                let (q, rr) = self.divide(r, *x);
                *x = q;
                r = rr;
            }
            return r;
        }
        let mut r = top >> (64 - s);
        for i in (0..a.len()).rev() {
            let low = if i > 0 {
                (a[i] << s) | (a[i - 1] >> (64 - s))
            } else {
                a[i] << s
            };
            let (q, rr) = self.divide(r, low);
            a[i] = q;
            r = rr;
        }
        r >> s
    }

    pub(crate) fn rem(self, a: &[u64]) -> u64 {
        let s = self.shift;
        let Some(&top) = a.last() else {
            return 0;
        };
        if s == 0 {
            let mut r = 0;
            for &x in a.iter().rev() {
                r = self.divide(r, x).1;
            }
            return r;
        }
        let mut r = top >> (64 - s);
        for i in (0..a.len()).rev() {
            let low = if i > 0 {
                (a[i] << s) | (a[i - 1] >> (64 - s))
            } else {
                a[i] << s
            };
            r = self.divide(r, low).1;
        }
        r >> s
    }
}

fn sub_mul(a: &mut [u64], b: &[u64], c: u64) -> u64 {
    let mut borrow = 0u64;
    for (x, &y) in a.iter_mut().zip(b) {
        let p = u128::from(y) * u128::from(c) + u128::from(borrow);
        let (d, under) = x.overflowing_sub(p as u64);
        *x = d;
        borrow = ((p >> 64) as u64) + u64::from(under);
    }
    borrow
}

pub(crate) fn knuth(a: &mut Vec<u64>, b: &[u64], keep: bool) -> Vec<u64> {
    let n = b.len();
    debug_assert!(n >= 2 && a.len() >= n);
    debug_assert_eq!(b[n - 1].leading_zeros(), 0);
    let top = b[n - 1];
    let next = b[n - 2];
    let reciprocal = Reciprocal::new(top);
    let q_len = a.len() - n + 1;
    let mut q = if keep { vec![0u64; q_len] } else { Vec::new() };
    let mut a0 = 0u64;
    for j in (0..q_len).rev() {
        let a1 = a[j + n - 1];
        let a2 = a[j + n - 2];
        let (mut q0, mut r) = if a0 < top {
            let (q0, r) = reciprocal.divide(a0, a1);
            (q0, u128::from(r))
        } else {
            (u64::MAX, u128::from(a0) + u128::from(a1))
        };
        while r <= u128::from(u64::MAX)
            && ((r << 64) | u128::from(a2)) < u128::from(q0) * u128::from(next)
        {
            q0 -= 1;
            r += u128::from(top);
        }
        let mut borrow = sub_mul(&mut a[j..j + n], b, q0);
        if borrow > a0 {
            q0 -= 1;
            if add_into(&mut a[j..j + n], b) {
                borrow -= 1;
            }
        }
        debug_assert_eq!(borrow, a0);
        if keep {
            q[j] = q0;
        }
        a0 = a[j + n - 1];
        a.truncate(j + n - 1);
    }
    a.push(a0);
    trim(a);
    trim(&mut q);
    q
}

pub(crate) fn shl(a: &[u64], bits: u64) -> Vec<u64> {
    let limbs = (bits / 64) as usize;
    let s = (bits % 64) as u32;
    let mut out = Vec::with_capacity(a.len() + limbs + 1);
    out.resize(limbs, 0);
    if s == 0 {
        out.extend_from_slice(a);
    } else {
        let mut carry = 0u64;
        out.extend(a.iter().map(|&x| {
            let shifted = (x << s) | carry;
            carry = x >> (64 - s);
            shifted
        }));
        if carry != 0 {
            out.push(carry);
        }
    }
    out
}

pub(crate) fn shr_in_place(v: &mut Vec<u64>, bits: u64) {
    let limbs = usize::try_from(bits / 64).unwrap_or(usize::MAX);
    if limbs >= v.len() {
        v.clear();
        return;
    }
    v.drain(..limbs);
    let s = (bits % 64) as u32;
    if s != 0 {
        for i in 1..v.len() {
            v[i - 1] = (v[i - 1] >> s) | (v[i] << (64 - s));
        }
        if let Some(last) = v.last_mut() {
            *last >>= s;
        }
    }
    trim(v);
}

#[derive(Clone, Copy)]
pub(crate) struct Pair {
    high: u64,
    low: u64,
    shift: u32,
    inverse: u64,
}

impl Pair {
    pub(crate) fn new(divisor: u128) -> Self {
        debug_assert!(divisor >> 64 != 0);
        let shift = divisor.leading_zeros();
        let divisor = divisor << shift;
        let (high, low) = ((divisor >> 64) as u64, divisor as u64);
        let mut inverse = Reciprocal::new(high).inverse;
        let (mut p, carry) = high.wrapping_mul(inverse).overflowing_add(low);
        if carry {
            inverse = inverse.wrapping_sub(1);
            if p >= high {
                inverse = inverse.wrapping_sub(1);
                p = p.wrapping_sub(high);
            }
            p = p.wrapping_sub(high);
        }
        let t = u128::from(inverse) * u128::from(low);
        let (p, carry) = p.overflowing_add((t >> 64) as u64);
        if carry {
            inverse = inverse.wrapping_sub(1);
            if p > high || (p == high && t as u64 >= low) {
                inverse = inverse.wrapping_sub(1);
            }
        }
        Self {
            high,
            low,
            shift,
            inverse,
        }
    }

    #[inline]
    fn divide(self, top: u128, low: u64) -> (u64, u128) {
        let divisor = (u128::from(self.high) << 64) | u128::from(self.low);
        let q = (u128::from(self.inverse) * (top >> 64)).wrapping_add(top);
        let (mut q1, q0) = ((q >> 64) as u64, q as u64);
        let r1 = (top as u64).wrapping_sub(q1.wrapping_mul(self.high));
        let t = u128::from(self.low) * u128::from(q1);
        let mut r = ((u128::from(r1) << 64) | u128::from(low))
            .wrapping_sub(t)
            .wrapping_sub(divisor);
        q1 = q1.wrapping_add(1);
        if (r >> 64) as u64 >= q0 {
            q1 = q1.wrapping_sub(1);
            r = r.wrapping_add(divisor);
        }
        if r >= divisor {
            q1 += 1;
            r -= divisor;
        }
        (q1, r)
    }

    pub(crate) fn div_rem_in_place(self, a: &mut [u64]) -> u128 {
        let s = self.shift;
        let Some(&top) = a.last() else {
            return 0;
        };
        if s == 0 {
            let mut r = 0;
            for x in a.iter_mut().rev() {
                let (q, rr) = self.divide(r, *x);
                *x = q;
                r = rr;
            }
            return r;
        }
        let mut r = u128::from(top >> (64 - s));
        for i in (0..a.len()).rev() {
            let low = if i > 0 {
                (a[i] << s) | (a[i - 1] >> (64 - s))
            } else {
                a[i] << s
            };
            let (q, rr) = self.divide(r, low);
            a[i] = q;
            r = rr;
        }
        r >> s
    }

    pub(crate) fn rem(self, a: &[u64]) -> u128 {
        let s = self.shift;
        let Some(&top) = a.last() else {
            return 0;
        };
        if s == 0 {
            let mut r = 0;
            for &x in a.iter().rev() {
                r = self.divide(r, x).1;
            }
            return r;
        }
        let mut r = u128::from(top >> (64 - s));
        for i in (0..a.len()).rev() {
            let low = if i > 0 {
                (a[i] << s) | (a[i - 1] >> (64 - s))
            } else {
                a[i] << s
            };
            r = self.divide(r, low).1;
        }
        r >> s
    }
}
