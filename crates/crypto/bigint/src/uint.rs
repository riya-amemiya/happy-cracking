use std::cmp::Ordering;
use std::error::Error;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::Deref;

use crate::int::BigInt;
use crate::limbs;

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Repr {
    Small([u64; 2]),
    Large(Vec<u64>),
}

impl Hash for Repr {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self {
            Self::Small(pair) => state.write_u128(join(*pair)),
            Self::Large(limbs) => limbs.hash(state),
        }
    }
}

#[inline]
const fn join(pair: [u64; 2]) -> u128 {
    pair[0] as u128 | (pair[1] as u128) << 64
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct BigUint {
    pub(crate) repr: Repr,
}

pub(crate) enum Limbs<'a> {
    Inline([u64; 2], usize),
    Heap(&'a [u64]),
}

impl Deref for Limbs<'_> {
    type Target = [u64];

    fn deref(&self) -> &[u64] {
        match self {
            Self::Inline(limbs, len) => &limbs[..*len],
            Self::Heap(limbs) => limbs,
        }
    }
}

impl Default for BigUint {
    fn default() -> Self {
        Self::ZERO
    }
}

impl BigUint {
    pub const ZERO: Self = Self {
        repr: Repr::Small([0, 0]),
    };
    pub const ONE: Self = Self {
        repr: Repr::Small([1, 0]),
    };

    #[inline]
    pub(crate) const fn small(value: u128) -> Self {
        Self {
            repr: Repr::Small([value as u64, (value >> 64) as u64]),
        }
    }

    pub(crate) fn from_vec(mut limbs: Vec<u64>) -> Self {
        limbs::trim(&mut limbs);
        match *limbs.as_slice() {
            [] => Self::ZERO,
            [low] => Self {
                repr: Repr::Small([low, 0]),
            },
            [low, high] => Self {
                repr: Repr::Small([low, high]),
            },
            _ => Self {
                repr: Repr::Large(limbs),
            },
        }
    }

    pub(crate) fn from_slice(limbs: &[u64]) -> Self {
        let limbs = limbs::trimmed(limbs);
        if limbs.len() <= 2 {
            Self::from_vec(limbs.to_vec())
        } else {
            Self {
                repr: Repr::Large(limbs.to_vec()),
            }
        }
    }

    #[inline]
    pub(crate) fn limbs(&self) -> Limbs<'_> {
        match &self.repr {
            Repr::Small(pair) => {
                let len = if pair[1] == 0 {
                    usize::from(pair[0] != 0)
                } else {
                    2
                };
                Limbs::Inline(*pair, len)
            }
            Repr::Large(limbs) => Limbs::Heap(limbs),
        }
    }

    pub(crate) fn into_vec(self) -> Vec<u64> {
        match self.repr {
            Repr::Small(_) => self.limbs().to_vec(),
            Repr::Large(limbs) => limbs,
        }
    }

    pub(crate) fn normalize(&mut self) {
        if let Repr::Large(limbs) = &mut self.repr {
            limbs::trim(limbs);
            if limbs.len() <= 2 {
                *self = Self::from_vec(std::mem::take(limbs));
            }
        }
    }

    #[inline]
    pub(crate) fn as_small(&self) -> Option<u128> {
        match self.repr {
            Repr::Small(pair) => Some(join(pair)),
            Repr::Large(_) => None,
        }
    }

    #[inline]
    pub(crate) fn len(&self) -> usize {
        match &self.repr {
            Repr::Small(pair) => (128 - join(*pair).leading_zeros() as usize).div_ceil(64),
            Repr::Large(limbs) => limbs.len(),
        }
    }

    #[must_use]
    pub fn is_zero(&self) -> bool {
        matches!(self.repr, Repr::Small([0, 0]))
    }

    #[must_use]
    pub fn bits(&self) -> u64 {
        match &self.repr {
            Repr::Small(pair) => u64::from(128 - join(*pair).leading_zeros()),
            Repr::Large(limbs) => {
                let top = limbs[limbs.len() - 1];
                limbs.len() as u64 * 64 - u64::from(top.leading_zeros())
            }
        }
    }

    #[must_use]
    pub fn bit(&self, bit: u64) -> bool {
        match &self.repr {
            Repr::Small(pair) => bit < 128 && (join(*pair) >> bit) & 1 == 1,
            Repr::Large(limbs) => usize::try_from(bit / 64)
                .ok()
                .and_then(|index| limbs.get(index))
                .is_some_and(|limb| (limb >> (bit % 64)) & 1 == 1),
        }
    }

    #[must_use]
    pub fn trailing_zeros(&self) -> Option<u64> {
        match &self.repr {
            Repr::Small([0, 0]) => None,
            Repr::Small(pair) => Some(u64::from(join(*pair).trailing_zeros())),
            Repr::Large(limbs) => limbs
                .iter()
                .position(|&limb| limb != 0)
                .map(|i| i as u64 * 64 + u64::from(limbs[i].trailing_zeros())),
        }
    }

    #[must_use]
    pub fn from_bytes_le(bytes: &[u8]) -> Self {
        let limbs = bytes
            .chunks(8)
            .map(|chunk| {
                chunk
                    .iter()
                    .rev()
                    .fold(0u64, |acc, &b| (acc << 8) | u64::from(b))
            })
            .collect();
        Self::from_vec(limbs)
    }

    #[must_use]
    pub fn from_bytes_be(bytes: &[u8]) -> Self {
        let limbs = bytes
            .rchunks(8)
            .map(|chunk| chunk.iter().fold(0u64, |acc, &b| (acc << 8) | u64::from(b)))
            .collect();
        Self::from_vec(limbs)
    }

    #[must_use]
    pub fn to_bytes_le(&self) -> Vec<u8> {
        let mut bytes: Vec<u8> = self.limbs().iter().flat_map(|l| l.to_le_bytes()).collect();
        while bytes.len() > 1 && bytes.last() == Some(&0) {
            bytes.pop();
        }
        if bytes.is_empty() {
            bytes.push(0);
        }
        bytes
    }

    #[must_use]
    pub fn to_bytes_be(&self) -> Vec<u8> {
        let mut bytes = self.to_bytes_le();
        bytes.reverse();
        bytes
    }

    #[must_use]
    pub fn to_bigint(&self) -> BigInt {
        BigInt::from(self.clone())
    }
}

