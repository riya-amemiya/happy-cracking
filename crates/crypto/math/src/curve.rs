use hc_bigint::{BigInt, BigUint};
use hc_error::Result;

use crate::ec::{ECPoint, modp, scalar_multiply};
use crate::field::{Field, zero};
use crate::table::Table;

const CHUNK: usize = 1024;

struct Curve {
    field: Field,
    a: Vec<u64>,
}

struct Affine {
    x: Vec<u64>,
    y: Vec<u64>,
}

struct Jacobian {
    x: Vec<u64>,
    y: Vec<u64>,
    z: Vec<u64>,
}

struct Scratch {
    temps: [Vec<u64>; 6],
    point: Jacobian,
    next: Jacobian,
    xs: Vec<u64>,
    zs: Vec<u64>,
    prefix: Vec<u64>,
}

impl Curve {
    fn new(a: &BigInt, p: &BigInt) -> Option<Self> {
        let field = Field::new(&p.to_biguint()?)?;
        let a = field.enter(&modp(a, p).to_biguint()?);
        Some(Self { field, a })
    }

    fn affine(&self, point: &ECPoint, p: &BigInt) -> Option<Affine> {
        let ECPoint::Affine { x, y } = point else {
            return None;
        };
        Some(Affine {
            x: self.field.enter(&modp(x, p).to_biguint()?),
            y: self.field.enter(&modp(y, p).to_biguint()?),
        })
    }

    fn infinity(&self) -> Jacobian {
        let count = self.field.limbs();
        Jacobian {
            x: vec![0; count],
            y: vec![0; count],
            z: vec![0; count],
        }
    }

    fn scratch(&self) -> Scratch {
        let count = self.field.limbs();
        Scratch {
            temps: std::array::from_fn(|_| vec![0; count]),
            point: self.infinity(),
            next: self.infinity(),
            xs: vec![0; count * CHUNK],
            zs: vec![0; count * CHUNK],
            prefix: vec![0; count * CHUNK],
        }
    }

    fn double(&self, temps: &mut [Vec<u64>; 6], out: &mut Jacobian, p: &Jacobian) {
        if zero(&p.z) || zero(&p.y) {
            out.z.fill(0);
            return;
        }
        let field = &self.field;
        let [t0, t1, t2, t3, t4, t5] = temps;
        field.mul(t0, &p.x, &p.x);
        field.mul(t1, &p.y, &p.y);
        field.mul(t2, t1, t1);
        field.mul(t3, &p.x, t1);
        field.add(t1, t3, t3);
        field.add(t3, t1, t1);
        field.mul(t1, &p.z, &p.z);
        field.mul(t4, t1, t1);
        field.mul(t1, &self.a, t4);
        field.add(t4, t0, t0);
        field.add(t5, t4, t0);
        field.add(t0, t5, t1);
        field.mul(t1, t0, t0);
        field.add(t4, t3, t3);
        field.sub(&mut out.x, t1, t4);
        field.sub(t1, t3, &out.x);
        field.mul(t4, t0, t1);
        field.add(t1, t2, t2);
        field.add(t3, t1, t1);
        field.add(t1, t3, t3);
        field.sub(&mut out.y, t4, t1);
        field.mul(t1, &p.y, &p.z);
        field.add(&mut out.z, t1, t1);
    }

    fn add(&self, temps: &mut [Vec<u64>; 6], out: &mut Jacobian, p: &Jacobian, q: &Affine) {
        if zero(&p.z) {
            out.x.copy_from_slice(&q.x);
            out.y.copy_from_slice(&q.y);
            out.z.copy_from_slice(self.field.one());
            return;
        }
        let field = &self.field;
        let [t0, t1, t2, t3, t4, _] = &mut *temps;
        field.mul(t0, &p.z, &p.z);
        field.mul(t1, &q.x, t0);
        field.mul(t2, &p.z, t0);
        field.mul(t3, &q.y, t2);
        field.sub(t2, t1, &p.x);
        field.sub(t0, t3, &p.y);
        if zero(t2) {
            if zero(t0) {
                self.double(temps, out, p);
            } else {
                out.z.fill(0);
            }
            return;
        }
        field.mul(&mut out.z, &p.z, t2);
        field.mul(t1, t2, t2);
        field.mul(t3, t2, t1);
        field.mul(t2, &p.x, t1);
        field.mul(t1, t0, t0);
        field.sub(t4, t1, t3);
        field.add(t1, t2, t2);
        field.sub(&mut out.x, t4, t1);
        field.sub(t1, t2, &out.x);
        field.mul(t4, t0, t1);
        field.mul(t1, &p.y, t3);
        field.sub(&mut out.y, t4, t1);
    }

    fn multiply(&self, temps: &mut [Vec<u64>; 6], point: &Affine, scalar: usize) -> Jacobian {
        let mut sum = self.infinity();
        let mut next = self.infinity();
        for bit in (0..usize::BITS).rev().skip(scalar.leading_zeros() as usize) {
            self.double(temps, &mut next, &sum);
            std::mem::swap(&mut sum, &mut next);
            if scalar >> bit & 1 == 1 {
                self.add(temps, &mut next, &sum, point);
                std::mem::swap(&mut sum, &mut next);
            }
        }
        sum
    }

