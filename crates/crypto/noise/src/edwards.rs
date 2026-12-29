use std::hint::black_box;

use crate::field::Fe;

const D: Fe = Fe::from_u64(121_665)
    .neg()
    .mul(Fe::from_u64(121_666).invert());
const D2: Fe = D.add(D);
const SQRT_M1: Fe = Fe::from_u64(2).pow_p58().square().mul(Fe::from_u64(2));

#[derive(Clone, Copy, Debug)]
pub struct Point {
    x: Fe,
    y: Fe,
    z: Fe,
    t: Fe,
}

const fn same(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0;
    let mut at = 0;
    while at < 32 {
        diff |= a[at] ^ b[at];
        at += 1;
    }
    diff == 0
}

fn mask(hit: bool) -> u64 {
    black_box(u64::from(hit)).wrapping_neg()
}

fn wipe_secret<T: Copy + Default>(secret: &mut [T]) {
    secret.fill(T::default());
    black_box(secret);
}

fn recode(scalar: &[u8; 32]) -> [i8; 64] {
    let mut digits = [0i8; 64];
    for (pair, byte) in digits.as_chunks_mut::<2>().0.iter_mut().zip(scalar) {
        *pair = [(byte & 15) as i8, (byte >> 4) as i8];
    }
    let mut carry = 0;
    for digit in &mut digits[..63] {
        *digit += carry;
        carry = (*digit + 8) >> 4;
        *digit -= carry << 4;
    }
    digits[63] += carry;
    digits
}

fn pick<const N: usize>(entries: &[[u64; N]; 8], identity: &[u64; N], digit: i8) -> [u64; N] {
    let magnitude = u64::from(digit.unsigned_abs());
    let mut out = [0u64; N];
    for (k, entry) in (1u64..).zip(entries) {
        let hit = mask(magnitude == k);
        for (limb, value) in out.iter_mut().zip(entry) {
            *limb |= hit & value;
        }
    }
    let none = mask(magnitude == 0);
    for (limb, value) in out.iter_mut().zip(identity) {
        *limb |= none & value;
    }
    out
}

const fn split<const N: usize>(limbs: &[u64; N], at: usize) -> Fe {
    Fe([
        limbs[at],
        limbs[at + 1],
        limbs[at + 2],
        limbs[at + 3],
        limbs[at + 4],
    ])
}

const fn join<const N: usize>(parts: &[Fe]) -> [u64; N] {
    let mut out = [0; N];
    let mut at = 0;
    while at < N {
        out[at] = parts[at / 5].0[at % 5];
        at += 1;
    }
    out
}

impl Point {
    pub const IDENTITY: Point = Point {
        x: Fe::ZERO,
        y: Fe::ONE,
        z: Fe::ONE,
        t: Fe::ZERO,
    };

    pub const BASE: Point =
        match Point::decompress(&Fe::from_u64(4).mul(Fe::from_u64(5).invert()).to_bytes()) {
            Some(point) => point,
            None => Point::IDENTITY,
        };

    #[must_use]
    pub const fn decompress(bytes: &[u8; 32]) -> Option<Point> {
        let sign = bytes[31] >> 7;
        let mut encoded = *bytes;
        encoded[31] &= 0x7f;
        let y = Fe::from_bytes(&encoded);
        if !same(&y.to_bytes(), &encoded) {
            return None;
        }
        let yy = y.square();
        let u = yy.sub(Fe::ONE);
        let v = D.mul(yy).add(Fe::ONE);
        let v3 = v.square().mul(v);
        let v7 = v3.square().mul(v);
        let candidate = u.mul(v3).mul(u.mul(v7).pow_p58());
        let check = v.mul(candidate.square());
        let root = if check.equals(u) {
            candidate
        } else if check.equals(u.neg()) {
            candidate.mul(SQRT_M1)
        } else {
            return None;
        };
        if root.is_zero() && sign == 1 {
            return None;
        }
        let x = if root.is_negative() == (sign == 1) {
            root
        } else {
            root.neg()
        };
        Some(Point {
            x,
            y,
            z: Fe::ONE,
            t: x.mul(y),
        })
    }

    #[must_use]
    pub fn compress(&self) -> [u8; 32] {
        let z = self.z.invert();
        let x = self.x.mul(z);
        let mut out = self.y.mul(z).to_bytes();
        out[31] |= u8::from(x.is_negative()) << 7;
        out
    }

    #[must_use]
    pub fn to_montgomery(&self) -> [u8; 32] {
        self.z
            .add_lazy(self.y)
            .mul(self.z.sub(self.y).invert())
            .to_bytes()
    }

