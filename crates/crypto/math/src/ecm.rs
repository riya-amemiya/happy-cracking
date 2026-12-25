use hc_bigint::{BigInt, BigUint};

use crate::euclid::{extended_gcd, gcd};
use crate::field::{Field, value};

const SMOOTH: u64 = 10_000;
const WHEEL: u64 = 210;
const REACH: u64 = 5_000;
const CURVES: usize = 64;
const BABIES: [usize; 24] = [
    1, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 79, 83, 89, 97, 101, 103,
];

#[derive(Clone)]
struct Point {
    x: Vec<u64>,
    z: Vec<u64>,
}

struct Curve<'a> {
    field: &'a Field,
    a24: Vec<u64>,
}

enum Stage {
    Factor(BigUint),
    Dead,
    Alive(Point),
}

fn powers() -> Vec<u64> {
    let limit = SMOOTH as usize;
    let mut composite = vec![false; limit + 1];
    let mut found = Vec::new();
    for prime in 2..=limit {
        if composite[prime] {
            continue;
        }
        for multiple in (prime * prime..=limit).step_by(prime) {
            composite[multiple] = true;
        }
        let mut power = prime as u64;
        while power * prime as u64 <= SMOOTH {
            power *= prime as u64;
        }
        found.push(power);
    }
    found
}

fn proper(divisor: BigUint, n: &BigUint) -> Option<BigUint> {
    (divisor > BigUint::ONE && divisor < *n).then_some(divisor)
}

impl Curve<'_> {
    fn blank(&self) -> Point {
        let count = self.field.limbs();
        Point {
            x: vec![0; count],
            z: vec![0; count],
        }
    }

    fn double(&self, temps: &mut [Vec<u64>; 4], out: &mut Point, p: &Point) {
        let field = self.field;
        let [t0, t1, t2, t3] = temps;
        field.add(t0, &p.x, &p.z);
        field.sub(t1, &p.x, &p.z);
        field.mul(t2, t0, t0);
        field.mul(t3, t1, t1);
        field.mul(&mut out.x, t2, t3);
        field.sub(t0, t2, t3);
        field.mul(t1, &self.a24, t0);
        field.add(t2, t3, t1);
        field.mul(&mut out.z, t0, t2);
    }

    fn add(&self, temps: &mut [Vec<u64>; 4], out: &mut Point, p: &Point, q: &Point, apart: &Point) {
        let field = self.field;
        let [t0, t1, t2, t3] = temps;
        field.sub(t0, &p.x, &p.z);
        field.add(t1, &q.x, &q.z);
        field.mul(t2, t0, t1);
        field.add(t0, &p.x, &p.z);
        field.sub(t1, &q.x, &q.z);
        field.mul(t3, t0, t1);
        field.add(t0, t2, t3);
        field.sub(t1, t2, t3);
        field.mul(t2, t0, t0);
        field.mul(t3, t1, t1);
        field.mul(&mut out.x, &apart.z, t2);
        field.mul(&mut out.z, &apart.x, t3);
    }

    fn ladder(&self, temps: &mut [Vec<u64>; 4], point: &Point, scalar: u64) -> (Point, Point) {
        let mut low = point.clone();
        let mut high = self.blank();
        let mut spare = self.blank();
        self.double(temps, &mut high, point);
        for bit in (0..scalar.ilog2()).rev() {
            self.add(temps, &mut spare, &low, &high, point);
            if scalar >> bit & 1 == 0 {
                std::mem::swap(&mut high, &mut spare);
                self.double(temps, &mut spare, &low);
                std::mem::swap(&mut low, &mut spare);
            } else {
                std::mem::swap(&mut low, &mut spare);
                self.double(temps, &mut spare, &high);
                std::mem::swap(&mut high, &mut spare);
            }
        }
        (low, high)
    }

    fn smooth(
        &self,
        temps: &mut [Vec<u64>; 4],
        start: &Point,
        powers: &[u64],
        n: &BigUint,
        every: usize,
    ) -> Stage {
        let mut point = start.clone();
        for group in powers.chunks(every) {
            for &power in group {
                point = self.ladder(temps, &point, power).0;
            }
            let shared = gcd(&value(&point.z), n);
            if shared == *n {
                return Stage::Dead;
            }
            if shared > BigUint::ONE {
                return Stage::Factor(shared);
            }
        }
        Stage::Alive(point)
    }

    fn continuation(
        &self,
        temps: &mut [Vec<u64>; 4],
        point: &Point,
        n: &BigUint,
    ) -> Option<BigUint> {
        let field = self.field;
        let count = field.limbs();
        let mut babies = vec![point.clone(), self.blank()];
        self.double(temps, &mut babies[1], point);
        for index in 2..BABIES[BABIES.len() - 1] {
            let mut next = self.blank();
            self.add(
                temps,
                &mut next,
                &babies[index - 1],
                point,
                &babies[index - 2],
            );
            babies.push(next);
        }
        let stride = self.ladder(temps, point, WHEEL).0;
        let (mut current, mut ahead) = self.ladder(temps, &stride, SMOOTH / WHEEL);
        let mut spare = self.blank();
        let mut product = field.one().to_vec();
        let mut left = vec![0; count];
        let mut right = vec![0; count];
        let mut gap = vec![0; count];
        for _ in SMOOTH / WHEEL..=REACH {
            for &baby in &BABIES {
                let baby = &babies[baby - 1];
                field.mul(&mut left, &current.x, &baby.z);
                field.mul(&mut right, &baby.x, &current.z);
                field.sub(&mut gap, &left, &right);
                field.mul(&mut left, &product, &gap);
                std::mem::swap(&mut product, &mut left);
            }
            self.add(temps, &mut spare, &ahead, &stride, &current);
            std::mem::swap(&mut current, &mut ahead);
            std::mem::swap(&mut ahead, &mut spare);
        }
        proper(gcd(&value(&product), n), n)
    }
}

