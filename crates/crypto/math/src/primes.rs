#![allow(clippy::manual_is_multiple_of)]
use std::sync::OnceLock;

use hc_args::Subcommand;
use hc_bigint::BigUint;
use hc_error::Result;

use crate::euclid::gcd;
use crate::field::{Field, value};
use crate::mathtools::{Montgomery, Montgomery64};

const SHORT_RHO_LIMIT: u128 = 1 << 12;

const ECM_LEVELS: [(u32, u64); 4] = [(150, 8), (500, 24), (2_000, 64), (11_000, 256)];

const ECM_B2_FACTOR: u32 = 100;

#[derive(Subcommand)]
pub enum PrimesAction {
    #[command(about = "Factorize a number into prime factors")]
    Factorize {
        #[arg(help = "Number to factorize")]
        n: String,
    },
    #[command(about = "Check if a number is prime")]
    Isprime {
        #[arg(help = "Number to test")]
        n: String,
    },
}

pub fn run(action: PrimesAction) -> Result<()> {
    match action {
        PrimesAction::Factorize { n } => {
            let n: u128 = n.parse().map_err(|_| hc_error::err!("Invalid number"))?;
            let factors = factorize(n);
            println!("{}", format_factors(&factors));
        }
        PrimesAction::Isprime { n } => {
            let n: u128 = n.parse().map_err(|_| hc_error::err!("Invalid number"))?;
            if is_prime(n) {
                println!("{n} is prime");
            } else {
                println!("{n} is not prime");
            }
        }
    }
    Ok(())
}

#[must_use]
pub fn factorize(mut n: u128) -> Vec<(u128, u32)> {
    let mut factors_list = Vec::new();

    if n <= 1 {
        return Vec::new();
    }

    for &p in &[2, 3, 5, 7, 11, 13] {
        while n % p == 0 {
            factors_list.push(p);
            n /= p;
        }
    }

    if n > 1 {
        factor_recursive(n, &mut factors_list);
    }

    factors_list.sort_unstable();

    let mut result = Vec::new();
    if factors_list.is_empty() {
        return result;
    }

    let mut current_p = factors_list[0];
    let mut current_count = 1;

    for &p in &factors_list[1..] {
        if p == current_p {
            current_count += 1;
        } else {
            result.push((current_p, current_count));
            current_p = p;
            current_count = 1;
        }
    }
    result.push((current_p, current_count));

    result
}

fn factor_recursive(n: u128, factors: &mut Vec<u128>) {
    if n == 1 {
        return;
    }

    if n < 1_000 {
        let mut temp_n = n;
        let mut d = 2;
        while d * d <= temp_n {
            while temp_n % d == 0 {
                factors.push(d);
                temp_n /= d;
            }
            d += 1;
        }
        if temp_n > 1 {
            factors.push(temp_n);
        }
        return;
    }

    if is_prime(n) {
        factors.push(n);
        return;
    }

    let divisor = find_divisor(n);
    factor_recursive(divisor, factors);
    factor_recursive(n / divisor, factors);
}

fn find_divisor(n: u128) -> u128 {
    let root = isqrt(n);
    if root * root == n {
        return root;
    }
    if n <= u128::from(u64::MAX) {
        let divisor = u128::from(pollard_rho_u64(n as u64));
        if divisor != n {
            return divisor;
        }
    } else {
        let mont = Montgomery::new(n).expect("n is odd");
        if let Some(divisor) = brent_u128(n, &mont, 1, SHORT_RHO_LIMIT)
            && divisor != n
        {
            return divisor;
        }
    }
    ecm(n)
}

fn isqrt(n: u128) -> u128 {
    if n < 2 {
        return n;
    }
    let mut x = (n as f64).sqrt() as u128 + 4096;
    loop {
        let y = u128::midpoint(x, n / x);
        if y >= x {
            return x;
        }
        x = y;
    }
}

