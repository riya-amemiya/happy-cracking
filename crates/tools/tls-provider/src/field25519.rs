const MASK: u64 = (1 << 51) - 1;

#[derive(Clone, Copy, Debug)]
pub struct Fe([u64; 5]);

impl Fe {
    pub const ZERO: Self = Self([0; 5]);
    pub const ONE: Self = Self([1, 0, 0, 0, 0]);

    #[must_use]
    pub fn from_u64(value: u64) -> Self {
        Self([value & MASK, value >> 51, 0, 0, 0])
    }

    #[must_use]
    pub fn from_bytes(bytes: &[u8; 32]) -> Self {
        let word = |i: usize| {
            let mut buf = [0u8; 8];
            buf.copy_from_slice(&bytes[i * 8..i * 8 + 8]);
            u64::from_le_bytes(buf)
        };
        let (w0, w1, w2, w3) = (word(0), word(1), word(2), word(3));
        Self([
            w0 & MASK,
            ((w0 >> 51) | (w1 << 13)) & MASK,
            ((w1 >> 38) | (w2 << 26)) & MASK,
            ((w2 >> 25) | (w3 << 39)) & MASK,
            (w3 >> 12) & MASK,
        ])
    }

    #[must_use]
    pub fn to_bytes(&self) -> [u8; 32] {
        let mut l = carry(self.0);
        let mut q = (l[0] + 19) >> 51;
        q = (l[1] + q) >> 51;
        q = (l[2] + q) >> 51;
        q = (l[3] + q) >> 51;
        q = (l[4] + q) >> 51;
        l[0] += 19 * q;
        l[1] += l[0] >> 51;
        l[0] &= MASK;
        l[2] += l[1] >> 51;
        l[1] &= MASK;
        l[3] += l[2] >> 51;
        l[2] &= MASK;
        l[4] += l[3] >> 51;
        l[3] &= MASK;
        l[4] &= MASK;
        let words = [
            l[0] | (l[1] << 51),
            (l[1] >> 13) | (l[2] << 38),
            (l[2] >> 26) | (l[3] << 25),
            (l[3] >> 39) | (l[4] << 12),
        ];
        let mut out = [0u8; 32];
        for (chunk, word) in out.as_chunks_mut::<8>().0.iter_mut().zip(words) {
            chunk.copy_from_slice(&word.to_le_bytes());
        }
        out
    }

    #[must_use]
    pub fn add(&self, other: &Self) -> Self {
        let a = self.0;
        let b = other.0;
        Self(carry([
            a[0] + b[0],
            a[1] + b[1],
            a[2] + b[2],
            a[3] + b[3],
            a[4] + b[4],
        ]))
    }

    #[must_use]
    pub fn sub(&self, other: &Self) -> Self {
        let a = self.0;
        let b = other.0;
        Self(carry([
            (a[0] + 36_028_797_018_963_664) - b[0],
            (a[1] + 36_028_797_018_963_952) - b[1],
            (a[2] + 36_028_797_018_963_952) - b[2],
            (a[3] + 36_028_797_018_963_952) - b[3],
            (a[4] + 36_028_797_018_963_952) - b[4],
        ]))
    }

    #[must_use]
    pub fn neg(&self) -> Self {
        Self::ZERO.sub(self)
    }

    #[must_use]
    pub fn mul(&self, other: &Self) -> Self {
        let a = self.0.map(u128::from);
        let b = other.0.map(u128::from);
        let b1 = b[1] * 19;
        let b2 = b[2] * 19;
        let b3 = b[3] * 19;
        let b4 = b[4] * 19;
        let c0 = a[0] * b[0] + a[4] * b1 + a[3] * b2 + a[2] * b3 + a[1] * b4;
        let c1 = a[1] * b[0] + a[0] * b[1] + a[4] * b2 + a[3] * b3 + a[2] * b4;
        let c2 = a[2] * b[0] + a[1] * b[1] + a[0] * b[2] + a[4] * b3 + a[3] * b4;
        let c3 = a[3] * b[0] + a[2] * b[1] + a[1] * b[2] + a[0] * b[3] + a[4] * b4;
        let c4 = a[4] * b[0] + a[3] * b[1] + a[2] * b[2] + a[1] * b[3] + a[0] * b[4];
        reduce_wide([c0, c1, c2, c3, c4])
    }

