use std::cmp::Ordering;
use std::fmt;
use std::iter::{Product, Sum};
use std::ops::{
    Add, AddAssign, Div, DivAssign, Mul, MulAssign, Neg, Rem, RemAssign, Shl, ShlAssign, Shr,
    ShrAssign, Sub, SubAssign,
};
use std::str::FromStr;

use crate::ops::{self, ShiftAmount};
use crate::radix::ParseBigIntError;
use crate::uint::{BigUint, TryFromBigIntError};

#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub struct BigInt {
    negative: bool,
    magnitude: BigUint,
}

impl BigInt {
    pub const ZERO: Self = Self {
        negative: false,
        magnitude: BigUint::ZERO,
    };
    pub const ONE: Self = Self {
        negative: false,
        magnitude: BigUint::ONE,
    };

    fn new(negative: bool, magnitude: BigUint) -> Self {
        Self {
            negative: negative && !magnitude.is_zero(),
            magnitude,
        }
    }

    #[must_use]
    pub fn magnitude(&self) -> &BigUint {
        &self.magnitude
    }

    #[must_use]
    pub fn is_negative(&self) -> bool {
        self.negative
    }

    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.magnitude.is_zero()
    }

    #[must_use]
    pub fn bits(&self) -> u64 {
        self.magnitude.bits()
    }

    #[must_use]
    pub fn to_biguint(&self) -> Option<BigUint> {
        (!self.negative).then(|| self.magnitude.clone())
    }

    #[must_use]
    pub fn pow(&self, exponent: u32) -> Self {
        Self::new(
            self.negative && exponent % 2 == 1,
            self.magnitude.pow(exponent),
        )
    }

    pub fn from_str_radix(s: &str, radix: u32) -> Result<Self, ParseBigIntError> {
        let (negative, digits) = match s.strip_prefix('-') {
            Some(tail) if !tail.starts_with('+') => (true, tail),
            Some(_) => (true, s),
            None => (false, s),
        };
        Ok(Self::new(negative, BigUint::from_str_radix(digits, radix)?))
    }

    #[must_use]
    pub fn parse_bytes(buf: &[u8], radix: u32) -> Option<Self> {
        std::str::from_utf8(buf)
            .ok()
            .and_then(|s| Self::from_str_radix(s, radix).ok())
    }

    #[must_use]
    pub fn to_str_radix(&self, radix: u32) -> String {
        let digits = self.magnitude.to_str_radix(radix);
        if self.negative {
            format!("-{digits}")
        } else {
            digits
        }
    }
}

fn sum(a: &BigInt, negative: bool, b: &BigUint) -> BigInt {
    if a.negative == negative {
        return BigInt::new(negative, ops::add_ref(&a.magnitude, b));
    }
    match a.magnitude.cmp(b) {
        Ordering::Greater => BigInt::new(a.negative, ops::sub_ref(&a.magnitude, b)),
        Ordering::Less => BigInt::new(negative, ops::sub_ref(b, &a.magnitude)),
        Ordering::Equal => BigInt::ZERO,
    }
}

fn sum_assign(a: &mut BigInt, negative: bool, b: &BigUint) {
    if a.negative == negative {
        ops::add_assign_ref(&mut a.magnitude, b);
        return;
    }
    match a.magnitude.cmp(b) {
        Ordering::Greater => ops::sub_assign_ref(&mut a.magnitude, b),
        Ordering::Less => *a = BigInt::new(negative, ops::sub_ref(b, &a.magnitude)),
        Ordering::Equal => *a = BigInt::ZERO,
    }
}

fn product(a: &BigInt, b: &BigInt) -> BigInt {
    BigInt::new(
        a.negative != b.negative,
        ops::mul_ref(&a.magnitude, &b.magnitude),
    )
}

fn quotient(a: &BigInt, b: &BigInt) -> BigInt {
    BigInt::new(
        a.negative != b.negative,
        ops::div_ref(&a.magnitude, &b.magnitude),
    )
}

fn remainder(a: &BigInt, b: &BigInt) -> BigInt {
    BigInt::new(a.negative, ops::rem_ref(&a.magnitude, &b.magnitude))
}

impl Add<&BigInt> for &BigInt {
    type Output = BigInt;

    fn add(self, other: &BigInt) -> BigInt {
        sum(self, other.negative, &other.magnitude)
    }
}

impl Add<BigInt> for &BigInt {
    type Output = BigInt;

    fn add(self, mut other: BigInt) -> BigInt {
        sum_assign(&mut other, self.negative, &self.magnitude);
        other
    }
}

