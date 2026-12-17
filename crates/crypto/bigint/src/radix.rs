use std::error::Error;
use std::fmt;
use std::str::FromStr;

use crate::limbs::{self, Reciprocal};
use crate::ops;
use crate::uint::BigUint;

const DIRECT_LIMBS: usize = 16;
const HORNER_CHUNKS: usize = 600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Empty,
    InvalidDigit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseBigIntError {
    kind: Kind,
}

impl ParseBigIntError {
    const fn empty() -> Self {
        Self { kind: Kind::Empty }
    }

    const fn invalid() -> Self {
        Self {
            kind: Kind::InvalidDigit,
        }
    }
}

impl fmt::Display for ParseBigIntError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.kind {
            Kind::Empty => "cannot parse integer from empty string",
            Kind::InvalidDigit => "invalid digit found in string",
        })
    }
}

impl Error for ParseBigIntError {}

type Emit = fn(u64, usize, u64, &mut Vec<u8>);
type Top = fn(u64, u64, &mut Vec<u8>);

const fn width(radix: u64) -> (u64, usize) {
    let mut base = radix;
    let mut digits = 1;
    while let Some(next) = base.checked_mul(radix) {
        base = next;
        digits += 1;
    }
    (base, digits)
}

fn spill<const RADIX: u64>(mut value: u64, digits: &mut [u8]) {
    let mut pairs = digits.chunks_exact_mut(2);
    for pair in &mut pairs {
        let both = value % (RADIX * RADIX);
        value /= RADIX * RADIX;
        pair[0] = (both % RADIX) as u8;
        pair[1] = (both / RADIX) as u8;
    }
    if let [last] = pairs.into_remainder() {
        *last = value as u8;
    }
}

fn emit_fixed<const RADIX: u64>(value: u64, _: usize, _: u64, out: &mut Vec<u8>) {
    let count = const { width(RADIX).1 };
    let half = const { width(RADIX).1 / 2 };
    let split = const { RADIX.pow((width(RADIX).1 / 2) as u32) };
    let mut digits = [0u8; 64];
    let (low, high) = digits[..count].split_at_mut(half);
    spill::<RADIX>(value % split, low);
    spill::<RADIX>(value / split, high);
    out.extend_from_slice(&digits[..count]);
}

fn emit_any(mut value: u64, count: usize, radix: u64, out: &mut Vec<u8>) {
    for _ in 0..count {
        out.push((value % radix) as u8);
        value /= radix;
    }
}

fn top_fixed<const RADIX: u64>(mut value: u64, _: u64, out: &mut Vec<u8>) {
    while value != 0 {
        out.push((value % RADIX) as u8);
        value /= RADIX;
    }
}

fn top_any(mut value: u64, radix: u64, out: &mut Vec<u8>) {
    while value != 0 {
        out.push((value % radix) as u8);
        value /= radix;
    }
}

struct Conversion {
    radix: u64,
    base: u64,
    digits: usize,
    reciprocal: Reciprocal,
    emit: Emit,
    top: Top,
}

impl Conversion {
    const fn of(radix: u64) -> Self {
        match radix {
            10 => const { Self::new(10) },
            58 => const { Self::new(58) },
            62 => const { Self::new(62) },
            _ => Self::new(radix),
        }
    }

    const fn new(radix: u64) -> Self {
        let (base, digits) = width(radix);
        let (emit, top): (Emit, Top) = match radix {
            10 => (emit_fixed::<10>, top_fixed::<10>),
            36 => (emit_fixed::<36>, top_fixed::<36>),
            58 => (emit_fixed::<58>, top_fixed::<58>),
            62 => (emit_fixed::<62>, top_fixed::<62>),
            _ => (emit_any, top_any),
        };
        Self {
            radix,
            base,
            digits,
            reciprocal: Reciprocal::new(base),
            emit,
            top,
        }
    }

    fn direct(&self, x: &BigUint, out: &mut Vec<u8>, width: usize) {
        let start = out.len();
        let source = x.limbs();
        let mut len = source.len();
        let mut rest = [0u64; DIRECT_LIMBS];
        rest[..len].copy_from_slice(&source);
        while len > 1 {
            let chunk = self.reciprocal.div_rem_in_place(&mut rest[..len]);
            len = limbs::trimmed(&rest[..len]).len();
            (self.emit)(chunk, self.digits, self.radix, out);
        }
        if len == 1 {
            (self.top)(rest[0], self.radix, out);
        }
        if width > 0 {
            debug_assert!(out.len() - start <= width);
            out.resize(start + width, 0);
        }
    }

