use std::iter::{Product, Sum};
use std::ops::{
    Add, AddAssign, Div, DivAssign, Mul, MulAssign, Rem, RemAssign, Shl, ShlAssign, Shr, ShrAssign,
    Sub, SubAssign,
};

use crate::limbs::{self, Pair, Reciprocal};
use crate::uint::{BigUint, Repr};

const BURNIKEL_ZIEGLER: usize = 64;

fn wide(value: u128, carry: bool) -> BigUint {
    if carry {
        BigUint::from_vec(vec![value as u64, (value >> 64) as u64, 1])
    } else {
        BigUint::small(value)
    }
}

#[inline]
pub(crate) fn add_ref(a: &BigUint, b: &BigUint) -> BigUint {
    if let (Some(x), Some(y)) = (a.as_small(), b.as_small()) {
        let (sum, carry) = x.overflowing_add(y);
        return wide(sum, carry);
    }
    let (long, short) = if a.len() >= b.len() { (a, b) } else { (b, a) };
    let mut out = long.clone();
    add_assign_wide(&mut out, short);
    out
}

#[inline]
pub(crate) fn add_assign_ref(a: &mut BigUint, b: &BigUint) {
    if let (Repr::Large(limbs), Some(y)) = (&mut a.repr, b.as_small()) {
        if limbs::add_small(limbs, y) {
            limbs.push(1);
        }
        return;
    }
    add_assign_wide(a, b);
}

fn add_assign_wide(a: &mut BigUint, b: &BigUint) {
    if let (Some(x), Some(y)) = (a.as_small(), b.as_small()) {
        let (sum, carry) = x.overflowing_add(y);
        *a = wide(sum, carry);
        return;
    }
    if let Repr::Large(limbs) = &mut a.repr {
        let other = b.limbs();
        if limbs.len() < other.len() {
            limbs.resize(other.len(), 0);
        }
        if limbs::add_into(limbs, &other) {
            limbs.push(1);
        }
        return;
    }
    *a = add_ref(a, b);
}

fn underflow() -> ! {
    panic!("Cannot subtract b from a because b is larger than a.")
}

pub(crate) fn sub_ref(a: &BigUint, b: &BigUint) -> BigUint {
    if let (Some(x), Some(y)) = (a.as_small(), b.as_small()) {
        return BigUint::small(x.checked_sub(y).unwrap_or_else(|| underflow()));
    }
    let mut out = a.clone();
    sub_assign_ref(&mut out, b);
    out
}

pub(crate) fn sub_assign_ref(a: &mut BigUint, b: &BigUint) {
    if let (Some(x), Some(y)) = (a.as_small(), b.as_small()) {
        *a = BigUint::small(x.checked_sub(y).unwrap_or_else(|| underflow()));
        return;
    }
    let Repr::Large(limbs) = &mut a.repr else {
        underflow();
    };
    let other = b.limbs();
    if other.len() > limbs.len() || limbs::sub_into(limbs, &other) {
        underflow();
    }
    a.normalize();
}

fn mul_small(x: u128, y: u128) -> BigUint {
    if (x | y) >> 64 == 0 {
        return BigUint::small(x * y);
    }
    let (x0, x1) = (x as u64, (x >> 64) as u64);
    let (y0, y1) = (y as u64, (y >> 64) as u64);
    let low = u128::from(x0) * u128::from(y0);
    let cross = u128::from(x0) * u128::from(y1);
    let other = u128::from(x1) * u128::from(y0);
    let middle = (low >> 64) + u128::from(cross as u64) + u128::from(other as u64);
    let high = u128::from(x1) * u128::from(y1) + (cross >> 64) + (other >> 64) + (middle >> 64);
    BigUint::from_vec(vec![
        low as u64,
        middle as u64,
        high as u64,
        (high >> 64) as u64,
    ])
}

