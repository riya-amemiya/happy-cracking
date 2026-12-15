use std::sync::OnceLock;

use crate::ct::mask_u64;

type Limbs<const N: usize> = [u64; N];

fn adc(a: u64, b: u64, carry: u64) -> (u64, u64) {
    let t = u128::from(a) + u128::from(b) + u128::from(carry);
    (t as u64, (t >> 64) as u64)
}

fn sbb(a: u64, b: u64, borrow: u64) -> (u64, u64) {
    let t = u128::from(a).wrapping_sub(u128::from(b) + u128::from(borrow));
    (t as u64, ((t >> 64) as u64) & 1)
}

fn mac(a: u64, b: u64, c: u64, carry: u64) -> (u64, u64) {
    let t = u128::from(a) + u128::from(b) * u128::from(c) + u128::from(carry);
    (t as u64, (t >> 64) as u64)
}

fn add_limbs<const N: usize>(a: &Limbs<N>, b: &Limbs<N>) -> (Limbs<N>, u64) {
    let mut out = [0u64; N];
    let mut carry = 0;
    for i in 0..N {
        (out[i], carry) = adc(a[i], b[i], carry);
    }
    (out, carry)
}

fn sub_limbs<const N: usize>(a: &Limbs<N>, b: &Limbs<N>) -> (Limbs<N>, u64) {
    let mut out = [0u64; N];
    let mut borrow = 0;
    for i in 0..N {
        (out[i], borrow) = sbb(a[i], b[i], borrow);
    }
    (out, borrow)
}

fn select<const N: usize>(a: &Limbs<N>, b: &Limbs<N>, choose_b: u64) -> Limbs<N> {
    let mut out = [0u64; N];
    for i in 0..N {
        out[i] = (a[i] & !choose_b) | (b[i] & choose_b);
    }
    out
}

fn limbs_from_be<const N: usize>(bytes: &[u8]) -> Option<Limbs<N>> {
    if bytes.len() != N * 8 {
        return None;
    }
    let mut out = [0u64; N];
    for (i, chunk) in bytes.rchunks_exact(8).enumerate() {
        let mut word = [0u8; 8];
        word.copy_from_slice(chunk);
        out[i] = u64::from_be_bytes(word);
    }
    Some(out)
}

fn limbs_to_be<const N: usize>(limbs: &Limbs<N>) -> Vec<u8> {
    limbs.iter().rev().flat_map(|w| w.to_be_bytes()).collect()
}

fn limbs_from_hex<const N: usize>(hex: &str) -> Limbs<N> {
    let bytes: Vec<u8> = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0))
        .collect();
    limbs_from_be(&bytes).unwrap_or([0; N])
}

fn less_than<const N: usize>(a: &Limbs<N>, b: &Limbs<N>) -> bool {
    sub_limbs(a, b).1 == 1
}

fn is_zero_limbs<const N: usize>(a: &Limbs<N>) -> bool {
    a.iter().fold(0, |acc, w| acc | w) == 0
}

pub struct Field<const N: usize> {
    p: Limbs<N>,
    n0: u64,
    one: Limbs<N>,
    r2: Limbs<N>,
}

impl<const N: usize> Field<N> {
    fn new(p: Limbs<N>) -> Self {
        let inv = (0..6).fold(1u64, |inv, _| {
            inv.wrapping_mul(2u64.wrapping_sub(p[0].wrapping_mul(inv)))
        });
        let one = sub_limbs(&[0u64; N], &p).0;
        let mut field = Self {
            p,
            n0: inv.wrapping_neg(),
            one,
            r2: one,
        };
        field.r2 = (0..64 * N).fold(one, |acc, _| field.add(&acc, &acc));
        field
    }

    #[must_use]
    pub fn add(&self, a: &Limbs<N>, b: &Limbs<N>) -> Limbs<N> {
        let (sum, carry) = add_limbs(a, b);
        let (reduced, borrow) = sub_limbs(&sum, &self.p);
        select(&sum, &reduced, mask_u64(carry == 1 || borrow == 0))
    }

    #[must_use]
    pub fn sub(&self, a: &Limbs<N>, b: &Limbs<N>) -> Limbs<N> {
        let (diff, borrow) = sub_limbs(a, b);
        let masked = self.p.map(|w| w & mask_u64(borrow == 1));
        add_limbs(&diff, &masked).0
    }

    #[must_use]
    pub fn mul(&self, a: &Limbs<N>, b: &Limbs<N>) -> Limbs<N> {
        let mut t = [0u64; N];
        let mut t_hi = 0u64;
        for &bi in b {
            let mut carry = 0;
            for j in 0..N {
                (t[j], carry) = mac(t[j], a[j], bi, carry);
            }
            let (sum, top) = adc(t_hi, carry, 0);
            let m = t[0].wrapping_mul(self.n0);
            let (_, mut carry) = mac(t[0], m, self.p[0], 0);
            for j in 1..N {
                (t[j - 1], carry) = mac(t[j], m, self.p[j], carry);
            }
            let (low, c) = adc(sum, carry, 0);
            t[N - 1] = low;
            t_hi = top + c;
        }
        let (reduced, borrow) = sub_limbs(&t, &self.p);
        select(&t, &reduced, mask_u64(t_hi == 1 || borrow == 0))
    }