// Bases: 2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71.
fn miller_rabin(n: u128) -> bool {
    if n < 2 {
        return false;
    }
    if n == 2 || n == 3 {
        return true;
    }
    if n % 2 == 0 {
        return false;
    }

    let bases = [
        2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71,
    ];

    let mut d = n - 1;
    let mut s = 0;
    while d % 2 == 0 {
        d >>= 1;
        s += 1;
    }

    let mont = Montgomery::new(n).expect("n is odd");
    let one_mont = mont.transform(1);
    let n_minus_1_mont = mont.transform(n - 1);

    'base_loop: for &a in &bases {
        if n <= a {
            break;
        }

        let a_mont = mont.transform(a);
        let mut x = mont.pow(a_mont, d);

        if x == one_mont || x == n_minus_1_mont {
            continue;
        }

        for _ in 0..s - 1 {
            x = mont.mul(x, x);
            if x == n_minus_1_mont {
                continue 'base_loop;
            }
        }

        return false;
    }

    true
}

// Bases: 2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37.
fn miller_rabin_u64(n: u64) -> bool {
    if n < 2 {
        return false;
    }
    if n == 2 || n == 3 {
        return true;
    }
    if n % 2 == 0 {
        return false;
    }

    let bases = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37];

    let d_init = n - 1;
    let s = d_init.trailing_zeros();
    let d = d_init >> s;

    let mont = Montgomery64::new(n).expect("n is odd");
    let one_mont = mont.transform(1);
    let n_minus_1_mont = mont.transform(n - 1);

    for &a in &bases {
        if n <= a {
            break;
        }

        let a_mont = mont.transform(a);
        let mut x = mont.pow(a_mont, u128::from(d));

        if x == one_mont || x == n_minus_1_mont {
            continue;
        }

        let mut composite = true;
        for _ in 0..s - 1 {
            x = mont.mul(x, x);
            if x == n_minus_1_mont {
                composite = false;
                break;
            }
        }
        if composite {
            return false;
        }
    }
    true
}

#[must_use]
pub fn is_prime(n: u128) -> bool {
    if n <= u128::from(u64::MAX) {
        miller_rabin_u64(n as u64)
    } else {
        miller_rabin(n)
    }
}

fn binary_gcd(mut u: u128, mut v: u128) -> u128 {
    if u == 0 {
        return v;
    }
    if v == 0 {
        return u;
    }
    let shift = (u | v).trailing_zeros();
    u >>= u.trailing_zeros();
    loop {
        v >>= v.trailing_zeros();
        if u > v {
            std::mem::swap(&mut u, &mut v);
        }
        v -= u;
        if v == 0 {
            break;
        }
    }
    u << shift
}

fn binary_gcd_u64(mut u: u64, mut v: u64) -> u64 {
    if u == 0 {
        return v;
    }
    if v == 0 {
        return u;
    }
    let shift = (u | v).trailing_zeros();
    u >>= u.trailing_zeros();
    loop {
        v >>= v.trailing_zeros();
        if u > v {
            std::mem::swap(&mut u, &mut v);
        }
        v -= u;
        if v == 0 {
            break;
        }
    }
    u << shift
}

// Pollard's Rho using Brent's cycle detection variant with batch GCD.
#[must_use]
pub fn pollard_rho(n: u128) -> u128 {
    if n <= u128::from(u64::MAX) {
        return u128::from(pollard_rho_u64(n as u64));
    }

    if n % 2 == 0 {
        return 2;
    }

    let mont = Montgomery::new(n).expect("n is odd");

    for c_val in [1, 3, 5, 7, 2, 4, 6, 8] {
        // Safety limit to prevent DoS (infinite loop) on hard composites.
        // 2^20 iterations is enough for most CTF challenges but prevents hanging.
        match brent_u128(n, &mont, c_val, 1 << 20) {
            None => return n,
            Some(d) if d != n => return d,
            Some(_) => {}
        }
    }

    n
}