fn attempt(field: &Field, n: &BigUint, powers: &[u64], sigma: u64) -> Option<BigUint> {
    let sigma = BigUint::from(sigma);
    let cube = |base: &BigUint| base * base % n * base % n;
    let u = (&sigma * &sigma - BigUint::from(5u32)) % n;
    let v = BigUint::from(4u32) * &sigma % n;
    let numerator = cube(&((&v + n - &u) % n)) * (BigUint::from(3u32) * &u + &v) % n;
    let denominator = BigUint::from(16u32) * cube(&u) % n * &v % n;
    let modulus = n.to_bigint();
    let (shared, inverse, _) = extended_gcd(&denominator.to_bigint(), &modulus);
    if shared != BigInt::ONE {
        return proper(shared.to_biguint()?, n);
    }
    let inverse = ((inverse % &modulus + &modulus) % &modulus).to_biguint()?;
    let curve = Curve {
        field,
        a24: field.enter(&(numerator * inverse % n)),
    };
    let start = Point {
        x: field.enter(&cube(&u)),
        z: field.enter(&cube(&v)),
    };
    let mut temps = std::array::from_fn(|_| vec![0; field.limbs()]);
    let stage = match curve.smooth(&mut temps, &start, powers, n, powers.len()) {
        Stage::Dead => curve.smooth(&mut temps, &start, powers, n, 1),
        other => other,
    };
    match stage {
        Stage::Factor(divisor) => Some(divisor),
        Stage::Dead => None,
        Stage::Alive(point) => curve.continuation(&mut temps, &point, n),
    }
}

pub(crate) fn factor(n: &BigUint) -> Option<BigUint> {
    let field = Field::new(n)?;
    let powers = powers();
    let batch = hc_par::threads();
    (0..CURVES).step_by(batch).find_map(|from| {
        hc_par::map(batch.min(CURVES - from), |index| {
            attempt(&field, n, &powers, 6 + (from + index) as u64)
        })
        .into_iter()
        .flatten()
        .next()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_powers_hold_the_largest_power_of_each_prime() {
        let powers = powers();
        assert_eq!(powers[..4], [8192, 6561, 3125, 2401]);
        assert_eq!(powers.len(), 1229);
        assert_eq!(powers[1228], 9973);
    }

    #[test]
    fn test_proper_refuses_one_and_the_number() {
        let n = BigUint::from(15u32);
        assert_eq!(proper(BigUint::ONE, &n), None);
        assert_eq!(proper(n.clone(), &n), None);
        assert_eq!(proper(BigUint::from(3u32), &n), Some(BigUint::from(3u32)));
    }

    #[test]
    fn test_ladder_agrees_with_repeated_addition() {
        let n = BigUint::from(1_000_003u32);
        let field = Field::new(&n).unwrap();
        let curve = Curve {
            field: &field,
            a24: field.enter(&BigUint::from(7u32)),
        };
        let point = Point {
            x: field.enter(&BigUint::from(5u32)),
            z: field.enter(&BigUint::ONE),
        };
        let mut temps = std::array::from_fn(|_| vec![0; field.limbs()]);
        let affine = |point: &Point| {
            let inverse = field.invert(&point.z).unwrap();
            let mut out = vec![0; field.limbs()];
            field.mul(&mut out, &point.x, &inverse);
            field.leave(&out)
        };
        let (five, six) = curve.ladder(&mut temps, &point, 5);
        let (two, three) = curve.ladder(&mut temps, &point, 2);
        let mut sum = curve.blank();
        curve.add(&mut temps, &mut sum, &three, &two, &point);
        assert_eq!(affine(&five), affine(&sum));
        let mut twice = curve.blank();
        curve.double(&mut temps, &mut twice, &three);
        assert_eq!(affine(&six), affine(&twice));
        let (one, _) = curve.ladder(&mut temps, &point, 1);
        assert_eq!(affine(&one), BigUint::from(5u32));
    }

    #[test]
    fn test_factor_refuses_even_number() {
        assert_eq!(factor(&BigUint::from(10u32)), None);
    }

    #[test]
    fn test_factor_finds_nothing_in_a_prime() {
        assert_eq!(factor(&BigUint::from(1_000_003u32)), None);
    }
}