    #[must_use]
    pub fn square(&self, a: &Limbs<N>) -> Limbs<N> {
        self.mul(a, a)
    }

    #[must_use]
    pub fn to_mont(&self, a: &Limbs<N>) -> Limbs<N> {
        self.mul(a, &self.r2)
    }

    #[must_use]
    pub fn from_mont(&self, a: &Limbs<N>) -> Limbs<N> {
        let mut one = [0u64; N];
        one[0] = 1;
        self.mul(a, &one)
    }

    #[must_use]
    pub fn invert(&self, a: &Limbs<N>) -> Limbs<N> {
        let mut two = [0u64; N];
        two[0] = 2;
        let exponent = sub_limbs(&self.p, &two).0;
        let mut acc = self.one;
        for word in exponent.iter().rev() {
            for bit in (0..64).rev() {
                acc = self.square(&acc);
                if (word >> bit) & 1 == 1 {
                    acc = self.mul(&acc, a);
                }
            }
        }
        acc
    }

    #[must_use]
    pub fn decode(&self, bytes: &[u8]) -> Option<Limbs<N>> {
        let limbs = limbs_from_be(bytes)?;
        less_than(&limbs, &self.p).then(|| self.to_mont(&limbs))
    }

    #[must_use]
    pub fn encode(&self, a: &Limbs<N>) -> Vec<u8> {
        limbs_to_be(&self.from_mont(a))
    }
}

#[derive(Clone, Copy)]
pub struct Point<const N: usize> {
    x: Limbs<N>,
    y: Limbs<N>,
    z: Limbs<N>,
}

pub struct Curve<const N: usize> {
    field: Field<N>,
    b: Limbs<N>,
    generator: Point<N>,
    order: Limbs<N>,
}

impl<const N: usize> Curve<N> {
    fn new(p: &str, b: &str, gx: &str, gy: &str, order: &str) -> Self {
        let field = Field::new(limbs_from_hex(p));
        let b = field.to_mont(&limbs_from_hex(b));
        let generator = Point {
            x: field.to_mont(&limbs_from_hex(gx)),
            y: field.to_mont(&limbs_from_hex(gy)),
            z: field.one,
        };
        Self {
            field,
            b,
            generator,
            order: limbs_from_hex(order),
        }
    }

    #[must_use]
    pub fn scalar_len(&self) -> usize {
        N * 8
    }

    fn identity(&self) -> Point<N> {
        Point {
            x: [0; N],
            y: self.field.one,
            z: [0; N],
        }
    }

    #[must_use]
    pub fn generator(&self) -> Point<N> {
        self.generator
    }

    #[must_use]
    pub fn add(&self, p: &Point<N>, q: &Point<N>) -> Point<N> {
        let f = &self.field;
        let (x1, y1, z1) = (&p.x, &p.y, &p.z);
        let (x2, y2, z2) = (&q.x, &q.y, &q.z);
        let mut t0 = f.mul(x1, x2);
        let mut t1 = f.mul(y1, y2);
        let mut t2 = f.mul(z1, z2);
        let mut t3 = f.add(x1, y1);
        let mut t4 = f.add(x2, y2);
        t3 = f.mul(&t3, &t4);
        t4 = f.add(&t0, &t1);
        t3 = f.sub(&t3, &t4);
        t4 = f.add(y1, z1);
        let mut x3 = f.add(y2, z2);
        t4 = f.mul(&t4, &x3);
        x3 = f.add(&t1, &t2);
        t4 = f.sub(&t4, &x3);
        x3 = f.add(x1, z1);
        let mut y3 = f.add(x2, z2);
        x3 = f.mul(&x3, &y3);
        y3 = f.add(&t0, &t2);
        y3 = f.sub(&x3, &y3);
        let mut z3 = f.mul(&self.b, &t2);
        x3 = f.sub(&y3, &z3);
        z3 = f.add(&x3, &x3);
        x3 = f.add(&x3, &z3);
        z3 = f.sub(&t1, &x3);
        x3 = f.add(&t1, &x3);
        y3 = f.mul(&self.b, &y3);
        t1 = f.add(&t2, &t2);
        t2 = f.add(&t1, &t2);
        y3 = f.sub(&y3, &t2);
        y3 = f.sub(&y3, &t0);
        t1 = f.add(&y3, &y3);
        y3 = f.add(&t1, &y3);
        t1 = f.add(&t0, &t0);
        t0 = f.add(&t1, &t0);
        t0 = f.sub(&t0, &t2);
        t1 = f.mul(&t4, &y3);
        t2 = f.mul(&t0, &y3);
        y3 = f.mul(&x3, &z3);
        y3 = f.add(&y3, &t2);
        x3 = f.mul(&x3, &t3);
        x3 = f.sub(&x3, &t1);
        z3 = f.mul(&z3, &t4);
        t1 = f.mul(&t3, &t0);
        z3 = f.add(&z3, &t1);
        Point {
            x: x3,
            y: y3,
            z: z3,
        }
    }

