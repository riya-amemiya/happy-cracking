use hc_args::Subcommand;
use hc_bigint::{BigInt, BigUint};
use hc_error::{Context, Result};
use std::collections::HashMap;

use crate::euclid::extended_gcd;
use crate::primes;

// Safety limit for BSGS algorithm (approx 4 million entries in hash map).
// Prevents OOM when users provide large prime orders.
// 2^22 = 4,194,304.
const MAX_BSGS_ITERATIONS: u64 = 1 << 22;

// Safety limit for brute force point order calculation.
const MAX_POINT_ORDER_ITERATIONS: u64 = 1 << 22;

#[derive(Subcommand)]
pub enum EcAction {
    #[command(about = "Add two points on an elliptic curve (y^2 = x^3 + ax + b mod p)")]
    Add {
        #[arg(help = "First point as x,y (or 'inf' for point at infinity)")]
        point1: String,
        #[arg(help = "Second point as x,y (or 'inf' for point at infinity)")]
        point2: String,
        #[arg(long, help = "Curve parameter a")]
        a: String,
        #[arg(long, help = "Curve parameter b")]
        b: String,
        #[arg(long, help = "Prime modulus p")]
        p: String,
    },
    #[command(about = "Scalar multiplication of a point (n * P)")]
    Multiply {
        #[arg(help = "Point as x,y")]
        point: String,
        #[arg(long, help = "Scalar multiplier n")]
        n: String,
        #[arg(long, help = "Curve parameter a")]
        a: String,
        #[arg(long, help = "Curve parameter b")]
        b: String,
        #[arg(long, help = "Prime modulus p")]
        p: String,
    },
    #[command(about = "Find the order of a point on the curve")]
    Order {
        #[arg(help = "Point as x,y")]
        point: String,
        #[arg(long, help = "Curve parameter a")]
        a: String,
        #[arg(long, help = "Curve parameter b")]
        b: String,
        #[arg(long, help = "Prime modulus p")]
        p: String,
    },
    #[command(about = "Pohlig-Hellman attack to solve ECDLP (Q = nP) for smooth-order curves")]
    PohligHellman {
        #[arg(help = "Generator point P as x,y")]
        generator: String,
        #[arg(help = "Target point Q as x,y")]
        target: String,
        #[arg(long, help = "Curve parameter a")]
        a: String,
        #[arg(long, help = "Curve parameter b")]
        b: String,
        #[arg(long, help = "Prime modulus p")]
        p: String,
        #[arg(long, help = "Order of the generator point")]
        order: String,
    },
}