impl Add<&BigInt> for BigInt {
    type Output = BigInt;

    fn add(mut self, other: &BigInt) -> BigInt {
        sum_assign(&mut self, other.negative, &other.magnitude);
        self
    }
}

impl Add<BigInt> for BigInt {
    type Output = BigInt;

    fn add(mut self, other: BigInt) -> BigInt {
        sum_assign(&mut self, other.negative, &other.magnitude);
        self
    }
}

impl Sub<&BigInt> for &BigInt {
    type Output = BigInt;

    fn sub(self, other: &BigInt) -> BigInt {
        sum(self, !other.negative, &other.magnitude)
    }
}

impl Sub<BigInt> for &BigInt {
    type Output = BigInt;

    fn sub(self, other: BigInt) -> BigInt {
        sum(self, !other.negative, &other.magnitude)
    }
}

impl Sub<&BigInt> for BigInt {
    type Output = BigInt;

    fn sub(mut self, other: &BigInt) -> BigInt {
        sum_assign(&mut self, !other.negative, &other.magnitude);
        self
    }
}

impl Sub<BigInt> for BigInt {
    type Output = BigInt;

    fn sub(mut self, other: BigInt) -> BigInt {
        sum_assign(&mut self, !other.negative, &other.magnitude);
        self
    }
}

macro_rules! by_reference {
    ($imp:ident, $method:ident, $func:ident) => {
        impl $imp<&BigInt> for &BigInt {
            type Output = BigInt;

            fn $method(self, other: &BigInt) -> BigInt {
                $func(self, other)
            }
        }

        impl $imp<BigInt> for &BigInt {
            type Output = BigInt;

            fn $method(self, other: BigInt) -> BigInt {
                $func(self, &other)
            }
        }

        impl $imp<&BigInt> for BigInt {
            type Output = BigInt;

            fn $method(self, other: &BigInt) -> BigInt {
                $func(&self, other)
            }
        }

        impl $imp<BigInt> for BigInt {
            type Output = BigInt;

            fn $method(self, other: BigInt) -> BigInt {
                $func(&self, &other)
            }
        }
    };
}

by_reference!(Mul, mul, product);
by_reference!(Div, div, quotient);
by_reference!(Rem, rem, remainder);

impl AddAssign<&BigInt> for BigInt {
    fn add_assign(&mut self, other: &BigInt) {
        sum_assign(self, other.negative, &other.magnitude);
    }
}

impl AddAssign<BigInt> for BigInt {
    fn add_assign(&mut self, other: BigInt) {
        sum_assign(self, other.negative, &other.magnitude);
    }
}

impl SubAssign<&BigInt> for BigInt {
    fn sub_assign(&mut self, other: &BigInt) {
        sum_assign(self, !other.negative, &other.magnitude);
    }
}

impl SubAssign<BigInt> for BigInt {
    fn sub_assign(&mut self, other: BigInt) {
        sum_assign(self, !other.negative, &other.magnitude);
    }
}

macro_rules! assign_by_reference {
    ($imp:ident, $method:ident, $func:ident) => {
        impl $imp<&BigInt> for BigInt {
            fn $method(&mut self, other: &BigInt) {
                *self = $func(self, other);
            }
        }

        impl $imp<BigInt> for BigInt {
            fn $method(&mut self, other: BigInt) {
                *self = $func(self, &other);
            }
        }
    };
}

assign_by_reference!(MulAssign, mul_assign, product);
assign_by_reference!(DivAssign, div_assign, quotient);
assign_by_reference!(RemAssign, rem_assign, remainder);

impl Neg for BigInt {
    type Output = BigInt;

    fn neg(self) -> BigInt {
        BigInt::new(!self.negative, self.magnitude)
    }
}

impl Neg for &BigInt {
    type Output = BigInt;

    fn neg(self) -> BigInt {
        BigInt::new(!self.negative, self.magnitude.clone())
    }
}

