use crate::ops;
use crate::uint::BigUint;

const FLOAT_ROOT_BITS: u64 = 48;

fn fixpoint(mut x: BigUint, max_bits: u64, f: impl Fn(&BigUint) -> BigUint) -> BigUint {
    let mut next = f(&x);
    while x < next {
        x = if next.bits() > max_bits {
            ops::shl_ref(&BigUint::ONE, max_bits)
        } else {
            next
        };
        next = f(&x);
    }
    while x > next {
        x = next;
        next = f(&x);
    }
    x
}

fn small_root(x: u128, n: u32) -> u128 {
    let mut root = ((x as f64).ln() / f64::from(n)).exp() as u128;
    while root.checked_pow(n).is_none_or(|p| p > x) {
        root -= 1;
    }
    while (root + 1).checked_pow(n).is_some_and(|p| p <= x) {
        root += 1;
    }
    root
}

fn float_root(x: &BigUint, n: u32) -> BigUint {
    let bits = x.bits();
    let shift = bits.saturating_sub(64);
    let top = u64::try_from(&ops::shr_ref(x, shift)).unwrap_or(u64::MAX);
    let log = (top as f64).ln() + shift as f64 * std::f64::consts::LN_2;
    let root = (log / f64::from(n)).exp() as u128;
    BigUint::from(root.max(1))
}

fn sqrt_near(x: &BigUint) -> BigUint {
    if let Some(v) = x.as_small() {
        return BigUint::from(v.isqrt());
    }
    let half = (x.bits() - 1) / 2;
    let shift = (half - 4) / 2;
    let guess = ops::shl_ref(&sqrt_near(&ops::shr_ref(x, 2 * shift)), shift);
    let mut sum = ops::div_ref(x, &guess);
    ops::add_assign_ref(&mut sum, &guess);
    ops::shr_ref(&sum, 1)
}

fn root_near(x: &BigUint, n: u32) -> BigUint {
    if let Some(v) = x.as_small() {
        return BigUint::from(small_root(v, n));
    }
    let degree = u64::from(n);
    let low = (x.bits() - 1) / degree;
    let lower = n - 1;
    let step = |s: &BigUint| {
        let q = ops::div_ref(x, &s.pow(lower));
        let mut t = s * lower;
        ops::add_assign_ref(&mut t, &q);
        t / n
    };
    if low <= FLOAT_ROOT_BITS {
        return fixpoint(float_root(x, n), low + 2, step);
    }
    let margin = u64::from(u32::BITS - n.leading_zeros()) + 3;
    let shift = (low - margin) / 2;
    let guess = ops::shl_ref(&root_near(&ops::shr_ref(x, shift * degree), n), shift);
    step(&guess)
}

impl BigUint {
    #[must_use]
    pub fn pow(&self, exponent: u32) -> Self {
        if exponent == 0 {
            return Self::ONE;
        }
        let mut base = self.clone();
        let mut exponent = exponent;
        while exponent & 1 == 0 {
            base = ops::mul_ref(&base, &base);
            exponent >>= 1;
        }
        let mut acc = base.clone();
        while exponent > 1 {
            exponent >>= 1;
            base = ops::mul_ref(&base, &base);
            if exponent & 1 == 1 {
                acc = ops::mul_ref(&acc, &base);
            }
        }
        acc
    }

    #[must_use]
    pub fn sqrt(&self) -> Self {
        if let Some(x) = self.as_small() {
            return Self::from(x.isqrt());
        }
        let mut root = sqrt_near(self);
        if ops::mul_ref(&root, &root) > *self {
            ops::sub_assign_ref(&mut root, &Self::ONE);
        }
        root
    }

    #[must_use]
    pub fn cbrt(&self) -> Self {
        self.nth_root(3)
    }

    #[must_use]
    pub fn nth_root(&self, n: u32) -> Self {
        assert!(n > 0, "root degree n must be at least 1");
        if n == 1 || self.is_zero() || *self == Self::ONE {
            return self.clone();
        }
        if n == 2 {
            return self.sqrt();
        }
        if self.bits() <= u64::from(n) {
            return Self::ONE;
        }
        let mut root = root_near(self, n);
        if root.pow(n) > *self {
            ops::sub_assign_ref(&mut root, &Self::ONE);
        }
        root
    }
}
