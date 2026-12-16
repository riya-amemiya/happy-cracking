use num_bigint::{BigInt, BigUint};

fn twos(n: &BigUint) -> u64 {
    n.trailing_zeros().unwrap_or(0)
}

pub(crate) fn gcd(a: &BigUint, b: &BigUint) -> BigUint {
    if *a == BigUint::ZERO {
        return b.clone();
    }
    if *b == BigUint::ZERO {
        return a.clone();
    }
    let shift = twos(a).min(twos(b));
    let mut m = a.clone();
    let mut n = b >> twos(b);
    while m != BigUint::ZERO {
        m >>= twos(&m);
        if n > m {
            std::mem::swap(&mut n, &mut m);
        }
        m -= &n;
    }
    n << shift
}

// Returns (gcd, s, t) where a*s + b*t = gcd.
pub(crate) fn extended_gcd(a: &BigInt, b: &BigInt) -> (BigInt, BigInt, BigInt) {
    let mut old_r = a.clone();
    let mut r = b.clone();
    let mut old_s = BigInt::ONE;
    let mut s = BigInt::ZERO;
    let mut old_t = BigInt::ZERO;
    let mut t = BigInt::ONE;

    while r != BigInt::ZERO {
        let q = &old_r / &r;
        let next_r = &old_r - &q * &r;
        old_r = std::mem::replace(&mut r, next_r);
        let next_s = &old_s - &q * &s;
        old_s = std::mem::replace(&mut s, next_s);
        let next_t = &old_t - &q * &t;
        old_t = std::mem::replace(&mut t, next_t);
    }

    if old_r < BigInt::ZERO {
        (-old_r, -old_s, -old_t)
    } else {
        (old_r, old_s, old_t)
    }
}
