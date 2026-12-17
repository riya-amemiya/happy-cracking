use std::cmp::Ordering;

use crate::limbs::{self, Reciprocal};
use crate::ops;
use crate::uint::BigUint;

trait Field {
    type Value: Clone;

    fn square(&mut self, value: &mut Self::Value);

    fn multiply(&mut self, value: &mut Self::Value, other: &Self::Value);
}

fn window_bits(bits: u64) -> u64 {
    match bits {
        672.. => 6,
        240..=671 => 5,
        80..=239 => 4,
        24..=79 => 3,
        _ => 1,
    }
}

fn bit(exponent: &[u64], index: u64) -> bool {
    (exponent[(index / 64) as usize] >> (index % 64)) & 1 == 1
}

fn window_at(exponent: &[u64], top: u64, window: u64) -> (usize, u64) {
    let mut low = top.saturating_sub(window - 1);
    while !bit(exponent, low) {
        low += 1;
    }
    let value = (low..=top)
        .rev()
        .fold(0usize, |acc, i| (acc << 1) | usize::from(bit(exponent, i)));
    (value, low)
}

fn power<F: Field>(field: &mut F, base: F::Value, exponent: &[u64], bits: u64) -> F::Value {
    let window = window_bits(bits);
    let mut table = Vec::with_capacity(1 << (window - 1));
    table.push(base);
    if window > 1 {
        let mut square = table[0].clone();
        field.square(&mut square);
        for i in 1..1usize << (window - 1) {
            let mut next = table[i - 1].clone();
            field.multiply(&mut next, &square);
            table.push(next);
        }
    }
    let (value, low) = window_at(exponent, bits - 1, window);
    let mut acc = table[value >> 1].clone();
    let mut remaining = low;
    while remaining > 0 {
        let top = remaining - 1;
        if !bit(exponent, top) {
            field.square(&mut acc);
            remaining = top;
            continue;
        }
        let (value, low) = window_at(exponent, top, window);
        for _ in low..=top {
            field.square(&mut acc);
        }
        field.multiply(&mut acc, &table[value >> 1]);
        remaining = low;
    }
    acc
}

struct Montgomery {
    modulus: Vec<u64>,
    inverse: u64,
    wide: Vec<u64>,
}

impl Montgomery {
    fn new(modulus: Vec<u64>) -> Self {
        let low = modulus[0];
        let mut inverse = low;
        for _ in 0..5 {
            inverse = inverse.wrapping_mul(2u64.wrapping_sub(low.wrapping_mul(inverse)));
        }
        let wide = vec![0; 2 * modulus.len() + 1];
        Self {
            modulus,
            inverse: inverse.wrapping_neg(),
            wide,
        }
    }

    fn reduce(&mut self, out: &mut [u64]) {
        let n = self.modulus.len();
        let mut overflow = false;
        for i in 0..n {
            let q = self.wide[i].wrapping_mul(self.inverse);
            let carry = limbs::mac_row(&mut self.wide[i..i + n], &self.modulus, q);
            let (sum, first) = self.wide[i + n].overflowing_add(carry);
            let (sum, second) = sum.overflowing_add(u64::from(overflow));
            self.wide[i + n] = sum;
            overflow = first | second;
        }
        self.wide[2 * n] = u64::from(overflow);
        let high = &mut self.wide[n..];
        if high[n] != 0 || limbs::cmp(&high[..n], &self.modulus) != Ordering::Less {
            limbs::sub_into(high, &self.modulus);
        }
        out.copy_from_slice(&high[..n]);
    }
}

impl Field for Montgomery {
    type Value = Vec<u64>;

    fn square(&mut self, value: &mut Vec<u64>) {
        let n = self.modulus.len();
        limbs::square_to(&mut self.wide[..2 * n], value);
        self.wide[2 * n] = 0;
        self.reduce(value);
    }

    fn multiply(&mut self, value: &mut Vec<u64>, other: &Vec<u64>) {
        let n = self.modulus.len();
        limbs::mul_to(&mut self.wide[..2 * n], value, other);
        self.wide[2 * n] = 0;
        self.reduce(value);
    }
}

struct Plain<'a> {
    modulus: &'a BigUint,
    reciprocal: Option<Reciprocal>,
}

impl Plain<'_> {
    fn reduce(&self, value: &BigUint) -> BigUint {
        match self.reciprocal {
            Some(reciprocal) => BigUint::from(reciprocal.rem(&value.limbs())),
            None => ops::rem_ref(value, self.modulus),
        }
    }
}

impl Field for Plain<'_> {
    type Value = BigUint;

    fn square(&mut self, value: &mut BigUint) {
        *value = self.reduce(&ops::mul_ref(value, value));
    }

    fn multiply(&mut self, value: &mut BigUint, other: &BigUint) {
        *value = self.reduce(&ops::mul_ref(value, other));
    }
}

fn padded(value: &BigUint, len: usize) -> Vec<u64> {
    let mut limbs = value.limbs().to_vec();
    limbs.resize(len, 0);
    limbs
}

fn montgomery(base: &BigUint, exponent: &[u64], bits: u64, modulus: &BigUint) -> BigUint {
    let n = modulus.len();
    let square = ops::rem_ref(&ops::shl_ref(&BigUint::ONE, 128 * n as u64), modulus);
    let mut field = Montgomery::new(modulus.limbs().to_vec());
    let mut start = padded(&square, n);
    field.multiply(&mut start, &padded(base, n));
    let mut result = power(&mut field, start, exponent, bits);
    field.wide[..n].copy_from_slice(&result);
    field.wide[n..].fill(0);
    field.reduce(&mut result);
    BigUint::from_vec(result)
}

impl BigUint {
    #[must_use]
    pub fn modpow(&self, exponent: &Self, modulus: &Self) -> Self {
        assert!(
            !modulus.is_zero(),
            "attempt to calculate with zero modulus!"
        );
        if *modulus == Self::ONE {
            return Self::ZERO;
        }
        if exponent.is_zero() {
            return Self::ONE;
        }
        let base = if self < modulus {
            self.clone()
        } else {
            ops::rem_ref(self, modulus)
        };
        if base.is_zero() || base == Self::ONE {
            return base;
        }
        let bits = exponent.bits();
        let exponent = exponent.limbs();
        if modulus.bit(0) {
            return montgomery(&base, &exponent, bits, modulus);
        }
        let mut field = Plain {
            modulus,
            reciprocal: match *modulus.limbs() {
                [single] => Some(Reciprocal::new(single)),
                _ => None,
            },
        };
        power(&mut field, base, &exponent, bits)
    }
}