fn brent_u128(n: u128, mont: &Montgomery, c_val: u128, limit: u128) -> Option<u128> {
    let one = mont.transform(1);
    let c = mont.transform(c_val);

    let f = |x: u128| -> u128 {
        let x2 = mont.mul(x, x);
        let (sum, carry) = x2.overflowing_add(c);
        if carry || sum >= n {
            sum.wrapping_sub(n)
        } else {
            sum
        }
    };

    // Brent's variant: only update y at powers of 2
    let mut y = mont.transform(2);
    let mut x = y;
    let mut q = one;
    let mut r: u128 = 1;
    let mut d: u128 = 1;
    let mut ys = y;

    while d == 1 {
        x = y;
        for _ in 0..r {
            y = f(y);
        }

        let mut k: u128 = 0;
        while k < r && d == 1 {
            ys = y;
            // Batch GCD: accumulate product of differences over ~100 iterations
            let batch_end = (k + 100).min(r);
            for _ in k..batch_end {
                y = f(y);
                q = mont.mul(q, x.abs_diff(y));
            }
            d = binary_gcd(q, n);
            k = batch_end;
        }
        r *= 2;

        if r > limit {
            return None;
        }
    }

    if d == n {
        // Backtrack: retry without batching from ys
        loop {
            ys = f(ys);
            d = binary_gcd(x.abs_diff(ys), n);
            if d != 1 {
                break;
            }
        }
    }

    Some(d)
}

fn pollard_rho_u64(n: u64) -> u64 {
    if n % 2 == 0 {
        return 2;
    }

    let mont = Montgomery64::new(n).expect("n is odd");
    let one = mont.transform(1);

    for c_val in [1, 3, 5, 7, 2, 4, 6, 8] {
        let c = mont.transform(c_val);

        let f = |x: u64| -> u64 {
            let x2 = mont.mul(x, x);
            let (sum, carry) = x2.overflowing_add(c);
            if carry || sum >= n {
                sum.wrapping_sub(n)
            } else {
                sum
            }
        };

        // Brent's variant: only update y at powers of 2
        let mut y = mont.transform(2);
        let mut x = y;
        let mut q = one;
        let mut r: u64 = 1;
        let mut d: u64 = 1;
        let mut ys = y;

        while d == 1 {
            x = y;
            for _ in 0..r {
                y = f(y);
            }

            let mut k: u64 = 0;
            while k < r && d == 1 {
                ys = y;
                // Batch GCD: accumulate product of differences over ~100 iterations
                let batch_end = (k + 100).min(r);
                for _ in k..batch_end {
                    y = f(y);
                    q = mont.mul(q, x.abs_diff(y));
                }
                d = binary_gcd_u64(q, n);
                k = batch_end;
            }
            r *= 2;

            // Safety limit to prevent DoS (infinite loop) on hard composites.
            // 2^20 iterations is enough for most CTF challenges but prevents hanging.
            if r > (1 << 20) {
                return n;
            }
        }

        if d == n {
            // Backtrack: retry without batching from ys
            loop {
                ys = f(ys);
                d = binary_gcd_u64(x.abs_diff(ys), n);
                if d != 1 {
                    break;
                }
            }
        }

        if d != n {
            return d;
        }
    }

    n
}

fn ecm(n: u128) -> u128 {
    let mont = Montgomery::new(n).expect("n is odd");
    let primes = ecm_primes();
    let mut sigma: u128 = 6;
    let mut level = 0;
    loop {
        let (b1, curves) = ECM_LEVELS[level.min(ECM_LEVELS.len() - 1)];
        let first = sigma;
        let found = hc_par::find_map_any(curves, |i| {
            ecm_curve(n, &mont, first + u128::from(i), b1, primes)
        });
        if let Some(divisor) = found {
            return divisor;
        }
        sigma += u128::from(curves);
        level += 1;
    }
}

fn ecm_primes() -> &'static [u32] {
    static PRIMES: OnceLock<Vec<u32>> = OnceLock::new();
    PRIMES.get_or_init(|| {
        let limit = (ECM_LEVELS[ECM_LEVELS.len() - 1].0 * ECM_B2_FACTOR) as usize;
        let mut composite = vec![false; limit + 1];
        let mut primes = vec![2];
        for i in (3..=limit).step_by(2) {
            if !composite[i] {
                primes.push(i as u32);
                for j in (i * i..=limit).step_by(2 * i) {
                    composite[j] = true;
                }
            }
        }
        primes
    })
}