macro_rules! primitive {
    ($($t:ty),*) => {$(
        impl Add<$t> for BigInt {
            type Output = BigInt;

            fn add(self, other: $t) -> BigInt {
                self + BigInt::from(other)
            }
        }

        impl Add<$t> for &BigInt {
            type Output = BigInt;

            fn add(self, other: $t) -> BigInt {
                self + BigInt::from(other)
            }
        }

        impl Sub<$t> for BigInt {
            type Output = BigInt;

            fn sub(self, other: $t) -> BigInt {
                self - BigInt::from(other)
            }
        }

        impl Sub<$t> for &BigInt {
            type Output = BigInt;

            fn sub(self, other: $t) -> BigInt {
                self - BigInt::from(other)
            }
        }

        impl Mul<$t> for BigInt {
            type Output = BigInt;

            fn mul(self, other: $t) -> BigInt {
                product(&self, &BigInt::from(other))
            }
        }

        impl Mul<$t> for &BigInt {
            type Output = BigInt;

            fn mul(self, other: $t) -> BigInt {
                product(self, &BigInt::from(other))
            }
        }

        impl Div<$t> for BigInt {
            type Output = BigInt;

            fn div(self, other: $t) -> BigInt {
                quotient(&self, &BigInt::from(other))
            }
        }

        impl Div<$t> for &BigInt {
            type Output = BigInt;

            fn div(self, other: $t) -> BigInt {
                quotient(self, &BigInt::from(other))
            }
        }

        impl Rem<$t> for BigInt {
            type Output = BigInt;

            fn rem(self, other: $t) -> BigInt {
                remainder(&self, &BigInt::from(other))
            }
        }

        impl Rem<$t> for &BigInt {
            type Output = BigInt;

            fn rem(self, other: $t) -> BigInt {
                remainder(self, &BigInt::from(other))
            }
        }

        impl AddAssign<$t> for BigInt {
            fn add_assign(&mut self, other: $t) {
                *self += BigInt::from(other);
            }
        }

        impl SubAssign<$t> for BigInt {
            fn sub_assign(&mut self, other: $t) {
                *self -= BigInt::from(other);
            }
        }

        impl MulAssign<$t> for BigInt {
            fn mul_assign(&mut self, other: $t) {
                *self = product(self, &BigInt::from(other));
            }
        }

        impl DivAssign<$t> for BigInt {
            fn div_assign(&mut self, other: $t) {
                *self = quotient(self, &BigInt::from(other));
            }
        }

        impl RemAssign<$t> for BigInt {
            fn rem_assign(&mut self, other: $t) {
                *self = remainder(self, &BigInt::from(other));
            }
        }
    )*};
}

primitive!(
    i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize
);

fn shift_right(value: &BigInt, bits: u64) -> BigInt {
    let shifted = ops::shr_ref(&value.magnitude, bits);
    if value.negative
        && value
            .magnitude
            .trailing_zeros()
            .is_some_and(|zeros| zeros < bits)
    {
        BigInt::new(true, shifted + 1u8)
    } else {
        BigInt::new(value.negative, shifted)
    }
}

macro_rules! shifts {
    ($($t:ty),*) => {$(
        impl Shl<$t> for BigInt {
            type Output = BigInt;

            fn shl(self, bits: $t) -> BigInt {
                BigInt::new(self.negative, ops::shl_ref(&self.magnitude, bits.amount()))
            }
        }

        impl Shl<$t> for &BigInt {
            type Output = BigInt;

            fn shl(self, bits: $t) -> BigInt {
                BigInt::new(self.negative, ops::shl_ref(&self.magnitude, bits.amount()))
            }
        }

        impl Shr<$t> for BigInt {
            type Output = BigInt;

            fn shr(self, bits: $t) -> BigInt {
                shift_right(&self, bits.amount())
            }
        }

        impl Shr<$t> for &BigInt {
            type Output = BigInt;

            fn shr(self, bits: $t) -> BigInt {
                shift_right(self, bits.amount())
            }
        }

        impl ShlAssign<$t> for BigInt {
            fn shl_assign(&mut self, bits: $t) {
                *self = BigInt::new(self.negative, ops::shl_ref(&self.magnitude, bits.amount()));
            }
        }

        impl ShrAssign<$t> for BigInt {
            fn shr_assign(&mut self, bits: $t) {
                *self = shift_right(self, bits.amount());
            }
        }
    )*};
}

shifts!(u8, u16, u32, u64, usize, i32);

impl PartialOrd for BigInt {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for BigInt {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self.negative, other.negative) {
            (false, false) => self.magnitude.cmp(&other.magnitude),
            (true, true) => other.magnitude.cmp(&self.magnitude),
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
        }
    }
}

macro_rules! from_signed {
    ($($t:ty),*) => {$(
        impl From<$t> for BigInt {
            fn from(value: $t) -> Self {
                Self::new(value < 0, BigUint::from(value.unsigned_abs()))
            }
        }
    )*};
}

from_signed!(i8, i16, i32, i64, i128, isize);

macro_rules! from_unsigned {
    ($($t:ty),*) => {$(
        impl From<$t> for BigInt {
            fn from(value: $t) -> Self {
                Self {
                    negative: false,
                    magnitude: BigUint::from(value),
                }
            }
        }
    )*};
}