pub(crate) fn mul_ref(a: &BigUint, b: &BigUint) -> BigUint {
    if let (Some(x), Some(y)) = (a.as_small(), b.as_small()) {
        return mul_small(x, y);
    }
    if a.is_zero() || b.is_zero() {
        return BigUint::ZERO;
    }
    if std::ptr::eq(a, b) {
        let x = a.limbs();
        let mut out = vec![0u64; 2 * x.len()];
        limbs::square_to(&mut out, &x);
        return BigUint::from_vec(out);
    }
    BigUint::from_vec(limbs::mul(&a.limbs(), &b.limbs()))
}

fn divide_by_zero() -> ! {
    panic!("attempt to divide by zero")
}

pub(crate) fn div_rem_ref(a: &BigUint, b: &BigUint) -> (BigUint, BigUint) {
    if let (Some(x), Some(y)) = (a.as_small(), b.as_small()) {
        if y == 0 {
            divide_by_zero();
        }
        if (x | y) >> 64 == 0 {
            let (x, y) = (x as u64, y as u64);
            return (BigUint::from(x / y), BigUint::from(x % y));
        }
        return (BigUint::small(x / y), BigUint::small(x % y));
    }
    if b.is_zero() {
        divide_by_zero();
    }
    if a < b {
        return (BigUint::ZERO, a.clone());
    }
    let divisor = b.limbs();
    if let [d] = *divisor {
        let mut q = a.limbs().to_vec();
        let r = Reciprocal::new(d).div_rem_in_place(&mut q);
        return (BigUint::from_vec(q), BigUint::from(r));
    }
    if let Some(d) = b.as_small() {
        let mut q = a.limbs().to_vec();
        let r = Pair::new(d).div_rem_in_place(&mut q);
        return (BigUint::from_vec(q), BigUint::small(r));
    }
    let shift = u64::from(divisor[divisor.len() - 1].leading_zeros());
    if shift == 0 {
        return div_rem_normalized(a.limbs().to_vec(), &divisor);
    }
    let u = limbs::shl(&a.limbs(), shift);
    let d = limbs::shl(&divisor, shift);
    let (q, mut r) = div_rem_normalized(u, &d);
    shr_assign_ref(&mut r, shift);
    (q, r)
}

pub(crate) fn div_ref(a: &BigUint, b: &BigUint) -> BigUint {
    if let (Some(x), Some(y)) = (a.as_small(), b.as_small()) {
        if y == 0 {
            divide_by_zero();
        }
        if (x | y) >> 64 == 0 {
            return BigUint::from(x as u64 / y as u64);
        }
        return BigUint::small(x / y);
    }
    if b.is_zero() {
        divide_by_zero();
    }
    if a < b {
        return BigUint::ZERO;
    }
    let divisor = b.limbs();
    if divisor.len() <= 2 || a.len() > 2 * BURNIKEL_ZIEGLER && divisor.len() > BURNIKEL_ZIEGLER {
        return div_rem_ref(a, b).0;
    }
    let shift = u64::from(divisor[divisor.len() - 1].leading_zeros());
    let q = if shift == 0 {
        limbs::knuth(&mut a.limbs().to_vec(), &divisor, true)
    } else {
        limbs::knuth(
            &mut limbs::shl(&a.limbs(), shift),
            &limbs::shl(&divisor, shift),
            true,
        )
    };
    BigUint::from_vec(q)
}

fn div_rem_normalized(mut u: Vec<u64>, d: &[u64]) -> (BigUint, BigUint) {
    if u.len() > 2 * BURNIKEL_ZIEGLER && d.len() > BURNIKEL_ZIEGLER {
        return burnikel_ziegler(&BigUint::from_vec(u), &BigUint::from_slice(d));
    }
    let q = limbs::knuth(&mut u, d, true);
    (BigUint::from_vec(q), BigUint::from_vec(u))
}