#[derive(Clone, Copy)]
struct Point {
    x: u128,
    z: u128,
}

#[derive(Clone, Copy)]
struct Curve<'a> {
    mont: &'a Montgomery,
    n: u128,
    a24: u128,
}

impl Curve<'_> {
    fn add(self, a: u128, b: u128) -> u128 {
        let (sum, carry) = a.overflowing_add(b);
        if carry || sum >= self.n {
            sum.wrapping_sub(self.n)
        } else {
            sum
        }
    }

    fn sub(self, a: u128, b: u128) -> u128 {
        if a >= b { a - b } else { a + (self.n - b) }
    }

    fn mul(self, a: u128, b: u128) -> u128 {
        self.mont.mul(a, b)
    }

    fn double(self, p: Point) -> Point {
        let sum = self.add(p.x, p.z);
        let diff = self.sub(p.x, p.z);
        let sum2 = self.mul(sum, sum);
        let diff2 = self.mul(diff, diff);
        let cross = self.sub(sum2, diff2);
        Point {
            x: self.mul(sum2, diff2),
            z: self.mul(cross, self.add(diff2, self.mul(self.a24, cross))),
        }
    }

    fn sum(self, p: Point, q: Point, diff: Point) -> Point {
        let u = self.mul(self.sub(p.x, p.z), self.add(q.x, q.z));
        let v = self.mul(self.add(p.x, p.z), self.sub(q.x, q.z));
        let plus = self.add(u, v);
        let minus = self.sub(u, v);
        Point {
            x: self.mul(diff.z, self.mul(plus, plus)),
            z: self.mul(diff.x, self.mul(minus, minus)),
        }
    }

    fn ladder(self, p: Point, k: u32) -> (Point, Point) {
        let mut low = p;
        let mut high = self.double(p);
        for bit in (0..k.ilog2()).rev() {
            if (k >> bit) & 1 == 1 {
                low = self.sum(high, low, p);
                high = self.double(high);
            } else {
                high = self.sum(low, high, p);
                low = self.double(low);
            }
        }
        (low, high)
    }
}

fn split_of(g: u128, n: u128) -> Option<u128> {
    (g > 1 && g < n).then_some(g)
}

fn ecm_curve(n: u128, mont: &Montgomery, sigma: u128, b1: u32, primes: &[u32]) -> Option<u128> {
    let one = mont.transform(1);
    let mut curve = Curve { mont, n, a24: 0 };
    let s = mont.transform(sigma);
    let u = curve.sub(curve.mul(s, s), mont.transform(5));
    let v = curve.mul(mont.transform(4), s);
    let u3 = curve.mul(curve.mul(u, u), u);
    let v3 = curve.mul(curve.mul(v, v), v);
    let w = curve.sub(v, u);
    let w3 = curve.mul(curve.mul(w, w), w);
    let numerator = curve.mul(w3, curve.add(curve.add(curve.add(u, u), u), v));
    let denominator = curve.mul(curve.mul(u3, v), mont.transform(16));
    let inverse = match inverse_mod(mont.reduce_from(denominator), n) {
        Ok(inverse) => mont.transform(inverse),
        Err(g) => return split_of(g, n),
    };
    curve.a24 = curve.mul(numerator, inverse);

    let mut q = Point { x: u3, z: v3 };
    for &p in primes.iter().take_while(|&&p| p <= b1) {
        let mut power = p;
        while power <= b1 / p {
            power *= p;
        }
        if p == 2 {
            for _ in 0..power.trailing_zeros() {
                q = curve.double(q);
            }
        } else {
            q = curve.ladder(q, power).0;
        }
    }
    let g = binary_gcd(q.z, n);
    if g != 1 {
        return split_of(g, n);
    }

    let d: u32 = if b1 >= 2_000 { 2_310 } else { 210 };
    let half = d / 2;
    let twice = curve.double(q);
    let mut slot = vec![usize::MAX; half as usize];
    let mut baby = Vec::new();
    let mut before = q;
    let mut current = q;
    for j in (1..half).step_by(2) {
        if j > 1 {
            let next = if j == 3 {
                curve.sum(twice, q, q)
            } else {
                curve.sum(current, twice, before)
            };
            before = current;
            current = next;
        }
        if binary_gcd(u128::from(j), u128::from(d)) == 1 {
            slot[j as usize] = baby.len();
            baby.push(current);
        }
    }

    let mut prefix = Vec::with_capacity(baby.len());
    let mut product = one;
    for point in &baby {
        product = curve.mul(product, point.z);
        prefix.push(product);
    }
    let mut inverse = match inverse_mod(mont.reduce_from(product), n) {
        Ok(inverse) => mont.transform(inverse),
        Err(g) => return split_of(g, n),
    };
    let mut xs = vec![0; baby.len()];
    for i in (0..baby.len()).rev() {
        let z_inverse = curve.mul(inverse, if i == 0 { one } else { prefix[i - 1] });
        inverse = curve.mul(inverse, baby[i].z);
        xs[i] = curve.mul(baby[i].x, z_inverse);
    }

    let b2 = b1 * ECM_B2_FACTOR;
    let start = primes.partition_point(|&p| p <= b1);
    let end = primes.partition_point(|&p| p <= b2);
    let giant = curve.ladder(q, d).0;
    let mut m = (primes[start] + half) / d;
    let (mut current, mut next) = curve.ladder(giant, m);
    let mut product = one;
    for &p in &primes[start..end] {
        let target = (p + half) / d;
        while m < target {
            let after = curve.sum(next, giant, current);
            current = next;
            next = after;
            m += 1;
        }
        let x = xs[slot[p.abs_diff(m * d) as usize]];
        product = curve.mul(product, curve.sub(current.x, curve.mul(x, current.z)));
    }
    split_of(binary_gcd(product, n), n)
}

