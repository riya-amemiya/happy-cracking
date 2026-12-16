use std::hint::black_box;

const MASK: u64 = (1 << 51) - 1;

#[derive(Clone, Copy, Debug)]
pub struct Fe(pub(crate) [u64; 5]);

const fn product(a: u64, b: u64) -> u128 {
    a as u128 * b as u128
}

const fn weak(l: [u64; 5]) -> [u64; 5] {
    [
        (l[0] & MASK) + (l[4] >> 51) * 19,
        (l[1] & MASK) + (l[0] >> 51),
        (l[2] & MASK) + (l[1] >> 51),
        (l[3] & MASK) + (l[2] >> 51),
        (l[4] & MASK) + (l[3] >> 51),
    ]
}

const fn wide(c: [u128; 5]) -> Fe {
    let c1 = c[1] + (c[0] >> 51);
    let c2 = c[2] + (c1 >> 51);
    let c3 = c[3] + (c2 >> 51);
    let c4 = c[4] + (c3 >> 51);
    let l0 = (c[0] as u64 & MASK) + (c4 >> 51) as u64 * 19;
    Fe([
        l0 & MASK,
        (c1 as u64 & MASK) + (l0 >> 51),
        c2 as u64 & MASK,
        c3 as u64 & MASK,
        c4 as u64 & MASK,
    ])
}

const fn word(bytes: &[u8; 32], at: usize) -> u64 {
    u64::from_le_bytes([
        bytes[at],
        bytes[at + 1],
        bytes[at + 2],
        bytes[at + 3],
        bytes[at + 4],
        bytes[at + 5],
        bytes[at + 6],
        bytes[at + 7],
    ])
}

impl Fe {
    pub const ZERO: Fe = Fe([0; 5]);
    pub const ONE: Fe = Fe([1, 0, 0, 0, 0]);

    #[must_use]
    pub const fn from_u64(value: u64) -> Fe {
        Fe(weak([value, 0, 0, 0, 0]))
    }

    #[must_use]
    pub const fn from_bytes(bytes: &[u8; 32]) -> Fe {
        let w = [
            word(bytes, 0),
            word(bytes, 8),
            word(bytes, 16),
            word(bytes, 24),
        ];
        Fe([
            w[0] & MASK,
            ((w[0] >> 51) | (w[1] << 13)) & MASK,
            ((w[1] >> 38) | (w[2] << 26)) & MASK,
            ((w[2] >> 25) | (w[3] << 39)) & MASK,
            (w[3] >> 12) & MASK,
        ])
    }

    #[must_use]
    pub const fn to_bytes(self) -> [u8; 32] {
        let mut l = weak(weak(self.0));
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
        let mut out = [0; 32];
        let mut at = 0;
        while at < 32 {
            out[at] = (words[at / 8] >> (8 * (at % 8))) as u8;
            at += 1;
        }
        out
    }

    #[must_use]
    pub const fn reduce(self) -> Fe {
        Fe(weak(self.0))
    }

    pub(crate) const fn add_lazy(self, other: Fe) -> Fe {
        let (a, b) = (self.0, other.0);
        Fe([
            a[0] + b[0],
            a[1] + b[1],
            a[2] + b[2],
            a[3] + b[3],
            a[4] + b[4],
        ])
    }

    #[must_use]
    pub const fn add(self, other: Fe) -> Fe {
        self.add_lazy(other).reduce()
    }

    #[must_use]
    pub const fn sub(self, other: Fe) -> Fe {
        let (a, b) = (self.0, other.0);
        Fe(weak([
            (a[0] + 36_028_797_018_963_664) - b[0],
            (a[1] + 36_028_797_018_963_952) - b[1],
            (a[2] + 36_028_797_018_963_952) - b[2],
            (a[3] + 36_028_797_018_963_952) - b[3],
            (a[4] + 36_028_797_018_963_952) - b[4],
        ]))
    }

    #[must_use]
    pub const fn neg(self) -> Fe {
        Fe::ZERO.sub(self)
    }