pub(crate) fn rem_ref(a: &BigUint, b: &BigUint) -> BigUint {
    if let Some(y) = b.as_small() {
        if y == 0 {
            divide_by_zero();
        }
        if let Some(x) = a.as_small() {
            if (x | y) >> 64 == 0 {
                return BigUint::from((x as u64) % (y as u64));
            }
            return BigUint::small(x % y);
        }
        if y >> 64 == 0 {
            return BigUint::from(Reciprocal::new(y as u64).rem(&a.limbs()));
        }
        return BigUint::small(Pair::new(y).rem(&a.limbs()));
    }
    if a < b {
        return a.clone();
    }
    let divisor = b.limbs();
    let shift = u64::from(divisor[divisor.len() - 1].leading_zeros());
    if shift == 0 {
        return rem_normalized(a.limbs().to_vec(), &divisor);
    }
    let mut r = rem_normalized(limbs::shl(&a.limbs(), shift), &limbs::shl(&divisor, shift));
    shr_assign_ref(&mut r, shift);
    r
}

fn rem_normalized(mut u: Vec<u64>, d: &[u64]) -> BigUint {
    if u.len() > 2 * BURNIKEL_ZIEGLER && d.len() > BURNIKEL_ZIEGLER {
        return div_rem_normalized(u, d).1;
    }
    limbs::knuth(&mut u, d, false);
    BigUint::from_vec(u)
}

fn split(value: BigUint, level: usize) -> (BigUint, BigUint) {
    let mut limbs = value.into_vec();
    if limbs.len() <= level {
        return (BigUint::ZERO, BigUint::from_vec(limbs));
    }
    let high = BigUint::from_slice(&limbs[level..]);
    limbs.truncate(level);
    (high, BigUint::from_vec(limbs))
}

fn concat(high: &BigUint, low: BigUint, level: usize) -> BigUint {
    let mut limbs = low.into_vec();
    limbs.resize(level, 0);
    limbs.extend_from_slice(&high.limbs());
    BigUint::from_vec(limbs)
}

fn burnikel_ziegler(u: &BigUint, d: &BigUint) -> (BigUint, BigUint) {
    let mut unit = 1;
    while d.len().div_ceil(unit) > BURNIKEL_ZIEGLER {
        unit *= 2;
    }
    let level = d.len().div_ceil(unit) * unit;
    let pad = (level - d.len()) as u64 * 64;
    let b = shl_ref(d, pad);
    let a = shl_ref(u, pad).into_vec();
    let mut blocks = a.len().div_ceil(level);
    let mut r = BigUint::from_slice(&a[(blocks - 1) * level..]);
    if r < b {
        blocks -= 1;
    } else {
        r = BigUint::ZERO;
    }
    let mut q = vec![0u64; blocks * level];
    for i in (0..blocks).rev() {
        let block = BigUint::from_slice(&a[i * level..(i + 1) * level]);
        let (digits, rest) = two_by_one(r, block, b.clone(), level);
        let digits = digits.limbs();
        q[i * level..i * level + digits.len()].copy_from_slice(&digits);
        r = rest;
    }
    (BigUint::from_vec(q), shr_ref(&r, pad))
}

fn two_by_one(ah: BigUint, al: BigUint, b: BigUint, level: usize) -> (BigUint, BigUint) {
    debug_assert!(ah < b);
    if level <= BURNIKEL_ZIEGLER {
        return div_rem_ref(&concat(&ah, al, level), &b);
    }
    let shift = level as u64 * 64 - b.bits();
    if shift == 0 {
        return two_by_one_normalized(ah, al, b, level);
    }
    let b = shl_ref(&b, shift);
    let (ah, al) = split(shl_ref(&concat(&ah, al, level), shift), level);
    let (q, r) = two_by_one_normalized(ah, al, b, level);
    (q, shr_ref(&r, shift))
}

fn two_by_one_normalized(ah: BigUint, al: BigUint, b: BigUint, level: usize) -> (BigUint, BigUint) {
    let level = level / 2;
    let (a1, a2) = split(ah, level);
    let (a3, a4) = split(al, level);
    let (b1, b2) = split(b, level);
    let (q1, r) = three_by_two(a1, a2, a3, &b1, b2.clone(), level);
    let (r1, r2) = split(r, level);
    let (q2, s) = three_by_two(r1, r2, a4, &b1, b2, level);
    (concat(&q1, q2, level), s)
}

