const MASK: u32 = 0x03ff_ffff;

pub struct Poly1305 {
    r: [u32; 5],
    s: [u32; 4],
    h: [u32; 5],
    pad: [u32; 4],
}

fn le32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

impl Poly1305 {
    #[must_use]
    pub fn new(key: &[u8; 32]) -> Self {
        let r = [
            le32(key, 0) & 0x03ff_ffff,
            (le32(key, 3) >> 2) & 0x03ff_ff03,
            (le32(key, 6) >> 4) & 0x03ff_c0ff,
            (le32(key, 9) >> 6) & 0x03f0_3fff,
            (le32(key, 12) >> 8) & 0x000f_ffff,
        ];
        Self {
            r,
            s: [r[1] * 5, r[2] * 5, r[3] * 5, r[4] * 5],
            h: [0; 5],
            pad: [le32(key, 16), le32(key, 20), le32(key, 24), le32(key, 28)],
        }
    }

    fn block(&mut self, m: &[u8; 16], hibit: u32) {
        let [r0, r1, r2, r3, r4] = self.r.map(u64::from);
        let [s1, s2, s3, s4] = self.s.map(u64::from);
        let h0 = u64::from(self.h[0] + (le32(m, 0) & MASK));
        let h1 = u64::from(self.h[1] + ((le32(m, 3) >> 2) & MASK));
        let h2 = u64::from(self.h[2] + ((le32(m, 6) >> 4) & MASK));
        let h3 = u64::from(self.h[3] + ((le32(m, 9) >> 6) & MASK));
        let h4 = u64::from(self.h[4] + ((le32(m, 12) >> 8) | hibit));
        let d0 = h0 * r0 + h1 * s4 + h2 * s3 + h3 * s2 + h4 * s1;
        let mut d1 = h0 * r1 + h1 * r0 + h2 * s4 + h3 * s3 + h4 * s2;
        let mut d2 = h0 * r2 + h1 * r1 + h2 * r0 + h3 * s4 + h4 * s3;
        let mut d3 = h0 * r3 + h1 * r2 + h2 * r1 + h3 * r0 + h4 * s4;
        let mut d4 = h0 * r4 + h1 * r3 + h2 * r2 + h3 * r1 + h4 * r0;
        d1 += d0 >> 26;
        d2 += d1 >> 26;
        d3 += d2 >> 26;
        d4 += d3 >> 26;
        let mut n0 = (d0 as u32) & MASK;
        let mut n1 = (d1 as u32) & MASK;
        n0 += ((d4 >> 26) as u32) * 5;
        n1 += n0 >> 26;
        n0 &= MASK;
        self.h = [
            n0,
            n1,
            (d2 as u32) & MASK,
            (d3 as u32) & MASK,
            (d4 as u32) & MASK,
        ];
    }

    pub fn update_padded(&mut self, data: &[u8]) {
        let (blocks, rest) = data.as_chunks::<16>();
        for block in blocks {
            self.block(block, 1 << 24);
        }
        if !rest.is_empty() {
            let mut m = [0u8; 16];
            m[..rest.len()].copy_from_slice(rest);
            self.block(&m, 1 << 24);
        }
    }

    pub fn update_final_partial(&mut self, data: &[u8]) {
        let (blocks, rest) = data.as_chunks::<16>();
        for block in blocks {
            self.block(block, 1 << 24);
        }
        if !rest.is_empty() {
            let mut m = [0u8; 16];
            m[..rest.len()].copy_from_slice(rest);
            m[rest.len()] = 1;
            self.block(&m, 0);
        }
    }

    #[must_use]
    pub fn finalize(self) -> [u8; 16] {
        let [mut h0, mut h1, mut h2, mut h3, mut h4] = self.h;
        let mut c = h1 >> 26;
        h1 &= MASK;
        h2 += c;
        c = h2 >> 26;
        h2 &= MASK;
        h3 += c;
        c = h3 >> 26;
        h3 &= MASK;
        h4 += c;
        c = h4 >> 26;
        h4 &= MASK;
        h0 += c * 5;
        c = h0 >> 26;
        h0 &= MASK;
        h1 += c;

        let mut g0 = h0 + 5;
        c = g0 >> 26;
        g0 &= MASK;
        let mut g1 = h1 + c;
        c = g1 >> 26;
        g1 &= MASK;
        let mut g2 = h2 + c;
        c = g2 >> 26;
        g2 &= MASK;
        let mut g3 = h3 + c;
        c = g3 >> 26;
        g3 &= MASK;
        let g4 = (h4 + c).wrapping_sub(1 << 26);

        let use_g = (g4 >> 31).wrapping_sub(1);
        let use_h = !use_g;
        h0 = (h0 & use_h) | (g0 & use_g);
        h1 = (h1 & use_h) | (g1 & use_g);
        h2 = (h2 & use_h) | (g2 & use_g);
        h3 = (h3 & use_h) | (g3 & use_g);
        h4 = (h4 & use_h) | (g4 & use_g);

        let words = [
            h0 | (h1 << 26),
            (h1 >> 6) | (h2 << 20),
            (h2 >> 12) | (h3 << 14),
            (h3 >> 18) | (h4 << 8),
        ];
        let mut out = [0u8; 16];
        let mut f = 0u64;
        for ((chunk, word), pad) in out
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(words)
            .zip(self.pad)
        {
            f = u64::from(word) + u64::from(pad) + (f >> 32);
            chunk.copy_from_slice(&(f as u32).to_le_bytes());
        }
        out
    }
}

#[must_use]
pub fn mac(key: &[u8; 32], message: &[u8]) -> [u8; 16] {
    let mut poly = Poly1305::new(key);
    poly.update_final_partial(message);
    poly.finalize()
}