    #[must_use]
    pub const fn mul(self, other: Fe) -> Fe {
        let (a, b) = (self.0, other.0);
        let b19 = [b[1] * 19, b[2] * 19, b[3] * 19, b[4] * 19];
        wide([
            product(a[0], b[0])
                + product(a[4], b19[0])
                + product(a[3], b19[1])
                + product(a[2], b19[2])
                + product(a[1], b19[3]),
            product(a[1], b[0])
                + product(a[0], b[1])
                + product(a[4], b19[1])
                + product(a[3], b19[2])
                + product(a[2], b19[3]),
            product(a[2], b[0])
                + product(a[1], b[1])
                + product(a[0], b[2])
                + product(a[4], b19[2])
                + product(a[3], b19[3]),
            product(a[3], b[0])
                + product(a[2], b[1])
                + product(a[1], b[2])
                + product(a[0], b[3])
                + product(a[4], b19[3]),
            product(a[4], b[0])
                + product(a[3], b[1])
                + product(a[2], b[2])
                + product(a[1], b[3])
                + product(a[0], b[4]),
        ])
    }

    #[must_use]
    pub const fn square(self) -> Fe {
        let a = self.0;
        let d0 = a[0] * 2;
        let d1 = a[1] * 2;
        let d2 = a[2] * 2;
        let a3_19 = a[3] * 19;
        let a4_19 = a[4] * 19;
        wide([
            product(a[0], a[0]) + product(d1, a4_19) + product(d2, a3_19),
            product(d0, a[1]) + product(d2, a4_19) + product(a[3], a3_19),
            product(d0, a[2]) + product(a[1], a[1]) + product(a[3] * 2, a4_19),
            product(d0, a[3]) + product(d1, a[2]) + product(a[4], a4_19),
            product(d0, a[4]) + product(d1, a[3]) + product(a[2], a[2]),
        ])
    }

    #[must_use]
    pub const fn mul_small(self, factor: u32) -> Fe {
        let a = self.0;
        let f = factor as u64;
        wide([
            product(a[0], f),
            product(a[1], f),
            product(a[2], f),
            product(a[3], f),
            product(a[4], f),
        ])
    }

    #[must_use]
    pub const fn squares(self, count: u32) -> Fe {
        let mut x = self;
        let mut i = 0;
        while i < count {
            x = x.square();
            i += 1;
        }
        x
    }

    const fn pow_250(self) -> (Fe, Fe) {
        let z2 = self.square();
        let z9 = self.mul(z2.squares(2));
        let z11 = z2.mul(z9);
        let five = z9.mul(z11.square());
        let ten = five.squares(5).mul(five);
        let twenty = ten.squares(10).mul(ten);
        let forty = twenty.squares(20).mul(twenty);
        let fifty = forty.squares(10).mul(ten);
        let hundred = fifty.squares(50).mul(fifty);
        let two_hundred = hundred.squares(100).mul(hundred);
        (two_hundred.squares(50).mul(fifty), z11)
    }

    #[must_use]
    pub const fn invert(self) -> Fe {
        let (ones, z11) = self.pow_250();
        ones.squares(5).mul(z11)
    }

    #[must_use]
    pub const fn pow_p58(self) -> Fe {
        let (ones, _) = self.pow_250();
        ones.squares(2).mul(self)
    }

    #[must_use]
    pub const fn equals(self, other: Fe) -> bool {
        let (a, b) = (self.to_bytes(), other.to_bytes());
        let mut diff = 0;
        let mut at = 0;
        while at < 32 {
            diff |= a[at] ^ b[at];
            at += 1;
        }
        diff == 0
    }

    #[must_use]
    pub const fn is_zero(self) -> bool {
        self.equals(Fe::ZERO)
    }

    #[must_use]
    pub const fn is_negative(self) -> bool {
        self.to_bytes()[0] & 1 == 1
    }

    pub fn assign(&mut self, other: &Fe, choice: u64) {
        let mask = black_box(choice).wrapping_neg();
        for (x, y) in self.0.iter_mut().zip(other.0) {
            *x ^= mask & (*x ^ y);
        }
    }

    pub fn swap(a: &mut Fe, b: &mut Fe, choice: u64) {
        let mask = black_box(choice).wrapping_neg();
        for (x, y) in a.0.iter_mut().zip(b.0.iter_mut()) {
            let t = mask & (*x ^ *y);
            *x ^= t;
            *y ^= t;
        }
    }
}