    const fn completed(x: Fe, y: Fe, z: Fe, t: Fe) -> Point {
        Point {
            x: x.mul(t),
            y: y.mul(z),
            z: z.mul(t),
            t: x.mul(y),
        }
    }

    #[must_use]
    pub const fn neg(&self) -> Point {
        Point {
            x: self.x.neg(),
            y: self.y,
            z: self.z,
            t: self.t.neg(),
        }
    }

    #[must_use]
    pub const fn double(&self) -> Point {
        let xx = self.x.square();
        let yy = self.y.square();
        let zz = self.z.square();
        let sum = self.x.add_lazy(self.y).square();
        let y = yy.add_lazy(xx);
        let z = yy.sub(xx);
        Point::completed(sum.sub(y), y, z, zz.add_lazy(zz).sub(z))
    }

    #[must_use]
    pub const fn add(&self, other: &Point) -> Point {
        let a = self.y.sub(self.x).mul(other.y.sub(other.x));
        let b = self.y.add_lazy(self.x).mul(other.y.add_lazy(other.x));
        let c = self.t.mul(D2).mul(other.t);
        let d = self.z.mul(other.z);
        let d = d.add_lazy(d);
        Point::completed(b.sub(a), b.add_lazy(a), d.add_lazy(c), d.sub(c))
    }

    fn add_affine(&self, entry: &[u64; 15]) -> Point {
        let a = self.y.add_lazy(self.x).mul(split(entry, 0));
        let b = self.y.sub(self.x).mul(split(entry, 5));
        let c = split(entry, 10).mul(self.t);
        let d = self.z.add_lazy(self.z);
        Point::completed(a.sub(b), a.add_lazy(b), d.add_lazy(c), d.sub(c))
    }

    fn add_cached(&self, entry: &[u64; 20]) -> Point {
        let a = self.y.add_lazy(self.x).mul(split(entry, 0));
        let b = self.y.sub(self.x).mul(split(entry, 5));
        let c = split(entry, 15).mul(self.t);
        let d = self.z.mul(split(entry, 10));
        let d = d.add_lazy(d);
        Point::completed(a.sub(b), a.add_lazy(b), d.add_lazy(c), d.sub(c))
    }

    const fn affine(&self) -> [u64; 15] {
        let z = self.z.invert();
        let x = self.x.mul(z);
        let y = self.y.mul(z);
        join(&[y.add(x), y.sub(x), x.mul(y).mul(D2)])
    }

    fn cached(&self) -> [u64; 20] {
        join(&[
            self.y.add(self.x),
            self.y.sub(self.x),
            self.z,
            self.t.mul(D2),
        ])
    }

    #[must_use]
    pub fn mul(&self, scalar: &[u8; 32]) -> Point {
        let mut digits = recode(scalar);
        let top = (digits[63] + 8) >> 4;
        let mut entries = [[0u64; 20]; 8];
        let mut multiple = *self;
        for entry in &mut entries {
            *entry = multiple.cached();
            multiple = multiple.add(self);
        }
        let identity = join(&[Fe::ONE, Fe::ONE, Fe::ONE, Fe::ZERO]);
        let mut h = Point::IDENTITY.add_cached(&pick(&entries, &identity, top));
        for (step, &digit) in digits.iter().rev().enumerate() {
            let digit = if step == 0 { digit - (top << 4) } else { digit };
            h = h.double().double().double().double();
            h = h.add_cached(&signed_cached(pick(&entries, &identity, digit), digit));
        }
        wipe_secret(&mut digits);
        h
    }

    #[must_use]
    pub fn mul_base(scalar: &[u8; 32]) -> Point {
        let mut low = *scalar;
        low[31] &= 0x7f;
        let mut correction = join(&[Fe::ONE, Fe::ONE, Fe::ZERO]);
        for (limb, value) in correction.iter_mut().zip(TOP) {
            *limb ^= mask(scalar[31] >> 7 == 1) & (*limb ^ value);
        }
        let point = comb(&low).add_affine(&correction);
        wipe_secret(&mut low);
        point
    }
}

fn signed_cached(entry: [u64; 20], digit: i8) -> [u64; 20] {
    let mut plus = split(&entry, 0);
    let mut minus = split(&entry, 5);
    let mut t = split(&entry, 15);
    let negative = u64::from(digit < 0);
    Fe::swap(&mut plus, &mut minus, negative);
    t.assign(&t.neg(), negative);
    join(&[plus, minus, split(&entry, 10), t])
}