    fn split(&self, x: &BigUint, powers: &[BigUint], out: &mut Vec<u8>, width: usize) {
        if x.len() <= DIRECT_LIMBS {
            self.direct(x, out, width);
            return;
        }
        let index = powers
            .iter()
            .rposition(|power| power.len() * 2 <= x.len() + 1)
            .unwrap_or(0);
        let (high, low) = ops::div_rem_ref(x, &powers[index]);
        let digits = self.digits << index;
        self.split(&low, powers, out, digits);
        self.split(&high, powers, out, width.saturating_sub(digits));
    }

    fn to_digits_le(&self, x: &BigUint) -> Vec<u8> {
        let base_bits = 63 - self.base.leading_zeros() as usize;
        let mut out = Vec::with_capacity(((x.len() * 64).div_ceil(base_bits) + 1) * self.digits);
        if x.len() <= DIRECT_LIMBS {
            self.direct(x, &mut out, 0);
        } else {
            let mut powers = vec![BigUint::from(self.base)];
            while let Some(last) = powers.last()
                && last.len() * 2 <= x.len()
            {
                let next = ops::mul_ref(last, last);
                powers.push(next);
            }
            self.split(x, &powers, &mut out, 0);
        }
        while out.len() > 1 && out.last() == Some(&0) {
            out.pop();
        }
        out
    }

    fn chunk_value(&self, digits: &[u8]) -> u64 {
        digits
            .iter()
            .fold(0u64, |acc, &d| acc * self.radix + u64::from(d))
    }

    fn parse_digits_be(&self, digits: &[u8]) -> BigUint {
        let (head, tail) = digits.split_at(digits.len() % self.digits);
        let mut chunks = Vec::with_capacity(digits.len() / self.digits + 1);
        if !head.is_empty() {
            chunks.push(self.chunk_value(head));
        }
        chunks.extend(tail.chunks_exact(self.digits).map(|c| self.chunk_value(c)));
        let mut powers = vec![BigUint::from(self.base)];
        if chunks.len() > HORNER_CHUNKS {
            let top = (chunks.len() - 1).ilog2() as usize;
            while powers.len() <= top {
                let last = &powers[powers.len() - 1];
                let next = ops::mul_ref(last, last);
                powers.push(next);
            }
        }
        self.combine(&chunks, &powers)
    }

    fn combine(&self, chunks: &[u64], powers: &[BigUint]) -> BigUint {
        if chunks.len() <= HORNER_CHUNKS {
            let mut acc: Vec<u64> = Vec::with_capacity(chunks.len());
            for &chunk in chunks {
                let mut carry = chunk;
                for x in &mut acc {
                    let t = u128::from(*x) * u128::from(self.base) + u128::from(carry);
                    *x = t as u64;
                    carry = (t >> 64) as u64;
                }
                if carry != 0 {
                    acc.push(carry);
                }
            }
            return BigUint::from_vec(acc);
        }
        let level = (chunks.len() - 1).ilog2() as usize;
        let split = chunks.len() - (1 << level);
        let high = self.combine(&chunks[..split], powers);
        let low = self.combine(&chunks[split..], powers);
        let mut value = ops::mul_ref(&high, &powers[level]);
        ops::add_assign_ref(&mut value, &low);
        value
    }
}

fn to_bitwise_le(x: &BigUint, bits: u32) -> Vec<u8> {
    let limbs = x.limbs();
    let width = u64::from(bits);
    let count = x.bits().div_ceil(width);
    let mask = (1u64 << bits) - 1;
    (0..count)
        .map(|i| {
            let position = i * width;
            let index = (position / 64) as usize;
            let shift = position % 64;
            let mut value = limbs[index] >> shift;
            if shift + width > 64 && index + 1 < limbs.len() {
                value |= limbs[index + 1] << (64 - shift);
            }
            (value & mask) as u8
        })
        .collect()
}

fn from_bitwise_le<I>(digits: I, bits: u32) -> BigUint
where
    I: ExactSizeIterator<Item = u8>,
{
    let width = bits as usize;
    let mut limbs = vec![0u64; (digits.len() * width).div_ceil(64)];
    for (i, digit) in digits.enumerate() {
        let position = i * width;
        let index = position / 64;
        let shift = position % 64;
        limbs[index] |= u64::from(digit) << shift;
        if shift + width > 64 {
            limbs[index + 1] |= u64::from(digit) >> (64 - shift);
        }
    }
    BigUint::from_vec(limbs)
}

