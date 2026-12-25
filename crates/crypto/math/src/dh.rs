use hc_args::Subcommand;
use hc_bigint::BigUint;
use hc_error::{Context, Result};
use std::collections::HashMap;

use crate::field::Field;
use crate::table::Table;

#[derive(Subcommand)]
pub enum DhAction {
    #[command(about = "Compute Diffie-Hellman public key (g^a mod p)")]
    Pubkey {
        #[arg(long, help = "Generator g")]
        g: String,
        #[arg(long, help = "Prime modulus p")]
        p: String,
        #[arg(long, help = "Private key a")]
        a: String,
    },
    #[command(about = "Compute shared secret (B^a mod p)")]
    SharedSecret {
        #[arg(long, help = "Other party's public key")]
        public_key: String,
        #[arg(long, help = "Prime modulus p")]
        p: String,
        #[arg(long, help = "Your private key a")]
        a: String,
    },
    #[command(
        about = "Pohlig-Hellman discrete log with Baby-step Giant-step (find x such that g^x = target mod p)"
    )]
    Dlog {
        #[arg(long, help = "Generator g")]
        g: String,
        #[arg(long, help = "Prime modulus p")]
        p: String,
        #[arg(long, help = "Target value")]
        target: String,
        #[arg(long, help = "Order of generator")]
        order: String,
    },
}

pub fn run(action: DhAction) -> Result<()> {
    match action {
        DhAction::Pubkey { g, p, a } => {
            let g = parse_dh_int(&g, "g")?;
            let p = parse_dh_int(&p, "p")?;
            let a = parse_dh_int(&a, "a")?;
            let pubkey = compute_pubkey(&g, &a, &p)?;
            println!("{pubkey}");
        }
        DhAction::SharedSecret { public_key, p, a } => {
            let pk = parse_dh_int(&public_key, "public-key")?;
            let p = parse_dh_int(&p, "p")?;
            let a = parse_dh_int(&a, "a")?;
            let secret = compute_shared_secret(&pk, &a, &p)?;
            println!("{secret}");
        }
        DhAction::Dlog {
            g,
            p,
            target,
            order,
        } => {
            let g = parse_dh_int(&g, "g")?;
            let p = parse_dh_int(&p, "p")?;
            let target = parse_dh_int(&target, "target")?;
            let order = parse_dh_int(&order, "order")?;
            let x = baby_step_giant_step(&g, &target, &p, &order)?;
            println!("{x}");
        }
    }
    Ok(())
}

pub const MAX_DH_BITS: u64 = 16_384;

pub const MAX_DH_DEC_LEN: usize = 4_933;

fn check_max_bits(n: &BigUint, name: &str) -> Result<()> {
    if n.bits() > MAX_DH_BITS {
        hc_error::bail!(
            "{name} exceeds the maximum allowed size of {MAX_DH_BITS} bits to prevent Denial of Service"
        );
    }
    Ok(())
}

pub fn parse_dh_int(s: &str, name: &str) -> Result<BigUint> {
    let s = s.trim();
    if s.len() > MAX_DH_DEC_LEN {
        hc_error::bail!(
            "{name} exceeds the maximum allowed size of {MAX_DH_BITS} bits to prevent Denial of Service"
        );
    }
    s.parse::<BigUint>()
        .with_context(|| format!("Invalid number for {name}"))
}

pub fn compute_pubkey(g: &BigUint, a: &BigUint, p: &BigUint) -> Result<BigUint> {
    if *p == BigUint::ZERO {
        hc_error::bail!("Modulus p must be non-zero");
    }
    check_max_bits(g, "Generator g")?;
    check_max_bits(a, "Private key a")?;
    check_max_bits(p, "Modulus p")?;
    Ok(g.modpow(a, p))
}

pub fn compute_shared_secret(public_key: &BigUint, a: &BigUint, p: &BigUint) -> Result<BigUint> {
    if *p == BigUint::ZERO {
        hc_error::bail!("Modulus p must be non-zero");
    }
    check_max_bits(public_key, "Public key")?;
    check_max_bits(a, "Private key a")?;
    check_max_bits(p, "Modulus p")?;
    Ok(public_key.modpow(a, p))
}

// Safety limit for BSGS algorithm (approx 4 million entries in hash map).
// Prevents OOM when users provide large prime orders.
// 2^22 = 4,194,304.
const MAX_BSGS_ITERATIONS: u64 = 1 << 22;

