const BLOCK: usize = 64;

pub(crate) struct Md4 {
    state: [u32; 4],
    block: [u8; BLOCK],
    filled: usize,
    length: u64,
}

impl Md4 {
    pub(crate) const fn new() -> Self {
        Self {
            state: [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476],
            block: [0; BLOCK],
            filled: 0,
            length: 0,
        }
    }

    pub(crate) fn update(&mut self, data: &[u8]) {
        self.length = self.length.wrapping_add(data.len() as u64);
        let rest = if self.filled == 0 {
            data
        } else {
            let take = (BLOCK - self.filled).min(data.len());
            self.block[self.filled..self.filled + take].copy_from_slice(&data[..take]);
            self.filled += take;
            if self.filled < BLOCK {
                return;
            }
            let block = self.block;
            self.compress(&block);
            self.filled = 0;
            &data[take..]
        };
        let (blocks, tail) = rest.as_chunks::<BLOCK>();
        for block in blocks {
            self.compress(block);
        }
        self.block[..tail.len()].copy_from_slice(tail);
        self.filled = tail.len();
    }

    pub(crate) fn finalize(mut self) -> [u8; 16] {
        let bits = self.length.wrapping_mul(8).to_le_bytes();
        let zeros = (BLOCK + 55 - self.filled) % BLOCK;
        self.update(&[0x80]);
        self.update(&[0; BLOCK][..zeros]);
        self.update(&bits);
        let mut digest = [0; 16];
        for (out, word) in digest.as_chunks_mut::<4>().0.iter_mut().zip(self.state) {
            *out = word.to_le_bytes();
        }
        digest
    }

    fn compress(&mut self, block: &[u8; BLOCK]) {
        let mut x = [0u32; 16];
        for (word, bytes) in x.iter_mut().zip(block.as_chunks::<4>().0) {
            *word = u32::from_le_bytes(*bytes);
        }
        let [mut a, mut b, mut c, mut d] = self.state;
        for i in [0, 4, 8, 12] {
            a = round1(a, b, c, d, x[i], 3);
            d = round1(d, a, b, c, x[i + 1], 7);
            c = round1(c, d, a, b, x[i + 2], 11);
            b = round1(b, c, d, a, x[i + 3], 19);
        }
        for i in [0, 1, 2, 3] {
            a = round2(a, b, c, d, x[i], 3);
            d = round2(d, a, b, c, x[i + 4], 5);
            c = round2(c, d, a, b, x[i + 8], 9);
            b = round2(b, c, d, a, x[i + 12], 13);
        }
        for i in [0, 2, 1, 3] {
            a = round3(a, b, c, d, x[i], 3);
            d = round3(d, a, b, c, x[i + 8], 9);
            c = round3(c, d, a, b, x[i + 4], 11);
            b = round3(b, c, d, a, x[i + 12], 15);
        }
        for (state, word) in self.state.iter_mut().zip([a, b, c, d]) {
            *state = state.wrapping_add(word);
        }
    }
}

const fn round1(a: u32, b: u32, c: u32, d: u32, x: u32, s: u32) -> u32 {
    a.wrapping_add((b & c) | (!b & d))
        .wrapping_add(x)
        .rotate_left(s)
}

const fn round2(a: u32, b: u32, c: u32, d: u32, x: u32, s: u32) -> u32 {
    a.wrapping_add((b & c) | (b & d) | (c & d))
        .wrapping_add(x)
        .wrapping_add(0x5a82_7999)
        .rotate_left(s)
}

const fn round3(a: u32, b: u32, c: u32, d: u32, x: u32, s: u32) -> u32 {
    a.wrapping_add(b ^ c ^ d)
        .wrapping_add(x)
        .wrapping_add(0x6ed9_eba1)
        .rotate_left(s)
}