    #[must_use]
    pub fn square(&self) -> Self {
        self.mul(self)
    }

    #[must_use]
    pub fn mul_small(&self, factor: u64) -> Self {
        let f = u128::from(factor);
        reduce_wide(self.0.map(|limb| u128::from(limb) * f))
    }

    #[must_use]
    pub fn pow2k(&self, k: u32) -> Self {
        (0..k).fold(*self, |acc, _| acc.square())
    }

    fn pow_250_0(&self) -> (Self, Self) {
        let z2 = self.square();
        let z9 = self.mul(&z2.pow2k(2));
        let z11 = z2.mul(&z9);
        let five = z9.mul(&z11.square());
        let ten = five.pow2k(5).mul(&five);
        let twenty = ten.pow2k(10).mul(&ten);
        let forty = twenty.pow2k(20).mul(&twenty);
        let fifty = forty.pow2k(10).mul(&ten);
        let hundred = fifty.pow2k(50).mul(&fifty);
        let two_hundred = hundred.pow2k(100).mul(&hundred);
        (two_hundred.pow2k(50).mul(&fifty), z11)
    }

    #[must_use]
    pub fn invert(&self) -> Self {
        let (ones, z11) = self.pow_250_0();
        ones.pow2k(5).mul(&z11)
    }

    #[must_use]
    pub fn pow_p58(&self) -> Self {
        let (ones, _) = self.pow_250_0();
        ones.pow2k(2).mul(self)
    }

    #[must_use]
    pub fn is_negative(&self) -> bool {
        self.to_bytes()[0] & 1 == 1
    }

    #[must_use]
    pub fn is_zero(&self) -> bool {
        crate::ct::eq(&self.to_bytes(), &[0u8; 32])
    }

    #[must_use]
    pub fn ct_eq(&self, other: &Self) -> bool {
        crate::ct::eq(&self.to_bytes(), &other.to_bytes())
    }

    pub fn cswap(a: &mut Self, b: &mut Self, choice: u64) {
        let mask = 0u64.wrapping_sub(choice);
        for (x, y) in a.0.iter_mut().zip(b.0.iter_mut()) {
            let t = mask & (*x ^ *y);
            *x ^= t;
            *y ^= t;
        }
    }
}

fn carry(mut l: [u64; 5]) -> [u64; 5] {
    l[1] += l[0] >> 51;
    l[0] &= MASK;
    l[2] += l[1] >> 51;
    l[1] &= MASK;
    l[3] += l[2] >> 51;
    l[2] &= MASK;
    l[4] += l[3] >> 51;
    l[3] &= MASK;
    l[0] += (l[4] >> 51) * 19;
    l[4] &= MASK;
    l[1] += l[0] >> 51;
    l[0] &= MASK;
    l
}

fn reduce_wide(mut c: [u128; 5]) -> Fe {
    c[1] += c[0] >> 51;
    c[2] += c[1] >> 51;
    c[3] += c[2] >> 51;
    c[4] += c[3] >> 51;
    let top = (c[4] >> 51) as u64;
    let limbs = [
        (c[0] as u64) & MASK,
        (c[1] as u64) & MASK,
        (c[2] as u64) & MASK,
        (c[3] as u64) & MASK,
        (c[4] as u64) & MASK,
    ];
    let mut out = limbs;
    let extra = u128::from(out[0]) + u128::from(top) * 19;
    out[0] = (extra as u64) & MASK;
    out[1] += (extra >> 51) as u64;
    Fe(carry(out))
}
