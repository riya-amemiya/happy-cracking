use std::sync::OnceLock;

use num_bigint::BigUint;

use crate::digest::HashAlg;
use crate::field25519::Fe;

#[derive(Clone, Copy)]
struct Point {
    x: Fe,
    y: Fe,
    z: Fe,
    t: Fe,
}

struct Constants {
    d: Fe,
    d2: Fe,
    sqrt_m1: Fe,
    base: Point,
    order: BigUint,
}

fn pow(base: &Fe, exponent_le: &[u8; 32]) -> Fe {
    exponent_le.iter().rev().fold(Fe::ONE, |acc, byte| {
        (0..8).rev().fold(acc, |acc, bit| {
            let squared = acc.square();
            if (byte >> bit) & 1 == 1 {
                squared.mul(base)
            } else {
                squared
            }
        })
    })
}

fn constants() -> &'static Constants {
    static CONSTANTS: OnceLock<Constants> = OnceLock::new();
    CONSTANTS.get_or_init(|| {
        let d = Fe::from_u64(121_665)
            .neg()
            .mul(&Fe::from_u64(121_666).invert());
        let mut exponent = [0xffu8; 32];
        exponent[0] = 0xfb;
        exponent[31] = 0x1f;
        let sqrt_m1 = pow(&Fe::from_u64(2), &exponent);
        let y = Fe::from_u64(4).mul(&Fe::from_u64(5).invert());
        let base_y = y.to_bytes();
        let partial = Constants {
            d,
            d2: d.add(&d),
            sqrt_m1,
            base: identity(),
            order: (BigUint::from(1u8) << 252u32)
                + BigUint::parse_bytes(b"27742317777372353535851937790883648493", 10)
                    .unwrap_or_default(),
        };
        let base = decompress_with(&partial, &base_y).unwrap_or_else(identity);
        Constants { base, ..partial }
    })
}

fn identity() -> Point {
    Point {
        x: Fe::ZERO,
        y: Fe::ONE,
        z: Fe::ONE,
        t: Fe::ZERO,
    }
}

fn add(c: &Constants, p: &Point, q: &Point) -> Point {
    let a = p.y.sub(&p.x).mul(&q.y.sub(&q.x));
    let b = p.y.add(&p.x).mul(&q.y.add(&q.x));
    let cc = p.t.mul(&c.d2).mul(&q.t);
    let d = p.z.add(&p.z).mul(&q.z);
    let e = b.sub(&a);
    let f = d.sub(&cc);
    let g = d.add(&cc);
    let h = b.add(&a);
    Point {
        x: e.mul(&f),
        y: g.mul(&h),
        z: f.mul(&g),
        t: e.mul(&h),
    }
}

fn negate(p: &Point) -> Point {
    Point {
        x: p.x.neg(),
        y: p.y,
        z: p.z,
        t: p.t.neg(),
    }
}

fn scalar_mul(c: &Constants, p: &Point, scalar_le: &[u8]) -> Point {
    scalar_le.iter().rev().fold(identity(), |acc, byte| {
        (0..8).rev().fold(acc, |acc, bit| {
            let doubled = add(c, &acc, &acc);
            if (byte >> bit) & 1 == 1 {
                add(c, &doubled, p)
            } else {
                doubled
            }
        })
    })
}

fn encode(p: &Point) -> [u8; 32] {
    let z_inv = p.z.invert();
    let x = p.x.mul(&z_inv);
    let mut out = p.y.mul(&z_inv).to_bytes();
    out[31] |= u8::from(x.is_negative()) << 7;
    out
}

fn decompress_with(c: &Constants, bytes: &[u8; 32]) -> Option<Point> {
    let sign = bytes[31] >> 7;
    let mut y_bytes = *bytes;
    y_bytes[31] &= 0x7f;
    let y = Fe::from_bytes(&y_bytes);
    if y.to_bytes() != y_bytes {
        return None;
    }
    let y2 = y.square();
    let u = y2.sub(&Fe::ONE);
    let v = c.d.mul(&y2).add(&Fe::ONE);
    let v3 = v.square().mul(&v);
    let v7 = v3.square().mul(&v);
    let candidate = u.mul(&v3).mul(&u.mul(&v7).pow_p58());
    let vx2 = v.mul(&candidate.square());
    let root = if vx2.ct_eq(&u) {
        candidate
    } else if vx2.ct_eq(&u.neg()) {
        candidate.mul(&c.sqrt_m1)
    } else {
        return None;
    };
    if root.is_zero() && sign == 1 {
        return None;
    }
    let x = if u8::from(root.is_negative()) == sign {
        root
    } else {
        root.neg()
    };
    Some(Point {
        x,
        y,
        z: Fe::ONE,
        t: x.mul(&y),
    })
}

#[must_use]
pub fn verify(public_key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    let c = constants();
    let (Ok(public), Ok(sig)) = (
        <&[u8; 32]>::try_from(public_key),
        <&[u8; 64]>::try_from(signature),
    ) else {
        return false;
    };
    let Some(a) = decompress_with(c, public) else {
        return false;
    };
    let (r_bytes, s_bytes) = sig.split_at(32);
    let s = BigUint::from_bytes_le(s_bytes);
    if s >= c.order {
        return false;
    }
    let k = BigUint::from_bytes_le(&HashAlg::Sha512.digest(&[r_bytes, public, message])) % &c.order;
    let sb = scalar_mul(c, &c.base, s_bytes);
    let ka = scalar_mul(c, &a, &k.to_bytes_le());
    let r_check = add(c, &sb, &negate(&ka));
    crate::ct::eq(&encode(&r_check), r_bytes)
}
