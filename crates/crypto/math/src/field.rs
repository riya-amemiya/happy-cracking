use std::cmp::Ordering;

use hc_bigint::{BigInt, BigUint};

use crate::euclid::extended_gcd;

pub(crate) struct Field {
    modulus: Vec<u64>,
    whole: BigUint,
    inverse: u64,
    one: Vec<u64>,
    square: Vec<u64>,
}

pub(crate) fn limbs(value: &BigUint, count: usize) -> Vec<u64> {
    let mut words: Vec<u64> = value
        .to_bytes_le()
        .chunks(8)
        .map(|chunk| {
            chunk
                .iter()
                .rev()
                .fold(0, |word, &byte| word << 8 | u64::from(byte))
        })
        .collect();
    words.resize(count, 0);
    words
}

pub(crate) fn value(limbs: &[u64]) -> BigUint {
    BigUint::from_bytes_le(
        &limbs
            .iter()
            .flat_map(|limb| limb.to_le_bytes())
            .collect::<Vec<_>>(),
    )
}

pub(crate) fn zero(limbs: &[u64]) -> bool {
    limbs.iter().all(|&limb| limb == 0)
}

impl Field {
    pub(crate) fn new(modulus: &BigUint) -> Option<Self> {
        if !modulus.bit(0) || *modulus == BigUint::ONE {
            return None;
        }
        let count = modulus.bits().div_ceil(64) as usize;
        let words = limbs(modulus, count);
        let inverse = (0..6).fold(1u64, |guess, _| {
            guess.wrapping_mul(2u64.wrapping_sub(words[0].wrapping_mul(guess)))
        });
        let radix = BigUint::ONE << (64 * count as u64);
        Some(Self {
            one: limbs(&(&radix % modulus), count),
            square: limbs(&(&radix * &radix % modulus), count),
            inverse: inverse.wrapping_neg(),
            modulus: words,
            whole: modulus.clone(),
        })
    }

    pub(crate) fn limbs(&self) -> usize {
        self.modulus.len()
    }

    pub(crate) fn one(&self) -> &[u64] {
        &self.one
    }

    pub(crate) fn mul(&self, out: &mut [u64], a: &[u64], b: &[u64]) {
        let modulus = &self.modulus;
        let count = modulus.len();
        out.fill(0);
        let mut high = 0u64;
        for &digit in b {
            let mut carry = 0u128;
            for (limb, &word) in out.iter_mut().zip(a) {
                let sum = u128::from(*limb) + u128::from(word) * u128::from(digit) + carry;
                *limb = sum as u64;
                carry = sum >> 64;
            }
            let top = u128::from(high) + carry;
            let factor = out[0].wrapping_mul(self.inverse);
            let mut carry =
                (u128::from(out[0]) + u128::from(factor) * u128::from(modulus[0])) >> 64;
            for index in 1..count {
                let sum = u128::from(out[index])
                    + u128::from(factor) * u128::from(modulus[index])
                    + carry;
                out[index - 1] = sum as u64;
                carry = sum >> 64;
            }
            let sum = top + carry;
            out[count - 1] = sum as u64;
            high = (sum >> 64) as u64;
        }
        self.reduce(out, high != 0);
    }

    pub(crate) fn add(&self, out: &mut [u64], a: &[u64], b: &[u64]) {
        let mut carry = false;
        for ((limb, &x), &y) in out.iter_mut().zip(a).zip(b) {
            let (sum, first) = x.overflowing_add(y);
            let (sum, second) = sum.overflowing_add(u64::from(carry));
            *limb = sum;
            carry = first || second;
        }
        self.reduce(out, carry);
    }

    pub(crate) fn sub(&self, out: &mut [u64], a: &[u64], b: &[u64]) {
        let mut borrow = false;
        for ((limb, &x), &y) in out.iter_mut().zip(a).zip(b) {
            let (difference, first) = x.overflowing_sub(y);
            let (difference, second) = difference.overflowing_sub(u64::from(borrow));
            *limb = difference;
            borrow = first || second;
        }
        if borrow {
            let mut carry = false;
            for (limb, &word) in out.iter_mut().zip(&self.modulus) {
                let (sum, first) = limb.overflowing_add(word);
                let (sum, second) = sum.overflowing_add(u64::from(carry));
                *limb = sum;
                carry = first || second;
            }
        }
    }

    fn reduce(&self, out: &mut [u64], over: bool) {
        if over || out.iter().rev().cmp(self.modulus.iter().rev()) != Ordering::Less {
            let mut borrow = false;
            for (limb, &word) in out.iter_mut().zip(&self.modulus) {
                let (difference, first) = limb.overflowing_sub(word);
                let (difference, second) = difference.overflowing_sub(u64::from(borrow));
                *limb = difference;
                borrow = first || second;
            }
        }
    }

    pub(crate) fn enter(&self, value: &BigUint) -> Vec<u64> {
        let plain = limbs(&(value % &self.whole), self.modulus.len());
        let mut out = vec![0; plain.len()];
        self.mul(&mut out, &plain, &self.square);
        out
    }