fn inverse_mod(a: u128, n: u128) -> std::result::Result<u128, u128> {
    let g = binary_gcd(a, n);
    if g != 1 {
        return Err(g);
    }
    let half = |x: u128| {
        if x & 1 == 0 {
            x >> 1
        } else {
            (x >> 1) + (n >> 1) + 1
        }
    };
    let sub = |a: u128, b: u128| if a >= b { a - b } else { a + (n - b) };
    let (mut u, mut v, mut x1, mut x2) = (a, n, 1, 0);
    while u != 1 && v != 1 {
        while u & 1 == 0 {
            u >>= 1;
            x1 = half(x1);
        }
        while v & 1 == 0 {
            v >>= 1;
            x2 = half(x2);
        }
        if u >= v {
            u -= v;
            x1 = sub(x1, x2);
        } else {
            v -= u;
            x2 = sub(x2, x1);
        }
    }
    Ok(if u == 1 { x1 } else { x2 })
}

#[must_use]
pub fn format_factors(factors: &[(u128, u32)]) -> String {
    if factors.is_empty() {
        return "1".to_string();
    }

    factors
        .iter()
        .map(|(p, e)| {
            if *e == 1 {
                p.to_string()
            } else {
                format!("{p}^{e}")
            }
        })
        .collect::<Vec<_>>()
        .join(" × ")
}

#[must_use]
pub fn factorize_biguint(n: BigUint) -> Vec<(BigUint, u32)> {
    let mut factors_list = Vec::new();
    if n <= BigUint::ONE {
        return Vec::new();
    }

    if let Ok(n_u128) = u128::try_from(&n) {
        let factors = factorize(n_u128);
        return factors
            .into_iter()
            .map(|(p, e)| (BigUint::from(p), e))
            .collect();
    }

    factor_recursive_biguint(n, &mut factors_list);
    factors_list.sort();

    let mut result = Vec::new();
    if factors_list.is_empty() {
        return result;
    }
    let mut current_p = factors_list[0].clone();
    let mut current_count = 1;
    for p in factors_list.iter().skip(1) {
        if *p == current_p {
            current_count += 1;
        } else {
            result.push((current_p.clone(), current_count));
            current_p.clone_from(p);
            current_count = 1;
        }
    }
    result.push((current_p, current_count));
    result
}