fn to_radix_le(x: &BigUint, radix: u32) -> Vec<u8> {
    if x.is_zero() {
        return vec![0];
    }
    if radix.is_power_of_two() {
        return to_bitwise_le(x, radix.trailing_zeros());
    }
    Conversion::of(u64::from(radix)).to_digits_le(x)
}

fn from_digit_values_be(digits: &[u8], radix: u32) -> BigUint {
    if radix.is_power_of_two() {
        return from_bitwise_le(digits.iter().rev().copied(), radix.trailing_zeros());
    }
    Conversion::of(u64::from(radix)).parse_digits_be(digits)
}

impl BigUint {
    pub fn from_str_radix(s: &str, radix: u32) -> Result<Self, ParseBigIntError> {
        assert!((2..=36).contains(&radix), "The radix must be within 2...36");
        let s = match s.strip_prefix('+') {
            Some(tail) if !tail.starts_with('+') => tail,
            _ => s,
        };
        if s.is_empty() {
            return Err(ParseBigIntError::empty());
        }
        if s.starts_with('_') {
            return Err(ParseBigIntError::invalid());
        }
        let mut values = Vec::with_capacity(s.len());
        for b in s.bytes() {
            let digit = match b {
                b'0'..=b'9' => b - b'0',
                b'a'..=b'z' => b - b'a' + 10,
                b'A'..=b'Z' => b - b'A' + 10,
                b'_' => continue,
                _ => u8::MAX,
            };
            if u32::from(digit) >= radix {
                return Err(ParseBigIntError::invalid());
            }
            values.push(digit);
        }
        Ok(from_digit_values_be(&values, radix))
    }

    #[must_use]
    pub fn parse_bytes(buf: &[u8], radix: u32) -> Option<Self> {
        std::str::from_utf8(buf)
            .ok()
            .and_then(|s| Self::from_str_radix(s, radix).ok())
    }

    #[must_use]
    pub fn from_radix_be(buf: &[u8], radix: u32) -> Option<Self> {
        assert!(
            (2..=256).contains(&radix),
            "The radix must be within 2...256"
        );
        if radix != 256 && buf.iter().any(|&b| u32::from(b) >= radix) {
            return None;
        }
        Some(from_digit_values_be(buf, radix))
    }

    #[must_use]
    pub fn from_radix_le(buf: &[u8], radix: u32) -> Option<Self> {
        let mut be = buf.to_vec();
        be.reverse();
        Self::from_radix_be(&be, radix)
    }

    #[must_use]
    pub fn to_radix_le(&self, radix: u32) -> Vec<u8> {
        if self.is_zero() {
            return vec![0];
        }
        assert!(
            (2..=256).contains(&radix),
            "The radix must be within 2...256"
        );
        to_radix_le(self, radix)
    }

    #[must_use]
    pub fn to_radix_be(&self, radix: u32) -> Vec<u8> {
        let mut digits = self.to_radix_le(radix);
        digits.reverse();
        digits
    }

    #[must_use]
    pub fn to_str_radix(&self, radix: u32) -> String {
        assert!((2..=36).contains(&radix), "The radix must be within 2...36");
        let mut text = to_radix_le(self, radix);
        text.reverse();
        for d in &mut text {
            *d = if *d < 10 { b'0' + *d } else { b'a' + *d - 10 };
        }
        String::from_utf8(text).expect("radix digits are ASCII")
    }
}

impl FromStr for BigUint {
    type Err = ParseBigIntError;

    fn from_str(s: &str) -> Result<Self, ParseBigIntError> {
        Self::from_str_radix(s, 10)
    }
}

impl fmt::Display for BigUint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad_integral(true, "", &self.to_str_radix(10))
    }
}

impl fmt::Debug for BigUint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl fmt::LowerHex for BigUint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad_integral(true, "0x", &self.to_str_radix(16))
    }
}

impl fmt::UpperHex for BigUint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad_integral(true, "0x", &self.to_str_radix(16).to_ascii_uppercase())
    }
}

impl fmt::Octal for BigUint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad_integral(true, "0o", &self.to_str_radix(8))
    }
}

impl fmt::Binary for BigUint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad_integral(true, "0b", &self.to_str_radix(2))
    }
}
