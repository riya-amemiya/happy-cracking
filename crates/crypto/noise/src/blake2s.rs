const IV: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

const SIGMA: [[usize; 16]; 10] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
    [14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3],
    [11, 8, 12, 0, 5, 2, 15, 13, 10, 14, 3, 6, 7, 1, 9, 4],
    [7, 9, 3, 1, 13, 12, 11, 14, 2, 6, 5, 10, 4, 0, 15, 8],
    [9, 0, 5, 7, 2, 4, 10, 15, 14, 1, 11, 12, 6, 8, 3, 13],
    [2, 12, 6, 10, 0, 11, 8, 3, 4, 13, 7, 5, 15, 14, 1, 9],
    [12, 5, 1, 15, 14, 13, 4, 10, 0, 7, 6, 3, 9, 2, 8, 11],
    [13, 11, 7, 14, 12, 1, 3, 9, 5, 0, 15, 4, 8, 6, 2, 10],
    [6, 15, 14, 9, 11, 3, 0, 8, 12, 2, 13, 7, 1, 4, 10, 5],
    [10, 2, 8, 4, 7, 6, 1, 5, 15, 11, 9, 14, 3, 12, 13, 0],
];

pub const BLOCK: usize = 64;
pub const OUT: usize = 32;

type Row = [u32; 4];

fn add(a: Row, b: Row) -> Row {
    [
        a[0].wrapping_add(b[0]),
        a[1].wrapping_add(b[1]),
        a[2].wrapping_add(b[2]),
        a[3].wrapping_add(b[3]),
    ]
}

fn spin(a: Row, b: Row, n: u32) -> Row {
    [
        (a[0] ^ b[0]).rotate_right(n),
        (a[1] ^ b[1]).rotate_right(n),
        (a[2] ^ b[2]).rotate_right(n),
        (a[3] ^ b[3]).rotate_right(n),
    ]
}

macro_rules! quarter {
    ($v:ident, $x:expr, $y:expr) => {
        $v[0] = add(add($v[0], $v[1]), $x);
        $v[3] = spin($v[3], $v[0], 16);
        $v[2] = add($v[2], $v[3]);
        $v[1] = spin($v[1], $v[2], 12);
        $v[0] = add(add($v[0], $v[1]), $y);
        $v[3] = spin($v[3], $v[0], 8);
        $v[2] = add($v[2], $v[3]);
        $v[1] = spin($v[1], $v[2], 7);
    };
}

macro_rules! round {
    ($v:ident, $m:ident, $s:expr) => {
        let s = &$s;
        quarter!(
            $v,
            [$m[s[0]], $m[s[2]], $m[s[4]], $m[s[6]]],
            [$m[s[1]], $m[s[3]], $m[s[5]], $m[s[7]]]
        );
        $v[1] = [$v[1][1], $v[1][2], $v[1][3], $v[1][0]];
        $v[2] = [$v[2][2], $v[2][3], $v[2][0], $v[2][1]];
        $v[3] = [$v[3][3], $v[3][0], $v[3][1], $v[3][2]];
        quarter!(
            $v,
            [$m[s[8]], $m[s[10]], $m[s[12]], $m[s[14]]],
            [$m[s[9]], $m[s[11]], $m[s[13]], $m[s[15]]]
        );
        $v[1] = [$v[1][3], $v[1][0], $v[1][1], $v[1][2]];
        $v[2] = [$v[2][2], $v[2][3], $v[2][0], $v[2][1]];
        $v[3] = [$v[3][1], $v[3][2], $v[3][3], $v[3][0]];
    };
}

fn compress(h: &mut [u32; 8], block: &[u8; BLOCK], count: u64, last: bool) {
    let (words, _) = block.as_chunks::<4>();
    let m: [u32; 16] = std::array::from_fn(|i| u32::from_le_bytes(words[i]));
    let mut v = [
        [h[0], h[1], h[2], h[3]],
        [h[4], h[5], h[6], h[7]],
        [IV[0], IV[1], IV[2], IV[3]],
        [
            IV[4] ^ count as u32,
            IV[5] ^ (count >> 32) as u32,
            if last { !IV[6] } else { IV[6] },
            IV[7],
        ],
    ];
    round!(v, m, SIGMA[0]);
    round!(v, m, SIGMA[1]);
    round!(v, m, SIGMA[2]);
    round!(v, m, SIGMA[3]);
    round!(v, m, SIGMA[4]);
    round!(v, m, SIGMA[5]);
    round!(v, m, SIGMA[6]);
    round!(v, m, SIGMA[7]);
    round!(v, m, SIGMA[8]);
    round!(v, m, SIGMA[9]);
    for (at, word) in h.iter_mut().enumerate() {
        *word ^= v[at / 4][at % 4] ^ v[at / 4 + 2][at % 4];
    }
}

#[derive(Clone)]
pub struct Blake2s {
    h: [u32; 8],
    buffer: [u8; BLOCK],
    filled: usize,
    count: u64,
}

impl Default for Blake2s {
    fn default() -> Self {
        Self::new()
    }
}

impl Blake2s {
    #[must_use]
    pub fn new() -> Blake2s {
        let mut h = IV;
        h[0] ^= 0x0101_0000 ^ OUT as u32;
        Blake2s {
            h,
            buffer: [0; BLOCK],
            filled: 0,
            count: 0,
        }
    }

    pub fn update(&mut self, data: &[u8]) {
        let mut data = data;
        if self.filled > 0 {
            let take = (BLOCK - self.filled).min(data.len());
            self.buffer[self.filled..self.filled + take].copy_from_slice(&data[..take]);
            self.filled += take;
            data = &data[take..];
            if data.is_empty() {
                return;
            }
            self.count += BLOCK as u64;
            compress(&mut self.h, &self.buffer, self.count, false);
            self.filled = 0;
        }
        let keep = if data.len().is_multiple_of(BLOCK) {
            BLOCK.min(data.len())
        } else {
            data.len() % BLOCK
        };
        let (whole, _) = data[..data.len() - keep].as_chunks::<BLOCK>();
        for block in whole {
            self.count += BLOCK as u64;
            compress(&mut self.h, block, self.count, false);
        }
        self.buffer[..keep].copy_from_slice(&data[data.len() - keep..]);
        self.filled = keep;
    }

    #[must_use]
    pub fn finalize(mut self) -> [u8; OUT] {
        self.count += self.filled as u64;
        self.buffer[self.filled..].fill(0);
        compress(&mut self.h, &self.buffer, self.count, true);
        let mut out = [0; OUT];
        for (chunk, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(self.h) {
            *chunk = word.to_le_bytes();
        }
        out
    }
}

#[must_use]
pub fn hash(parts: &[&[u8]]) -> [u8; OUT] {
    let mut state = Blake2s::new();
    for part in parts {
        state.update(part);
    }
    state.finalize()
}