fn signed_affine(entry: [u64; 15], digit: i8) -> [u64; 15] {
    let mut plus = split(&entry, 0);
    let mut minus = split(&entry, 5);
    let mut t = split(&entry, 10);
    let negative = u64::from(digit < 0);
    Fe::swap(&mut plus, &mut minus, negative);
    t.assign(&t.neg(), negative);
    join(&[plus, minus, t])
}

static TABLE: [[[u64; 15]; 8]; 32] = {
    let mut table = [[[0; 15]; 8]; 32];
    let mut at = 0;
    while at < 32 {
        table[at] = row(BASES[at]);
        at += 1;
    }
    table
};

const BASES: [Point; 32] = {
    let mut bases = [Point::IDENTITY; 32];
    let mut base = Point::BASE;
    let mut at = 0;
    while at < 32 {
        bases[at] = base;
        let mut k = 0;
        while k < 8 {
            base = base.double();
            k += 1;
        }
        at += 1;
    }
    bases
};

const TOP: [u64; 15] = {
    let mut point = BASES[31];
    let mut k = 0;
    while k < 7 {
        point = point.double();
        k += 1;
    }
    point.affine()
};

const fn row(base: Point) -> [[u64; 15]; 8] {
    let mut points = [Point::IDENTITY; 8];
    let mut multiple = base;
    let mut at = 0;
    while at < 8 {
        points[at] = multiple;
        multiple = multiple.add(&base);
        at += 1;
    }
    let mut prefix = [Fe::ONE; 8];
    let mut running = Fe::ONE;
    let mut at = 0;
    while at < 8 {
        prefix[at] = running;
        running = running.mul(points[at].z);
        at += 1;
    }
    let mut inverse = running.invert();
    let mut out = [[0; 15]; 8];
    let mut at = 8;
    while at > 0 {
        at -= 1;
        let z = inverse.mul(prefix[at]);
        inverse = inverse.mul(points[at].z);
        let x = points[at].x.mul(z);
        let y = points[at].y.mul(z);
        out[at] = join(&[y.add(x), y.sub(x), x.mul(y).mul(D2)]);
    }
    out
}

pub(crate) fn comb(scalar: &[u8; 32]) -> Point {
    let mut digits = recode(scalar);
    let identity = join(&[Fe::ONE, Fe::ONE, Fe::ZERO]);
    let pairs = digits.as_chunks::<2>().0;
    let mut h = Point::IDENTITY;
    for (row, pair) in TABLE.iter().zip(pairs) {
        h = h.add_affine(&signed_affine(pick(row, &identity, pair[1]), pair[1]));
    }
    h = h.double().double().double().double();
    for (row, pair) in TABLE.iter().zip(pairs) {
        h = h.add_affine(&signed_affine(pick(row, &identity, pair[0]), pair[0]));
    }
    wipe_secret(&mut digits);
    h
}

#[cfg(test)]
mod tests {
    use super::wipe_secret;

    #[test]
    fn wipe_secret_overwrites_bytes() {
        let mut digits = [0xA5u8 as i8; 32];
        wipe_secret(&mut digits);
        assert_eq!(digits, [0; 32]);
    }

    #[test]
    fn wipe_secret_overwrites_a_recode() {
        let mut digits = [0x5Ai8; 64];
        wipe_secret(&mut digits);
        assert!(digits.iter().all(|&digit| digit == 0));
    }

    #[test]
    fn wipe_secret_overwrites_a_filled_key() {
        let mut bytes = [0x5Au8; 32];
        wipe_secret(&mut bytes);
        assert!(bytes.iter().all(|&byte| byte == 0));
    }

    #[test]
    fn comb_keeps_its_montgomery_u() {
        let mut scalar = [0xA5u8; 32];
        scalar[0] &= 0xf8;
        scalar[31] &= 0x7f;
        scalar[31] |= 0x40;
        assert_eq!(
            super::comb(&scalar).to_montgomery(),
            crate::x25519::x25519(&scalar, &crate::x25519::BASE_POINT)
        );
        assert_eq!(scalar[0], 0xA5 & 0xf8);
    }

    #[test]
    fn mul_base_keeps_its_point() {
        let mut scalar = [0xA5u8; 32];
        scalar[31] |= 0x80;
        assert_eq!(
            super::Point::mul_base(&scalar).compress(),
            super::Point::BASE.mul(&scalar).compress()
        );
        assert_eq!(scalar[31], 0xA5 | 0x80);
    }
}