impl PartialOrd for BigUint {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for BigUint {
    fn cmp(&self, other: &Self) -> Ordering {
        match (&self.repr, &other.repr) {
            (Repr::Small(a), Repr::Small(b)) => join(*a).cmp(&join(*b)),
            (Repr::Small(_), Repr::Large(_)) => Ordering::Less,
            (Repr::Large(_), Repr::Small(_)) => Ordering::Greater,
            (Repr::Large(a), Repr::Large(b)) => limbs::cmp(a, b),
        }
    }
}

macro_rules! from_unsigned {
    ($($t:ty),*) => {$(
        impl From<$t> for BigUint {
            #[inline]
            fn from(value: $t) -> Self {
                Self::small(u128::from(value))
            }
        }
    )*};
}

from_unsigned!(u8, u16, u32, u64);

impl From<u128> for BigUint {
    #[inline]
    fn from(value: u128) -> Self {
        Self::small(value)
    }
}

impl From<usize> for BigUint {
    #[inline]
    fn from(value: usize) -> Self {
        Self::small(value as u128)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TryFromBigIntError;

impl fmt::Display for TryFromBigIntError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("out of range conversion regarding big integer attempted")
    }
}

impl Error for TryFromBigIntError {}

macro_rules! try_into_primitive {
    ($($t:ty),*) => {$(
        impl TryFrom<&BigUint> for $t {
            type Error = TryFromBigIntError;

            fn try_from(value: &BigUint) -> Result<Self, TryFromBigIntError> {
                value
                    .as_small()
                    .and_then(|v| <$t>::try_from(v).ok())
                    .ok_or(TryFromBigIntError)
            }
        }

        impl TryFrom<BigUint> for $t {
            type Error = TryFromBigIntError;

            fn try_from(value: BigUint) -> Result<Self, TryFromBigIntError> {
                <$t>::try_from(&value)
            }
        }
    )*};
}

try_into_primitive!(u8, u16, u32, u64, usize, i8, i16, i32, i64, i128, isize);

impl TryFrom<&BigUint> for u128 {
    type Error = TryFromBigIntError;

    fn try_from(value: &BigUint) -> Result<Self, TryFromBigIntError> {
        value.as_small().ok_or(TryFromBigIntError)
    }
}

impl TryFrom<BigUint> for u128 {
    type Error = TryFromBigIntError;

    fn try_from(value: BigUint) -> Result<Self, TryFromBigIntError> {
        value.as_small().ok_or(TryFromBigIntError)
    }
}
