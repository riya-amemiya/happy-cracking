const M44: u64 = (1 << 44) - 1;
const M42: u64 = (1 << 42) - 1;
const M26: u32 = (1 << 26) - 1;
const LANES: usize = 16;
const GROUP: usize = 16 * LANES;
const WIDE: usize = if cfg!(target_arch = "aarch64") {
    16 * GROUP
} else {
    4 * GROUP
};

type Wide = [u64; 3];
type Narrow = [u32; 5];

fn split_words(block: &[u8; 16]) -> (u64, u64) {
    let (words, _) = block.as_chunks::<8>();
    (u64::from_le_bytes(words[0]), u64::from_le_bytes(words[1]))
}

fn wide_block(block: &[u8; 16], high: u64) -> Wide {
    let (t0, t1) = split_words(block);
    [
        t0 & M44,
        ((t0 >> 44) | (t1 << 20)) & M44,
        ((t1 >> 24) & M42) | high,
    ]
}

fn product(a: Wide, b: Wide) -> [u128; 3] {
    let s1 = u128::from(b[1] * 20);
    let s2 = u128::from(b[2] * 20);
    let [a0, a1, a2] = a.map(u128::from);
    let [b0, b1, b2] = b.map(u128::from);
    [
        a0 * b0 + a1 * s2 + a2 * s1,
        a0 * b1 + a1 * b0 + a2 * s2,
        a0 * b2 + a1 * b1 + a2 * b0,
    ]
}

fn carry(d: [u128; 3]) -> Wide {
    let [d0, d1, d2] = d;
    let d1 = d1 + (d0 >> 44);
    let d2 = d2 + (d1 >> 44);
    let h0 = (d0 as u64 & M44) + (d2 >> 42) as u64 * 5;
    [h0 & M44, (d1 as u64 & M44) + (h0 >> 44), d2 as u64 & M42]
}