from_unsigned!(u8, u16, u32, u64, u128, usize);

impl From<BigUint> for BigInt {
    fn from(magnitude: BigUint) -> Self {
        Self {
            negative: false,
            magnitude,
        }
    }
}

fn negative_i128(magnitude: &BigUint) -> Result<i128, TryFromBigIntError> {
    u128::try_from(magnitude)
        .ok()
        .and_then(|m| 0i128.checked_sub_unsigned(m))
        .ok_or(TryFromBigIntError)
}

impl TryFrom<&BigInt> for i128 {
    type Error = TryFromBigIntError;

    fn try_from(value: &BigInt) -> Result<Self, TryFromBigIntError> {
        if value.negative {
            negative_i128(&value.magnitude)
        } else {
            Self::try_from(&value.magnitude)
        }
    }
}

macro_rules! try_into_signed {
    ($($t:ty),*) => {$(
        impl TryFrom<&BigInt> for $t {
            type Error = TryFromBigIntError;

            fn try_from(value: &BigInt) -> Result<Self, TryFromBigIntError> {
                if value.negative {
                    negative_i128(&value.magnitude)
                        .and_then(|v| <$t>::try_from(v).map_err(|_| TryFromBigIntError))
                } else {
                    <$t>::try_from(&value.magnitude)
                }
            }
        }
    )*};
}

try_into_signed!(i8, i16, i32, i64, isize);

macro_rules! try_into_unsigned {
    ($($t:ty),*) => {$(
        impl TryFrom<&BigInt> for $t {
            type Error = TryFromBigIntError;

            fn try_from(value: &BigInt) -> Result<Self, TryFromBigIntError> {
                if value.negative {
                    Err(TryFromBigIntError)
                } else {
                    <$t>::try_from(&value.magnitude)
                }
            }
        }
    )*};
}

try_into_unsigned!(u8, u16, u32, u64, u128, usize);

macro_rules! try_from_owned {
    ($($t:ty),*) => {$(
        impl TryFrom<BigInt> for $t {
            type Error = TryFromBigIntError;

            fn try_from(value: BigInt) -> Result<Self, TryFromBigIntError> {
                <$t>::try_from(&value)
            }
        }
    )*};
}

try_from_owned!(
    i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize
);

impl TryFrom<&BigInt> for BigUint {
    type Error = TryFromBigIntError;

    fn try_from(value: &BigInt) -> Result<Self, TryFromBigIntError> {
        value.to_biguint().ok_or(TryFromBigIntError)
    }
}

impl TryFrom<BigInt> for BigUint {
    type Error = TryFromBigIntError;

    fn try_from(value: BigInt) -> Result<Self, TryFromBigIntError> {
        if value.negative {
            Err(TryFromBigIntError)
        } else {
            Ok(value.magnitude)
        }
    }
}

impl FromStr for BigInt {
    type Err = ParseBigIntError;

    fn from_str(s: &str) -> Result<Self, ParseBigIntError> {
        Self::from_str_radix(s, 10)
    }
}

impl fmt::Display for BigInt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad_integral(!self.negative, "", &self.magnitude.to_str_radix(10))
    }
}

impl fmt::Debug for BigInt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl fmt::LowerHex for BigInt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad_integral(!self.negative, "0x", &self.magnitude.to_str_radix(16))
    }
}

impl fmt::UpperHex for BigInt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad_integral(
            !self.negative,
            "0x",
            &self.magnitude.to_str_radix(16).to_ascii_uppercase(),
        )
    }
}

impl Sum for BigInt {
    fn sum<I: Iterator<Item = BigInt>>(iter: I) -> Self {
        iter.fold(BigInt::ZERO, |mut acc, x| {
            acc += x;
            acc
        })
    }
}

impl<'a> Sum<&'a BigInt> for BigInt {
    fn sum<I: Iterator<Item = &'a BigInt>>(iter: I) -> Self {
        iter.fold(BigInt::ZERO, |mut acc, x| {
            acc += x;
            acc
        })
    }
}

impl Product for BigInt {
    fn product<I: Iterator<Item = BigInt>>(iter: I) -> Self {
        iter.fold(BigInt::ONE, |acc, x| product(&acc, &x))
    }
}

impl<'a> Product<&'a BigInt> for BigInt {
    fn product<I: Iterator<Item = &'a BigInt>>(iter: I) -> Self {
        iter.fold(BigInt::ONE, |acc, x| product(&acc, x))
    }
}