    fn select_point(a: &Point<N>, b: &Point<N>, choose_b: u64) -> Point<N> {
        Point {
            x: select(&a.x, &b.x, choose_b),
            y: select(&a.y, &b.y, choose_b),
            z: select(&a.z, &b.z, choose_b),
        }
    }

    #[must_use]
    pub fn mul(&self, point: &Point<N>, scalar: &[u8]) -> Point<N> {
        let mut table = [self.identity(); 16];
        for i in 1..16 {
            table[i] = self.add(&table[i - 1], point);
        }
        let nibbles = scalar.iter().flat_map(|byte| [byte >> 4, byte & 0x0f]);
        nibbles.fold(self.identity(), |acc, nibble| {
            let doubled = (0..4).fold(acc, |a, _| self.add(&a, &a));
            let chosen = table
                .iter()
                .enumerate()
                .fold(self.identity(), |chosen, (i, entry)| {
                    Self::select_point(&chosen, entry, mask_u64(i == usize::from(nibble)))
                });
            self.add(&doubled, &chosen)
        })
    }

    #[must_use]
    pub fn affine_x(&self, point: &Point<N>) -> Option<Vec<u8>> {
        self.to_affine(point).map(|(x, _)| x)
    }

    #[must_use]
    pub fn to_affine(&self, point: &Point<N>) -> Option<(Vec<u8>, Vec<u8>)> {
        let f = &self.field;
        if is_zero_limbs(&f.from_mont(&point.z)) {
            return None;
        }
        let z_inv = f.invert(&point.z);
        Some((
            f.encode(&f.mul(&point.x, &z_inv)),
            f.encode(&f.mul(&point.y, &z_inv)),
        ))
    }

    #[must_use]
    pub fn encode_uncompressed(&self, point: &Point<N>) -> Option<Vec<u8>> {
        let (x, y) = self.to_affine(point)?;
        Some([vec![0x04], x, y].concat())
    }

    #[must_use]
    pub fn decode_uncompressed(&self, bytes: &[u8]) -> Option<Point<N>> {
        let len = N * 8;
        if bytes.len() != 1 + 2 * len || bytes[0] != 0x04 {
            return None;
        }
        let f = &self.field;
        let x = f.decode(&bytes[1..=len])?;
        let y = f.decode(&bytes[1 + len..])?;
        let x3 = f.mul(&f.square(&x), &x);
        let three_x = f.add(&f.add(&x, &x), &x);
        let rhs = f.add(&f.sub(&x3, &three_x), &self.b);
        let lhs = f.square(&y);
        (f.from_mont(&lhs) == f.from_mont(&rhs)).then_some(Point { x, y, z: f.one })
    }

    #[must_use]
    pub fn is_valid_scalar(&self, scalar: &[u8]) -> bool {
        limbs_from_be::<N>(scalar).is_some_and(|s| !is_zero_limbs(&s) && less_than(&s, &self.order))
    }

    #[must_use]
    pub fn order_be(&self) -> Vec<u8> {
        limbs_to_be(&self.order)
    }
}

pub fn p256() -> &'static Curve<4> {
    static CURVE: OnceLock<Curve<4>> = OnceLock::new();
    CURVE.get_or_init(|| {
        Curve::new(
            "ffffffff00000001000000000000000000000000ffffffffffffffffffffffff",
            "5ac635d8aa3a93e7b3ebbd55769886bc651d06b0cc53b0f63bce3c3e27d2604b",
            "6b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c296",
            "4fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5",
            "ffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551",
        )
    })
}

pub fn p384() -> &'static Curve<6> {
    static CURVE: OnceLock<Curve<6>> = OnceLock::new();
    CURVE.get_or_init(|| {
        Curve::new(
            "fffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffeffffffff0000000000000000ffffffff",
            "b3312fa7e23ee7e4988e056be3f82d19181d9c6efe8141120314088f5013875ac656398d8a2ed19d2a85c8edd3ec2aef",
            "aa87ca22be8b05378eb1c71ef320ad746e1d3b628ba79b9859f741e082542a385502f25dbf55296c3a545e3872760ab7",
            "3617de4a96262c6f5d9e98bf9292dc29f8f41dbd289a147ce9da3113b5f0b8c00a60b1ce1d7e819d7a431d7c90ea0e5f",
            "ffffffffffffffffffffffffffffffffffffffffffffffffc7634d81f4372ddf581a0db248b0a77aecec196accc52973",
        )
    })
}