fn factor_recursive_biguint(n: BigUint, factors: &mut Vec<BigUint>) {
    if n <= BigUint::ONE {
        return;
    }

    if let Ok(n_u128) = u128::try_from(&n) {
        let sub_factors = factorize(n_u128);
        for (p, e) in sub_factors {
            for _ in 0..e {
                factors.push(BigUint::from(p));
            }
        }
        return;
    }

    match pollard_rho_biguint(&n).or_else(|_| ecm_biguint(&n)) {
        Ok((d, q)) => {
            factor_recursive_biguint(d, factors);
            factor_recursive_biguint(q, factors);
        }
        Err(_) => {
            factors.push(n);
        }
    }
}

pub fn pollard_rho_biguint(n: &BigUint) -> Result<(BigUint, BigUint)> {
    if n <= &BigUint::ONE {
        hc_error::bail!("Cannot factorize n <= 1");
    }

    if !n.bit(0) {
        let two = BigUint::from(2u32);
        let other = n / &two;
        return Ok((two, other));
    }

    if let Ok(n_u128) = u128::try_from(n) {
        let factor = pollard_rho(n_u128);
        if factor == n_u128 || factor == 1 {
            hc_error::bail!("Pollard's Rho failed to factor n");
        }
        let d = BigUint::from(factor);
        let q = n / &d;
        return Ok((d, q));
    }

    let Some(field) = Field::new(n) else {
        hc_error::bail!("Pollard's Rho failed to factor n");
    };
    for c_val in 1u64..20 {
        match pollard_rho_brent(&field, n, c_val) {
            Walk::Factor(d) => {
                let q = n / &d;
                return Ok((d, q));
            }
            Walk::Spent => break,
            Walk::Cycle => {}
        }
    }

    hc_error::bail!("Pollard's Rho failed to factor n")
}

pub fn ecm_biguint(n: &BigUint) -> Result<(BigUint, BigUint)> {
    if n <= &BigUint::ONE {
        hc_error::bail!("Cannot factorize n <= 1");
    }

    if !n.bit(0) {
        let two = BigUint::from(2u32);
        let other = n / &two;
        return Ok((two, other));
    }

    let Some(d) = crate::ecm::factor(n) else {
        hc_error::bail!("The elliptic curve method failed to factor n");
    };
    let q = n / &d;
    Ok((d, q))
}

enum Walk {
    Factor(BigUint),
    Cycle,
    Spent,
}

fn pollard_rho_brent(field: &Field, n: &BigUint, c: u64) -> Walk {
    let count = field.limbs();
    let c = field.enter(&BigUint::from(c));

    let mut y = field.enter(&BigUint::from(2u32));
    let mut r: u64 = 1;
    let mut q = field.one().to_vec();

    let mut x = y.clone();
    let mut ys = y.clone();
    let mut g = BigUint::ONE;
    let mut square = vec![0; count];
    let mut diff = vec![0; count];

    while g == BigUint::ONE {
        x.copy_from_slice(&y);

        for _ in 0..r {
            field.mul(&mut square, &y, &y);
            field.add(&mut y, &square, &c);
        }

        let mut k: u64 = 0;
        while k < r && g == BigUint::ONE {
            ys.copy_from_slice(&y);

            let batch_size = std::cmp::min(128, r - k);
            for _ in 0..batch_size {
                field.mul(&mut square, &y, &y);
                field.add(&mut y, &square, &c);
                field.sub(&mut diff, &x, &y);
                field.mul(&mut square, &q, &diff);
                std::mem::swap(&mut q, &mut square);
            }

            g = gcd(&value(&q), n);
            k += batch_size;
        }

        r *= 2;

        if g == BigUint::ONE && r > 1_000_000 {
            return Walk::Spent;
        }
    }

    if &g == n {
        loop {
            field.mul(&mut square, &ys, &ys);
            field.add(&mut ys, &square, &c);
            field.sub(&mut diff, &x, &ys);
            g = gcd(&value(&diff), n);
            if g > BigUint::ONE {
                break;
            }
        }
    }

    if &g == n {
        Walk::Cycle
    } else {
        Walk::Factor(g)
    }
}