fn three_by_two(
    a1: BigUint,
    a2: BigUint,
    a3: BigUint,
    b1: &BigUint,
    b2: BigUint,
    level: usize,
) -> (BigUint, BigUint) {
    let (mut q, r1, d);
    if a1 < *b1 {
        (q, r1) = two_by_one(a1, a2, b1.clone(), level);
        d = mul_ref(&q, &b2);
    } else {
        q = BigUint::from_vec(vec![u64::MAX; level]);
        r1 = add_ref(&concat(&sub_ref(&a1, b1), a2, level), b1);
        d = sub_ref(&shl_ref(&b2, level as u64 * 64), &b2);
    }
    let mut r = concat(&r1, a3, level);
    if r < d {
        let b = concat(b1, b2, level);
        sub_assign_ref(&mut q, &BigUint::ONE);
        add_assign_ref(&mut r, &b);
        if r < d {
            sub_assign_ref(&mut q, &BigUint::ONE);
            add_assign_ref(&mut r, &b);
        }
    }
    sub_assign_ref(&mut r, &d);
    (q, r)
}

pub(crate) fn shl_ref(a: &BigUint, bits: u64) -> BigUint {
    if let Some(x) = a.as_small() {
        if x == 0 {
            return BigUint::ZERO;
        }
        if bits < 128 && u64::from(x.leading_zeros()) >= bits {
            return BigUint::small(x << bits);
        }
    }
    BigUint::from_vec(limbs::shl(&a.limbs(), bits))
}

pub(crate) fn shr_ref(a: &BigUint, bits: u64) -> BigUint {
    match &a.repr {
        Repr::Small(_) => {
            let x = a.as_small().unwrap_or(0);
            BigUint::small(if bits >= 128 { 0 } else { x >> bits })
        }
        Repr::Large(v) => {
            let skip = usize::try_from(bits / 64).unwrap_or(usize::MAX);
            if skip >= v.len() {
                return BigUint::ZERO;
            }
            let mut rest = v[skip..].to_vec();
            limbs::shr_in_place(&mut rest, bits % 64);
            BigUint::from_vec(rest)
        }
    }
}

fn shr_assign_ref(a: &mut BigUint, bits: u64) {
    match &mut a.repr {
        Repr::Small(_) => {
            let x = a.as_small().unwrap_or(0);
            *a = BigUint::small(if bits >= 128 { 0 } else { x >> bits });
        }
        Repr::Large(v) => {
            limbs::shr_in_place(v, bits);
            a.normalize();
        }
    }
}

impl Add<&BigUint> for &BigUint {
    type Output = BigUint;

    fn add(self, other: &BigUint) -> BigUint {
        add_ref(self, other)
    }
}

impl Add<BigUint> for &BigUint {
    type Output = BigUint;

    fn add(self, mut other: BigUint) -> BigUint {
        add_assign_ref(&mut other, self);
        other
    }
}

impl Add<&BigUint> for BigUint {
    type Output = BigUint;

    fn add(mut self, other: &BigUint) -> BigUint {
        add_assign_ref(&mut self, other);
        self
    }
}

impl Add<BigUint> for BigUint {
    type Output = BigUint;

    fn add(self, other: BigUint) -> BigUint {
        if self.len() >= other.len() {
            self + &other
        } else {
            other + &self
        }
    }
}

impl Sub<&BigUint> for &BigUint {
    type Output = BigUint;

    fn sub(self, other: &BigUint) -> BigUint {
        sub_ref(self, other)
    }
}

impl Sub<BigUint> for &BigUint {
    type Output = BigUint;

    fn sub(self, other: BigUint) -> BigUint {
        sub_ref(self, &other)
    }
}

impl Sub<&BigUint> for BigUint {
    type Output = BigUint;

    fn sub(mut self, other: &BigUint) -> BigUint {
        sub_assign_ref(&mut self, other);
        self
    }
}