pub fn run(action: EcAction) -> Result<()> {
    match action {
        EcAction::Add {
            point1,
            point2,
            a,
            b,
            p,
        } => {
            let p1 = parse_point(&point1)?;
            let p2 = parse_point(&point2)?;
            let a = parse_ec_int(&a, "a")?;
            let b = parse_ec_int(&b, "b")?;
            let p = parse_ec_int(&p, "p")?;
            if p == BigInt::ZERO {
                hc_error::bail!("Modulus p must be non-zero");
            }
            validate_point_on_curve(&p1, &a, &b, &p)?;
            validate_point_on_curve(&p2, &a, &b, &p)?;
            let result = point_add(&p1, &p2, &a, &p)?;
            println!("{}", format_point(&result));
        }
        EcAction::Multiply { point, n, a, b, p } => {
            let pt = parse_point(&point)?;
            let n = parse_ec_uint(&n, "n")?;
            let a = parse_ec_int(&a, "a")?;
            let b = parse_ec_int(&b, "b")?;
            let p = parse_ec_int(&p, "p")?;
            if p == BigInt::ZERO {
                hc_error::bail!("Modulus p must be non-zero");
            }
            validate_point_on_curve(&pt, &a, &b, &p)?;
            let result = scalar_multiply(&pt, &n, &a, &p)?;
            println!("{}", format_point(&result));
        }
        EcAction::Order { point, a, b, p } => {
            let pt = parse_point(&point)?;
            let a = parse_ec_int(&a, "a")?;
            let b = parse_ec_int(&b, "b")?;
            let p = parse_ec_int(&p, "p")?;
            if p == BigInt::ZERO {
                hc_error::bail!("Modulus p must be non-zero");
            }
            validate_point_on_curve(&pt, &a, &b, &p)?;
            let ord = point_order(&pt, &a, &p)?;
            println!("{ord}");
        }
        EcAction::PohligHellman {
            generator,
            target,
            a,
            b,
            p,
            order,
        } => {
            let generator_pt = parse_point(&generator)?;
            let tgt = parse_point(&target)?;
            let a = parse_ec_int(&a, "a")?;
            let b = parse_ec_int(&b, "b")?;
            let p = parse_ec_int(&p, "p")?;
            if p == BigInt::ZERO {
                hc_error::bail!("Modulus p must be non-zero");
            }
            let order = parse_ec_uint(&order, "order")?;
            validate_point_on_curve(&generator_pt, &a, &b, &p)?;
            validate_point_on_curve(&tgt, &a, &b, &p)?;
            let n = pohlig_hellman(&generator_pt, &tgt, &a, &p, &order)?;
            println!("{n}");
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ECPoint {
    Infinity,
    Affine { x: BigInt, y: BigInt },
}

pub const MAX_EC_BITS: u64 = 16_384;

pub const MAX_EC_DEC_LEN: usize = 4_933;

fn check_max_bits(bits: u64, name: &str) -> Result<()> {
    if bits > MAX_EC_BITS {
        hc_error::bail!(
            "{name} exceeds the maximum allowed size of {MAX_EC_BITS} bits to prevent Denial of Service"
        );
    }
    Ok(())
}

fn check_point_bits(point: &ECPoint) -> Result<()> {
    if let ECPoint::Affine { x, y } = point {
        check_max_bits(x.bits(), "Point x coordinate")?;
        check_max_bits(y.bits(), "Point y coordinate")?;
    }
    Ok(())
}

pub fn parse_ec_int(s: &str, name: &str) -> Result<BigInt> {
    let s = s.trim();
    let digits = match s.as_bytes().first() {
        Some(b'+' | b'-') => &s[1..],
        _ => s,
    };
    if digits.len() > MAX_EC_DEC_LEN {
        hc_error::bail!(
            "{name} exceeds the maximum allowed size of {MAX_EC_BITS} bits to prevent Denial of Service"
        );
    }
    s.parse::<BigInt>()
        .with_context(|| format!("Invalid number for {name}"))
}

pub fn parse_ec_uint(s: &str, name: &str) -> Result<BigUint> {
    let s = s.trim();
    if s.len() > MAX_EC_DEC_LEN {
        hc_error::bail!(
            "{name} exceeds the maximum allowed size of {MAX_EC_BITS} bits to prevent Denial of Service"
        );
    }
    s.parse::<BigUint>()
        .with_context(|| format!("Invalid number for {name}"))
}

pub fn parse_point(s: &str) -> Result<ECPoint> {
    let s = s.trim();
    if s.eq_ignore_ascii_case("inf") || s.eq_ignore_ascii_case("infinity") || s == "O" {
        return Ok(ECPoint::Infinity);
    }
    let parts: Vec<&str> = s.split(',').collect();
    if parts.len() != 2 {
        hc_error::bail!("Point must be 'x,y' or 'inf', got '{s}'");
    }
    let x = parse_ec_int(parts[0], "Point x coordinate")?;
    let y = parse_ec_int(parts[1], "Point y coordinate")?;
    check_max_bits(x.bits(), "Point x coordinate")?;
    check_max_bits(y.bits(), "Point y coordinate")?;
    Ok(ECPoint::Affine { x, y })
}

#[must_use]
pub fn format_point(point: &ECPoint) -> String {
    match point {
        ECPoint::Infinity => "inf".to_string(),
        ECPoint::Affine { x, y } => format!("({x}, {y})"),
    }
}

#[must_use]
pub fn is_on_curve(point: &ECPoint, a: &BigInt, b: &BigInt, p: &BigInt) -> bool {
    if *p == BigInt::ZERO {
        return false;
    }
    match point {
        ECPoint::Infinity => true,
        ECPoint::Affine { x, y } => {
            let lhs = modp(&(y * y), p);
            let rhs = modp(&(x * x * x + a * x + b), p);
            lhs == rhs
        }
    }
}

fn validate_point_on_curve(point: &ECPoint, a: &BigInt, b: &BigInt, p: &BigInt) -> Result<()> {
    check_max_bits(a.bits(), "Curve parameter a")?;
    check_max_bits(b.bits(), "Curve parameter b")?;
    check_max_bits(p.bits(), "Modulus p")?;
    check_point_bits(point)?;
    if !is_on_curve(point, a, b, p) {
        hc_error::bail!(
            "Point {} is not on the curve y^2 = x^3 + {}x + {} (mod {})",
            format_point(point),
            a,
            b,
            p
        );
    }
    Ok(())
}

fn mod_inverse(a: &BigInt, p: &BigInt) -> Result<BigInt> {
    let (gcd, x, _) = extended_gcd(a, p);
    if gcd != BigInt::ONE {
        hc_error::bail!("Modular inverse does not exist");
    }
    Ok(((x % p) + p) % p)
}

pub(crate) fn modp(a: &BigInt, p: &BigInt) -> BigInt {
    ((a % p) + p) % p
}

pub fn point_add(p1: &ECPoint, p2: &ECPoint, a: &BigInt, p: &BigInt) -> Result<ECPoint> {
    if *p == BigInt::ZERO {
        hc_error::bail!("Modulus p must be non-zero");
    }
    check_max_bits(a.bits(), "Curve parameter a")?;
    check_max_bits(p.bits(), "Modulus p")?;
    check_point_bits(p1)?;
    check_point_bits(p2)?;
    match (p1, p2) {
        (ECPoint::Infinity, _) => Ok(p2.clone()),
        (_, ECPoint::Infinity) => Ok(p1.clone()),
        (ECPoint::Affine { x: x1, y: y1 }, ECPoint::Affine { x: x2, y: y2 }) => {
            let x1m = modp(x1, p);
            let y1m = modp(y1, p);
            let x2m = modp(x2, p);
            let y2m = modp(y2, p);

            // If P = -Q (same x, opposite y), result is the point at infinity
            if x1m == x2m && modp(&(&y1m + &y2m), p) == BigInt::ZERO {
                return Ok(ECPoint::Infinity);
            }

            let lambda = if x1m == x2m && y1m == y2m {
                // Point doubling: lambda = (3*x1^2 + a) / (2*y1) mod p
                let num = modp(&(BigInt::from(3) * &x1m * &x1m + a), p);
                let den = modp(&(BigInt::from(2) * &y1m), p);
                if den == BigInt::ZERO {
                    return Ok(ECPoint::Infinity);
                }
                let den_inv = mod_inverse(&den, p)?;
                modp(&(num * den_inv), p)
            } else {
                // Point addition: lambda = (y2 - y1) / (x2 - x1) mod p
                let num = modp(&(&y2m - &y1m), p);
                let den = modp(&(&x2m - &x1m), p);
                let den_inv = mod_inverse(&den, p)?;
                modp(&(num * den_inv), p)
            };

            let x3 = modp(&(&lambda * &lambda - &x1m - &x2m), p);
            let y3 = modp(&(&lambda * &(&x1m - &x3) - &y1m), p);
            Ok(ECPoint::Affine { x: x3, y: y3 })
        }
    }
}

pub fn scalar_multiply(point: &ECPoint, n: &BigUint, a: &BigInt, p: &BigInt) -> Result<ECPoint> {
    if *p == BigInt::ZERO {
        hc_error::bail!("Modulus p must be non-zero");
    }
    check_max_bits(a.bits(), "Curve parameter a")?;
    check_max_bits(p.bits(), "Modulus p")?;
    check_max_bits(n.bits(), "Scalar n")?;
    check_point_bits(point)?;
    if *n == BigUint::ZERO {
        return Ok(ECPoint::Infinity);
    }
    if *point == ECPoint::Infinity {
        return Ok(ECPoint::Infinity);
    }

    let mut result = ECPoint::Infinity;
    let bit_len = n.bits();
    for i in (0..bit_len).rev() {
        result = point_add(&result, &result, a, p)?;
        if n.bit(i) {
            result = point_add(&result, point, a, p)?;
        }
    }

    Ok(result)
}

pub fn point_order(point: &ECPoint, a: &BigInt, p: &BigInt) -> Result<BigUint> {
    if *p == BigInt::ZERO {
        hc_error::bail!("Modulus p must be non-zero");
    }
    check_max_bits(a.bits(), "Curve parameter a")?;
    check_max_bits(p.bits(), "Modulus p")?;
    check_point_bits(point)?;
    if *point == ECPoint::Infinity {
        return Ok(BigUint::ONE);
    }

    let p_uint: BigUint = p.to_biguint().context("Prime p must be positive")?;
    // Hasse's theorem: group order is at most p + 1 + 2*sqrt(p)
    let max_order = &p_uint + BigUint::ONE + BigUint::from(2u32) * p_uint.sqrt();

    let mut current = point.clone();
    let mut n = BigUint::ONE;
    let mut iterations = 0u64;

    loop {
        if n > max_order {
            hc_error::bail!("Could not find point order within Hasse bound");
        }
        if iterations > MAX_POINT_ORDER_ITERATIONS {
            hc_error::bail!(
                "Point order calculation limit exceeded (limit: {MAX_POINT_ORDER_ITERATIONS})"
            );
        }
        if current == ECPoint::Infinity {
            return Ok(n);
        }
        current = point_add(&current, point, a, p)?;
        n += BigUint::ONE;
        iterations += 1;
    }
}

fn bsgs_ecdlp(
    generator: &ECPoint,
    target: &ECPoint,
    a: &BigInt,
    p: &BigInt,
    order: &BigUint,
) -> Result<BigUint> {
    let m_val = order.sqrt() + BigUint::ONE;

    if m_val > BigUint::from(MAX_BSGS_ITERATIONS) {
        hc_error::bail!(
            "Order too large for BSGS algorithm (limit: sqrt(order) <= {MAX_BSGS_ITERATIONS})"
        );
    }

    let steps = usize::try_from(&m_val).unwrap_or(0);
    if let Some(found) = crate::curve::search(generator, target, a, p, order, steps) {
        return found;
    }

    let mut table: HashMap<ECPoint, BigUint> = HashMap::with_capacity(steps);
    let mut baby = ECPoint::Infinity;
    let mut j = BigUint::ZERO;
    while j < m_val {
        table.insert(baby.clone(), j.clone());
        baby = point_add(&baby, generator, a, p)?;
        j += BigUint::ONE;
    }

    let mg = scalar_multiply(generator, &m_val, a, p)?;
    let neg_mg = negate_point(&mg, p);

    let mut gamma = target.clone();
    let mut i = BigUint::ZERO;
    while i < m_val {
        if let Some(j_val) = table.get(&gamma) {
            // k = i*m + j mod order
            let k = (&i * &m_val + j_val) % order;
            return Ok(k);
        }
        gamma = point_add(&gamma, &neg_mg, a, p)?;
        i += BigUint::ONE;
    }

    hc_error::bail!("BSGS failed to find discrete log");
}

// -(x, y) = (x, -y mod p).
fn negate_point(point: &ECPoint, p: &BigInt) -> ECPoint {
    match point {
        ECPoint::Infinity => ECPoint::Infinity,
        ECPoint::Affine { x, y } => ECPoint::Affine {
            x: x.clone(),
            y: modp(&(-y), p),
        },
    }
}

pub fn pohlig_hellman(
    generator: &ECPoint,
    target: &ECPoint,
    a: &BigInt,
    p: &BigInt,
    order: &BigUint,
) -> Result<BigUint> {
    if *p == BigInt::ZERO {
        hc_error::bail!("Modulus p must be non-zero");
    }
    check_max_bits(a.bits(), "Curve parameter a")?;
    check_max_bits(p.bits(), "Modulus p")?;
    check_max_bits(order.bits(), "Order")?;
    check_point_bits(generator)?;
    check_point_bits(target)?;
    let factors = factor_biguint(order);

    if factors.is_empty() {
        hc_error::bail!("Order must be > 1");
    }

    let mut residues: Vec<BigUint> = Vec::new();
    let mut moduli: Vec<BigUint> = Vec::new();

    for (prime, exp) in &factors {
        let prime_power = prime.pow(*exp);
        let cofactor = order / &prime_power;

        let gen_sub = scalar_multiply(generator, &cofactor, a, p)?;
        let target_sub = scalar_multiply(target, &cofactor, a, p)?;

        let sub_log = solve_prime_power_ecdlp(&gen_sub, &target_sub, a, p, prime, *exp)?;
        residues.push(sub_log);
        moduli.push(prime_power);
    }

    crt(&residues, &moduli)
}

fn solve_prime_power_ecdlp(
    generator: &ECPoint,
    target: &ECPoint,
    a: &BigInt,
    p: &BigInt,
    prime: &BigUint,
    exp: u32,
) -> Result<BigUint> {
    if exp == 1 {
        return bsgs_ecdlp(generator, target, a, p, prime);
    }

    // k = d0 + d1*prime + d2*prime^2 + ... + d_{exp-1}*prime^{exp-1}
    let prime_power = prime.pow(exp);
    let mut k = BigUint::ZERO;
    let mut remainder = target.clone();

    // g_base = (prime^(exp-1)) * gen, which has order prime
    let base_cofactor = prime.pow(exp - 1);
    let g_base = scalar_multiply(generator, &base_cofactor, a, p)?;

    for i in 0..exp {
        let cofactor = prime.pow(exp - 1 - i);
        let projected = scalar_multiply(&remainder, &cofactor, a, p)?;

        let d_i = bsgs_ecdlp(&g_base, &projected, a, p, prime)?;

        let contrib = &d_i * &prime.pow(i);
        k = (&k + &contrib) % &prime_power;

        // remainder = target - k*gen
        let neg_k_gen = negate_point(&scalar_multiply(generator, &k, a, p)?, p);
        remainder = point_add(target, &neg_k_gen, a, p)?;
    }

    Ok(k)
}

fn factor_biguint(n: &BigUint) -> Vec<(BigUint, u32)> {
    primes::factorize_biguint(n.clone())
}

pub(crate) fn crt(residues: &[BigUint], moduli: &[BigUint]) -> Result<BigUint> {
    if residues.is_empty() {
        hc_error::bail!("CRT requires at least one congruence");
    }

    let big_m: BigUint = moduli.iter().fold(BigUint::ONE, |acc, m| acc * m);

    let mut x = BigInt::ZERO;
    let big_m_int = big_m.to_bigint();

    for (r_i, m_i) in residues.iter().zip(moduli.iter()) {
        let mi_big = &big_m / m_i;
        let cofactor = mi_big.to_bigint();
        let modulus_int = m_i.to_bigint();
        let residue_int = r_i.to_bigint();

        let (gcd, yi, _) = extended_gcd(&cofactor, &modulus_int);
        if gcd != BigInt::ONE {
            hc_error::bail!("Moduli must be pairwise coprime for CRT");
        }

        x = (x + residue_int * cofactor * yi) % &big_m_int;
    }

    Ok(((x + &big_m_int) % &big_m_int).to_biguint().unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_point_add_identity() {
        let p = BigInt::from(23);
        let a = BigInt::from(1);
        let pt = ECPoint::Affine {
            x: BigInt::from(0),
            y: BigInt::from(1),
        };
        let result = point_add(&pt, &ECPoint::Infinity, &a, &p).unwrap();
        assert_eq!(result, pt);
    }

    #[test]
    fn test_parse_point_inf() {
        let pt = parse_point("inf").unwrap();
        assert_eq!(pt, ECPoint::Infinity);
    }

    #[test]
    fn test_factor_biguint_large_prime() {
        let n = BigUint::from(18446744073709551557u64);
        let factors = factor_biguint(&n);
        assert_eq!(factors.len(), 1);
        assert_eq!(factors[0].0, n);
        assert_eq!(factors[0].1, 1);
    }
}