    pub(crate) fn leave(&self, element: &[u64]) -> BigUint {
        let mut unit = vec![0; element.len()];
        unit[0] = 1;
        let mut out = vec![0; element.len()];
        self.mul(&mut out, element, &unit);
        value(&out)
    }

    pub(crate) fn invert(&self, element: &[u64]) -> Option<Vec<u64>> {
        let modulus = self.whole.to_bigint();
        let (gcd, x, _) = extended_gcd(&self.leave(element).to_bigint(), &modulus);
        (gcd == BigInt::ONE)
            .then(|| (x % &modulus + &modulus) % &modulus)
            .and_then(|inverse| inverse.to_biguint())
            .map(|inverse| self.enter(&inverse))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moduli() -> Vec<BigUint> {
        vec![
            BigUint::from(3u32),
            BigUint::from(1_099_511_627_791u64),
            BigUint::from(u64::MAX),
            (BigUint::ONE << 89u64) - BigUint::ONE,
            (BigUint::ONE << 255u64) - BigUint::from(19u32),
            (BigUint::ONE << 521u64) - BigUint::ONE,
        ]
    }

    fn samples(modulus: &BigUint) -> Vec<BigUint> {
        vec![
            BigUint::ZERO,
            BigUint::ONE,
            BigUint::from(2u32) % modulus,
            modulus - BigUint::ONE,
            (modulus / BigUint::from(3u32)) % modulus,
            BigUint::from(0x1234_5678_9abc_def0_u64).pow(9) % modulus,
        ]
    }

    #[test]
    fn test_new_refuses_even_modulus() {
        assert!(Field::new(&BigUint::from(10u32)).is_none());
    }

    #[test]
    fn test_new_refuses_modulus_of_one() {
        assert!(Field::new(&BigUint::ONE).is_none());
    }

    #[test]
    fn test_new_refuses_modulus_of_zero() {
        assert!(Field::new(&BigUint::ZERO).is_none());
    }

    #[test]
    fn test_mul_matches_biguint() {
        for modulus in moduli() {
            let field = Field::new(&modulus).unwrap();
            for a in samples(&modulus) {
                for b in samples(&modulus) {
                    let mut out = vec![0; field.limbs()];
                    field.mul(&mut out, &field.enter(&a), &field.enter(&b));
                    assert_eq!(field.leave(&out), &a * &b % &modulus);
                }
            }
        }
    }

    #[test]
    fn test_add_matches_biguint() {
        for modulus in moduli() {
            let field = Field::new(&modulus).unwrap();
            for a in samples(&modulus) {
                for b in samples(&modulus) {
                    let mut out = vec![0; field.limbs()];
                    field.add(&mut out, &field.enter(&a), &field.enter(&b));
                    assert_eq!(field.leave(&out), (&a + &b) % &modulus);
                }
            }
        }
    }

    #[test]
    fn test_sub_matches_biguint() {
        for modulus in moduli() {
            let field = Field::new(&modulus).unwrap();
            for a in samples(&modulus) {
                for b in samples(&modulus) {
                    let mut out = vec![0; field.limbs()];
                    field.sub(&mut out, &field.enter(&a), &field.enter(&b));
                    assert_eq!(field.leave(&out), (&a + &modulus - &b) % &modulus);
                }
            }
        }
    }

    #[test]
    fn test_enter_reduces_value_above_modulus() {
        let modulus = BigUint::from(97u32);
        let field = Field::new(&modulus).unwrap();
        assert_eq!(
            field.leave(&field.enter(&BigUint::from(1000u32))),
            BigUint::from(30u32)
        );
    }

    #[test]
    fn test_one_is_the_unit() {
        for modulus in moduli() {
            let field = Field::new(&modulus).unwrap();
            assert_eq!(field.leave(field.one()), BigUint::ONE);
        }
    }

    #[test]
    fn test_invert_gives_inverse() {
        let modulus = (BigUint::ONE << 89u64) - BigUint::ONE;
        let field = Field::new(&modulus).unwrap();
        let element = field.enter(&BigUint::from(123_456_789u32));
        let inverse = field.invert(&element).unwrap();
        let mut out = vec![0; field.limbs()];
        field.mul(&mut out, &element, &inverse);
        assert_eq!(field.leave(&out), BigUint::ONE);
    }

    #[test]
    fn test_invert_refuses_zero() {
        let field = Field::new(&BigUint::from(97u32)).unwrap();
        assert!(field.invert(&field.enter(&BigUint::ZERO)).is_none());
    }

    #[test]
    fn test_invert_refuses_shared_factor() {
        let field = Field::new(&BigUint::from(91u32)).unwrap();
        assert!(field.invert(&field.enter(&BigUint::from(7u32))).is_none());
    }

    #[test]
    fn test_limbs_and_value_round_trip() {
        let number = (BigUint::ONE << 130u64) + BigUint::from(7u32);
        assert_eq!(value(&limbs(&number, 4)), number);
    }

    #[test]
    fn test_zero_tells_zero_limbs() {
        assert!(zero(&[0, 0]));
        assert!(!zero(&[0, 1]));
    }
}