impl Sub<BigUint> for BigUint {
    type Output = BigUint;

    fn sub(mut self, other: BigUint) -> BigUint {
        sub_assign_ref(&mut self, &other);
        self
    }
}

macro_rules! by_reference {
    ($imp:ident, $method:ident, $func:expr) => {
        impl $imp<&BigUint> for &BigUint {
            type Output = BigUint;

            fn $method(self, other: &BigUint) -> BigUint {
                $func(self, other)
            }
        }

        impl $imp<BigUint> for &BigUint {
            type Output = BigUint;

            fn $method(self, other: BigUint) -> BigUint {
                $func(self, &other)
            }
        }

        impl $imp<&BigUint> for BigUint {
            type Output = BigUint;

            fn $method(self, other: &BigUint) -> BigUint {
                $func(&self, other)
            }
        }

        impl $imp<BigUint> for BigUint {
            type Output = BigUint;

            fn $method(self, other: BigUint) -> BigUint {
                $func(&self, &other)
            }
        }
    };
}

by_reference!(Mul, mul, mul_ref);
by_reference!(Div, div, div_ref);
by_reference!(Rem, rem, rem_ref);

macro_rules! assign_by_reference {
    ($imp:ident, $method:ident, $func:expr) => {
        impl $imp<&BigUint> for BigUint {
            fn $method(&mut self, other: &BigUint) {
                $func(self, other);
            }
        }

        impl $imp<BigUint> for BigUint {
            fn $method(&mut self, other: BigUint) {
                $func(self, &other);
            }
        }
    };
}

assign_by_reference!(AddAssign, add_assign, add_assign_ref);
assign_by_reference!(SubAssign, sub_assign, sub_assign_ref);
assign_by_reference!(MulAssign, mul_assign, |a: &mut BigUint, b| *a =
    mul_ref(a, b));
assign_by_reference!(DivAssign, div_assign, |a: &mut BigUint, b| *a =
    div_ref(a, b));
assign_by_reference!(RemAssign, rem_assign, |a: &mut BigUint, b| *a =
    rem_ref(a, b));

macro_rules! primitive {
    ($($t:ty),*) => {$(
        impl Add<$t> for BigUint {
            type Output = BigUint;

            fn add(mut self, other: $t) -> BigUint {
                add_assign_ref(&mut self, &BigUint::from(other));
                self
            }
        }

        impl Add<$t> for &BigUint {
            type Output = BigUint;

            fn add(self, other: $t) -> BigUint {
                add_ref(self, &BigUint::from(other))
            }
        }

        impl Sub<$t> for BigUint {
            type Output = BigUint;

            fn sub(mut self, other: $t) -> BigUint {
                sub_assign_ref(&mut self, &BigUint::from(other));
                self
            }
        }

        impl Sub<$t> for &BigUint {
            type Output = BigUint;

            fn sub(self, other: $t) -> BigUint {
                sub_ref(self, &BigUint::from(other))
            }
        }

        impl Mul<$t> for BigUint {
            type Output = BigUint;

            fn mul(self, other: $t) -> BigUint {
                mul_ref(&self, &BigUint::from(other))
            }
        }

        impl Mul<$t> for &BigUint {
            type Output = BigUint;

            fn mul(self, other: $t) -> BigUint {
                mul_ref(self, &BigUint::from(other))
            }
        }

        impl Div<$t> for BigUint {
            type Output = BigUint;

            fn div(self, other: $t) -> BigUint {
                div_ref(&self, &BigUint::from(other))
            }
        }

        impl Div<$t> for &BigUint {
            type Output = BigUint;

            fn div(self, other: $t) -> BigUint {
                div_ref(self, &BigUint::from(other))
            }
        }

        impl Rem<$t> for BigUint {
            type Output = BigUint;

            fn rem(self, other: $t) -> BigUint {
                rem_ref(&self, &BigUint::from(other))
            }
        }

        impl Rem<$t> for &BigUint {
            type Output = BigUint;

            fn rem(self, other: $t) -> BigUint {
                rem_ref(self, &BigUint::from(other))
            }
        }

        impl AddAssign<$t> for BigUint {
            fn add_assign(&mut self, other: $t) {
                add_assign_ref(self, &BigUint::from(other));
            }
        }

        impl SubAssign<$t> for BigUint {
            fn sub_assign(&mut self, other: $t) {
                sub_assign_ref(self, &BigUint::from(other));
            }
        }

        impl MulAssign<$t> for BigUint {
            fn mul_assign(&mut self, other: $t) {
                *self = mul_ref(self, &BigUint::from(other));
            }
        }

        impl DivAssign<$t> for BigUint {
            fn div_assign(&mut self, other: $t) {
                *self = div_ref(self, &BigUint::from(other));
            }
        }

        impl RemAssign<$t> for BigUint {
            fn rem_assign(&mut self, other: $t) {
                *self = rem_ref(self, &BigUint::from(other));
            }
        }
    )*};
}