pub fn baby_step_giant_step(
    g: &BigUint,
    target: &BigUint,
    p: &BigUint,
    order: &BigUint,
) -> Result<BigUint> {
    if *p == BigUint::ZERO {
        hc_error::bail!("Modulus p must be non-zero");
    }
    if *order == BigUint::ZERO {
        hc_error::bail!("Order must be non-zero");
    }
    check_max_bits(g, "Generator g")?;
    check_max_bits(target, "Target")?;
    check_max_bits(p, "Modulus p")?;
    check_max_bits(order, "Order")?;

    let factors = crate::primes::factorize_biguint(order.clone());
    let limit = BigUint::from(MAX_BSGS_ITERATIONS);
    if factors
        .iter()
        .any(|(prime, _)| prime.sqrt() + BigUint::ONE > limit)
    {
        hc_error::bail!(
            "Order too large for BSGS algorithm (limit: sqrt(order) <= {MAX_BSGS_ITERATIONS})"
        );
    }

    let reduced = target % p;
    let unit = BigUint::ONE % p;
    let field = Field::new(p);
    let mut residues = Vec::with_capacity(factors.len());
    let mut moduli = Vec::with_capacity(factors.len());

    for (prime, exponent) in &factors {
        let cofactor = order / prime.pow(*exponent);
        let base = g.modpow(&cofactor, p);
        let goal = reduced.modpow(&cofactor, p);
        let Some(depth) =
            std::iter::successors(Some(base.clone()), |probe| Some(probe.modpow(prime, p)))
                .take(*exponent as usize + 1)
                .position(|probe| probe == unit)
        else {
            hc_error::bail!(
                "Discrete log not found (target may not be in the group generated by g)"
            );
        };
        let depth = u32::try_from(depth).unwrap_or(*exponent);
        if depth == 0 {
            continue;
        }
        let power = prime.pow(depth);
        let gamma = base.modpow(&prime.pow(depth - 1), p);
        let m = prime.sqrt() + BigUint::ONE;
        let steps = usize::try_from(&m).unwrap_or(0);
        let mut residue = BigUint::ZERO;
        let mut weight = BigUint::ONE;

        for digit in 0..depth {
            let shifted = &goal * base.modpow(&(&power - &residue), p) % p;
            let h = shifted.modpow(&prime.pow(depth - 1 - digit), p);
            let Some(found) = field
                .as_ref()
                .and_then(|field| limb_log(field, &gamma, &h, p, prime, &m, steps))
                .or_else(|| map_log(&gamma, &h, p, prime, &m, steps))
            else {
                hc_error::bail!(
                    "Discrete log not found (target may not be in the group generated by g)"
                );
            };
            residue += found * &weight;
            weight *= prime;
        }

        residues.push(residue);
        moduli.push(power);
    }

    let x = if residues.is_empty() {
        BigUint::ZERO
    } else {
        crate::ec::crt(&residues, &moduli)? % order
    };
    if g.modpow(&x, p) != reduced {
        hc_error::bail!("Discrete log not found (target may not be in the group generated by g)");
    }
    Ok(x)
}

fn limb_log(
    field: &Field,
    gamma: &BigUint,
    h: &BigUint,
    p: &BigUint,
    prime: &BigUint,
    m: &BigUint,
    steps: usize,
) -> Option<BigUint> {
    let mut table = Table::new(steps);
    let step = field.enter(gamma);
    let mut power = field.one().to_vec();
    let mut spare = vec![0; field.limbs()];
    for j in 0..steps {
        table.insert(power[0], u32::try_from(j).ok()?);
        field.mul(&mut spare, &power, &step);
        std::mem::swap(&mut power, &mut spare);
    }

    let stride = field.enter(&gamma.modpow(&(prime - BigUint::ONE), p).modpow(m, p));
    let mut current = field.enter(h);
    for i in 0..steps {
        if let Some(j) = table.get(current[0]) {
            let found = BigUint::from(i) * m + BigUint::from(j);
            return (gamma.modpow(&found, p) == *h).then(|| found % prime);
        }
        field.mul(&mut spare, &current, &stride);
        std::mem::swap(&mut current, &mut spare);
    }
    None
}

fn map_log(
    gamma: &BigUint,
    h: &BigUint,
    p: &BigUint,
    prime: &BigUint,
    m: &BigUint,
    steps: usize,
) -> Option<BigUint> {
    let mut table: HashMap<BigUint, usize> = HashMap::with_capacity(steps);
    let mut power = BigUint::ONE % p;
    for j in 0..steps {
        table.entry(power.clone()).or_insert(j);
        power = (&power * gamma) % p;
    }

    let stride = gamma.modpow(&(prime - BigUint::ONE), p).modpow(m, p);
    let mut current = h.clone();
    for i in 0..steps {
        if let Some(&j) = table.get(&current) {
            return Some((BigUint::from(i) * m + j) % prime);
        }
        current = (&current * &stride) % p;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pubkey_basic() {
        let g = BigUint::from(2u32);
        let p = BigUint::from(23u32);
        let a = BigUint::from(6u32);
        // 2^6 mod 23 = 64 mod 23 = 18
        assert_eq!(compute_pubkey(&g, &a, &p).unwrap(), BigUint::from(18u32));
    }

    #[test]
    fn test_shared_secret_basic() {
        let g = BigUint::from(5u32);
        let p = BigUint::from(23u32);
        let a = BigUint::from(6u32);
        let b = BigUint::from(15u32);
        let pub_a = compute_pubkey(&g, &a, &p).unwrap();
        let pub_b = compute_pubkey(&g, &b, &p).unwrap();
        let secret_a = compute_shared_secret(&pub_b, &a, &p).unwrap();
        let secret_b = compute_shared_secret(&pub_a, &b, &p).unwrap();
        assert_eq!(secret_a, secret_b);
    }

    #[test]
    fn test_error_on_zero_modulus() {
        let g = BigUint::from(2u32);
        let p = BigUint::from(0u32);
        let a = BigUint::from(10u32);
        assert!(compute_pubkey(&g, &a, &p).is_err());
    }
}