    fn negated(&self, temps: &mut [Vec<u64>; 6], point: &Jacobian) -> Option<Affine> {
        let count = self.field.limbs();
        let inverse = self.field.invert(&point.z)?;
        let [t0, t1, ..] = temps;
        let mut x = vec![0; count];
        let mut y = vec![0; count];
        self.field.mul(t0, &inverse, &inverse);
        self.field.mul(&mut x, &point.x, t0);
        self.field.mul(t1, t0, &inverse);
        self.field.mul(t0, &point.y, t1);
        self.field.sub(&mut y, &vec![0; count], t0);
        Some(Affine { x, y })
    }

    fn walk(&self, scratch: &mut Scratch, step: &Affine, steps: usize) -> Option<Vec<Option<u64>>> {
        let count = self.field.limbs();
        let Scratch {
            temps,
            point,
            next,
            xs,
            zs,
            prefix,
        } = scratch;
        for index in 0..steps {
            xs[index * count..][..count].copy_from_slice(&point.x);
            zs[index * count..][..count].copy_from_slice(&point.z);
            self.add(temps, next, point, step);
            std::mem::swap(point, next);
        }
        let [t0, t1, t2, ..] = temps;
        let mut running = self.field.one().to_vec();
        for index in 0..steps {
            let z = &zs[index * count..][..count];
            prefix[index * count..][..count].copy_from_slice(&running);
            if !zero(z) {
                self.field.mul(t0, &running, z);
                std::mem::swap(&mut running, t0);
            }
        }
        let mut inverse = self.field.invert(&running)?;
        let mut keys = vec![None; steps];
        for index in (0..steps).rev() {
            let z = &zs[index * count..][..count];
            if zero(z) {
                continue;
            }
            self.field
                .mul(t0, &inverse, &prefix[index * count..][..count]);
            self.field.mul(t1, &inverse, z);
            std::mem::swap(&mut inverse, t1);
            self.field.mul(t1, t0, t0);
            self.field.mul(t2, &xs[index * count..][..count], t1);
            keys[index] = Some(t2[0]);
        }
        Some(keys)
    }
}

pub(crate) fn search(
    generator: &ECPoint,
    target: &ECPoint,
    a: &BigInt,
    p: &BigInt,
    order: &BigUint,
    steps: usize,
) -> Option<Result<BigUint>> {
    let curve = Curve::new(a, p)?;
    let base = curve.affine(generator, p)?;
    let ECPoint::Affine { x, y } = target else {
        return Some(Ok(BigUint::ZERO));
    };
    let goal = curve.affine(target, p)?;
    let reduced = ECPoint::Affine {
        x: modp(x, p),
        y: modp(y, p),
    };
    let mut temps = curve.scratch().temps;
    let stride = curve.multiply(&mut temps, &base, steps);
    let back = curve.negated(&mut temps, &stride)?;
    let chunks = steps.div_ceil(CHUNK);
    let rows = hc_par::map_init(
        chunks,
        || curve.scratch(),
        |scratch, chunk| {
            let from = chunk * CHUNK;
            scratch.point = curve.multiply(&mut scratch.temps, &base, from);
            curve.walk(scratch, &base, CHUNK.min(steps - from))
        },
    );
    let mut table = Table::new(steps);
    for (chunk, row) in rows.iter().enumerate() {
        for (index, key) in row.as_ref()?.iter().enumerate() {
            if let Some(key) = key {
                table.insert(*key, (chunk * CHUNK + index) as u32);
            }
        }
    }
    let verify = |candidate: BigUint| {
        let scalar = candidate % order;
        scalar_multiply(generator, &scalar, a, p)
            .is_ok_and(|point| point == reduced)
            .then_some(scalar)
    };
    let found = hc_par::find_map_any_init(
        chunks,
        || curve.scratch(),
        |scratch, chunk: usize| {
            let from = chunk * CHUNK;
            let offset = curve.multiply(&mut scratch.temps, &back, from);
            curve.add(&mut scratch.temps, &mut scratch.point, &offset, &goal);
            let Some(keys) = curve.walk(scratch, &back, CHUNK.min(steps - from)) else {
                return Some(None);
            };
            keys.iter()
                .enumerate()
                .find_map(|(index, key)| {
                    let giant = BigUint::from(from + index) * BigUint::from(steps);
                    match key {
                        None => verify(giant),
                        Some(key) => table.get(*key).and_then(|baby| {
                            let baby = BigUint::from(baby);
                            verify(&giant + &baby).or_else(|| verify(&giant + order - &baby))
                        }),
                    }
                })
                .map(Some)
        },
    );
    match found {
        Some(Some(scalar)) => Some(Ok(scalar)),
        Some(None) => None,
        None => Some(Err(hc_error::err!("BSGS failed to find discrete log"))),
    }
}