primitive!(u8, u16, u32, u64, u128, usize);

pub(crate) trait ShiftAmount {
    fn amount(self) -> u64;
}

macro_rules! shift_amount_from {
    ($($t:ty),*) => {$(
        impl ShiftAmount for $t {
            fn amount(self) -> u64 {
                u64::from(self)
            }
        }
    )*};
}

shift_amount_from!(u8, u16, u32, u64);

impl ShiftAmount for usize {
    fn amount(self) -> u64 {
        self as u64
    }
}

impl ShiftAmount for i32 {
    fn amount(self) -> u64 {
        u64::try_from(self).unwrap_or_else(|_| panic!("attempt to shift by a negative amount"))
    }
}

macro_rules! shifts {
    ($($t:ty),*) => {$(
        impl Shl<$t> for BigUint {
            type Output = BigUint;

            fn shl(self, bits: $t) -> BigUint {
                shl_ref(&self, bits.amount())
            }
        }

        impl Shl<$t> for &BigUint {
            type Output = BigUint;

            fn shl(self, bits: $t) -> BigUint {
                shl_ref(self, bits.amount())
            }
        }

        impl Shr<$t> for BigUint {
            type Output = BigUint;

            fn shr(mut self, bits: $t) -> BigUint {
                shr_assign_ref(&mut self, bits.amount());
                self
            }
        }

        impl Shr<$t> for &BigUint {
            type Output = BigUint;

            fn shr(self, bits: $t) -> BigUint {
                shr_ref(self, bits.amount())
            }
        }

        impl ShlAssign<$t> for BigUint {
            fn shl_assign(&mut self, bits: $t) {
                *self = shl_ref(self, bits.amount());
            }
        }

        impl ShrAssign<$t> for BigUint {
            fn shr_assign(&mut self, bits: $t) {
                shr_assign_ref(self, bits.amount());
            }
        }
    )*};
}

shifts!(u8, u16, u32, u64, usize, i32);

impl Sum for BigUint {
    fn sum<I: Iterator<Item = BigUint>>(iter: I) -> Self {
        iter.fold(BigUint::ZERO, |mut acc, x| {
            add_assign_ref(&mut acc, &x);
            acc
        })
    }
}

impl<'a> Sum<&'a BigUint> for BigUint {
    fn sum<I: Iterator<Item = &'a BigUint>>(iter: I) -> Self {
        iter.fold(BigUint::ZERO, |mut acc, x| {
            add_assign_ref(&mut acc, x);
            acc
        })
    }
}

impl Product for BigUint {
    fn product<I: Iterator<Item = BigUint>>(iter: I) -> Self {
        iter.fold(BigUint::ONE, |acc, x| mul_ref(&acc, &x))
    }
}

impl<'a> Product<&'a BigUint> for BigUint {
    fn product<I: Iterator<Item = &'a BigUint>>(iter: I) -> Self {
        iter.fold(BigUint::ONE, |acc, x| mul_ref(&acc, x))
    }
}