fn sum(a: [u128; 3], b: [u128; 3]) -> [u128; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn plus(a: Wide, b: Wide) -> Wide {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn settle(h: Wide) -> Wide {
    let [h0, h1, h2] = h;
    let h1 = h1 + (h0 >> 44);
    let h2 = h2 + (h1 >> 44);
    let h0 = (h0 & M44) + (h2 >> 42) * 5;
    let h1 = (h1 & M44) + (h0 >> 44);
    [h0 & M44, h1, h2 & M42]
}

fn narrow_block(block: &[u8; 16]) -> Narrow {
    let (words, _) = block.as_chunks::<4>();
    let w = [0, 1, 2, 3].map(|i| u32::from_le_bytes(words[i]));
    [
        w[0] & M26,
        ((w[0] >> 26) | (w[1] << 6)) & M26,
        ((w[1] >> 20) | (w[2] << 12)) & M26,
        ((w[2] >> 14) | (w[3] << 18)) & M26,
        (w[3] >> 8) | (1 << 24),
    ]
}

fn multiply(h: Narrow, r: Narrow) -> Narrow {
    let m = |a: u32, b: u32| u64::from(a) * u64::from(b);
    let s = [r[1] * 5, r[2] * 5, r[3] * 5, r[4] * 5];
    let d0 = m(h[0], r[0]) + m(h[1], s[3]) + m(h[2], s[2]) + m(h[3], s[1]) + m(h[4], s[0]);
    let d1 = m(h[0], r[1]) + m(h[1], r[0]) + m(h[2], s[3]) + m(h[3], s[2]) + m(h[4], s[1]);
    let d2 = m(h[0], r[2]) + m(h[1], r[1]) + m(h[2], r[0]) + m(h[3], s[3]) + m(h[4], s[2]);
    let d3 = m(h[0], r[3]) + m(h[1], r[2]) + m(h[2], r[1]) + m(h[3], r[0]) + m(h[4], s[3]);
    let d4 = m(h[0], r[4]) + m(h[1], r[3]) + m(h[2], r[2]) + m(h[3], r[1]) + m(h[4], r[0]);
    let mask = u64::from(M26);
    let d1 = d1 + (d0 >> 26);
    let d2 = d2 + (d1 >> 26);
    let d3 = d3 + (d2 >> 26);
    let d4 = d4 + (d3 >> 26);
    let h0 = (d0 & mask) + (d4 >> 26) * 5;
    let h1 = (d1 & mask) + (h0 >> 26);
    [
        (h0 & mask) as u32,
        h1 as u32,
        (d2 & mask) as u32,
        (d3 & mask) as u32,
        (d4 & mask) as u32,
    ]
}

fn to_narrow(h: Wide) -> Narrow {
    let [a0, a1, a2] = settle(settle(h));
    [
        (a0 as u32) & M26,
        ((a0 >> 26) | (a1 << 18)) as u32 & M26,
        (a1 >> 8) as u32 & M26,
        ((a1 >> 34) | (a2 << 10)) as u32 & M26,
        (a2 >> 16) as u32,
    ]
}

fn to_wide(n: Narrow) -> Wide {
    let [l0, l1, l2, l3, l4] = n.map(u64::from);
    let d = [l0 + (l1 << 26), (l2 << 8) + (l3 << 34), l4 << 16];
    let a1 = d[1] + (d[0] >> 44);
    let a2 = d[2] + (a1 >> 44);
    settle([d[0] & M44, a1 & M44, a2])
}

#[inline(never)]
fn lanes(state: &mut [[u32; LANES]; 5], groups: &[[u8; GROUP]], r: Narrow) {
    let mut lanes = *state;
    for group in groups {
        let (blocks, _) = group.as_chunks::<16>();
        for (lane, block) in blocks.iter().enumerate() {
            let h = [
                lanes[0][lane],
                lanes[1][lane],
                lanes[2][lane],
                lanes[3][lane],
                lanes[4][lane],
            ];
            let product = multiply(h, r);
            let block = narrow_block(block);
            for ((row, limb), add) in lanes.iter_mut().zip(product).zip(block) {
                row[lane] = limb + add;
            }
        }
    }
    *state = lanes;
}

#[derive(Clone)]
pub struct Poly1305 {
    r: [Wide; 4],
    h: Wide,
    pad: [u64; 2],
}

impl Poly1305 {
    #[must_use]
    pub fn new(key: &[u8; 32]) -> Poly1305 {
        let (words, _) = key.as_chunks::<8>();
        let [t0, t1, s0, s1] = [0, 1, 2, 3].map(|i| u64::from_le_bytes(words[i]));
        let r1 = [
            t0 & 0xffc_0fff_ffff,
            ((t0 >> 44) | (t1 << 20)) & 0xfff_ffc0_ffff,
            (t1 >> 24) & 0x00f_ffff_fc0f,
        ];
        let r2 = carry(product(r1, r1));
        let r3 = carry(product(r2, r1));
        let r4 = carry(product(r3, r1));
        Poly1305 {
            r: [r1, r2, r3, r4],
            h: [0; 3],
            pad: [s0, s1],
        }
    }

    #[inline(never)]
    fn wide<'a>(&mut self, data: &'a [u8]) -> &'a [u8] {
        let (groups, rest) = data.as_chunks::<GROUP>();
        let Some((first, others)) = groups.split_first() else {
            return rest;
        };
        let r4 = to_narrow(self.r[3]);
        let r8 = multiply(r4, r4);
        let stride = multiply(r8, r8);
        let mut state = [[0; LANES]; 5];
        for (lane, block) in first.as_chunks::<16>().0.iter().enumerate() {
            for (row, limb) in state.iter_mut().zip(narrow_block(block)) {
                row[lane] = limb;
            }
        }
        for (row, limb) in state.iter_mut().zip(to_narrow(self.h)) {
            row[0] += limb;
        }
        lanes(&mut state, others, stride);
        self.h = (0..LANES).fold([0; 3], |h, lane| {
            let part = state.map(|row| row[lane]);
            carry(product(
                plus(h, to_wide(multiply(part, [1, 0, 0, 0, 0]))),
                self.r[0],
            ))
        });
        rest
    }

    fn absorb(&mut self, data: &[u8]) -> Option<[u8; 16]> {
        let data = if (cfg!(target_feature = "avx2") || cfg!(target_arch = "aarch64"))
            && data.len() >= WIDE
        {
            self.wide(data)
        } else {
            data
        };
        let [r1, r2, r3, r4] = self.r;
        let high = 1 << 40;
        let mut h = self.h;
        let (quads, rest) = data.as_chunks::<64>();
        for quad in quads {
            let (m, _) = quad.as_chunks::<16>();
            h = carry(sum(
                sum(
                    product(plus(h, wide_block(&m[0], high)), r4),
                    product(wide_block(&m[1], high), r3),
                ),
                sum(
                    product(wide_block(&m[2], high), r2),
                    product(wide_block(&m[3], high), r1),
                ),
            ));
        }
        let (singles, tail) = rest.as_chunks::<16>();
        for block in singles {
            h = carry(product(plus(h, wide_block(block, high)), r1));
        }
        self.h = h;
        if tail.is_empty() {
            return None;
        }
        let mut last = [0; 16];
        last[..tail.len()].copy_from_slice(tail);
        Some(last)
    }

    fn last(&mut self, block: &[u8; 16], high: u64) {
        self.h = carry(product(plus(self.h, wide_block(block, high)), self.r[0]));
    }

    pub fn update_padded(&mut self, data: &[u8]) {
        if let Some(last) = self.absorb(data) {
            self.last(&last, 1 << 40);
        }
    }

    pub fn update_final_partial(&mut self, data: &[u8]) {
        let length = data.len() % 16;
        if let Some(mut last) = self.absorb(data) {
            last[length] = 1;
            self.last(&last, 0);
        }
    }

    #[must_use]
    pub fn finalize(self) -> [u8; 16] {
        let [h0, h1, h2] = settle(settle(self.h));
        let g0 = h0 + 5;
        let g1 = h1 + (g0 >> 44);
        let g2 = h2 + (g1 >> 44);
        let keep = (g2 >> 42).wrapping_neg();
        let h0 = (h0 & !keep) | (g0 & M44 & keep);
        let h1 = (h1 & !keep) | (g1 & M44 & keep);
        let h2 = (h2 & !keep) | (g2 & M42 & keep);
        let t0 = h0 | (h1 << 44);
        let t1 = (h1 >> 20) | (h2 << 24);
        let (t0, overflow) = t0.overflowing_add(self.pad[0]);
        let t1 = t1
            .wrapping_add(self.pad[1])
            .wrapping_add(u64::from(overflow));
        let mut out = [0; 16];
        out[..8].copy_from_slice(&t0.to_le_bytes());
        out[8..].copy_from_slice(&t1.to_le_bytes());
        out
    }
}

#[must_use]
pub fn mac(key: &[u8; 32], message: &[u8]) -> [u8; 16] {
    let mut poly = Poly1305::new(key);
    poly.update_final_partial(message);
    poly.finalize()
}
