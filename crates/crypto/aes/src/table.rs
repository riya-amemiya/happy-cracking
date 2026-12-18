const fn xtime(x: u8) -> u8 {
    (x << 1) ^ ((x >> 7) * 0x1b)
}

const fn mul(mut a: u8, mut b: u8) -> u8 {
    let mut product = 0;
    while b != 0 {
        if b & 1 != 0 {
            product ^= a;
        }
        a = xtime(a);
        b >>= 1;
    }
    product
}

const fn inverse(x: u8) -> u8 {
    let mut result = 1;
    let mut base = x;
    let mut exponent = 254u8;
    while exponent != 0 {
        if exponent & 1 != 0 {
            result = mul(result, base);
        }
        base = mul(base, base);
        exponent >>= 1;
    }
    result
}

const fn forward_sbox() -> [u8; 256] {
    let mut sbox = [0; 256];
    let mut x = 0;
    while x < 256 {
        let b = inverse(x as u8);
        sbox[x] =
            b ^ b.rotate_left(1) ^ b.rotate_left(2) ^ b.rotate_left(3) ^ b.rotate_left(4) ^ 0x63;
        x += 1;
    }
    sbox
}

const fn inverse_sbox() -> [u8; 256] {
    let mut inv = [0; 256];
    let mut x = 0;
    while x < 256 {
        inv[SBOX[x] as usize] = x as u8;
        x += 1;
    }
    inv
}

const fn encrypt_table(rotation: u32) -> [u32; 256] {
    let mut table = [0; 256];
    let mut x = 0;
    while x < 256 {
        let s = SBOX[x];
        table[x] = u32::from_le_bytes([mul(s, 2), s, s, mul(s, 3)]).rotate_left(rotation);
        x += 1;
    }
    table
}

const fn decrypt_table(rotation: u32) -> [u32; 256] {
    let mut table = [0; 256];
    let mut x = 0;
    while x < 256 {
        let s = INV_SBOX[x];
        table[x] = u32::from_le_bytes([mul(s, 14), mul(s, 9), mul(s, 13), mul(s, 11)])
            .rotate_left(rotation);
        x += 1;
    }
    table
}

const fn paired(table: &[[u32; 256]; 4]) -> [[[u64; 256]; 4]; 2] {
    let mut pairs = [[[0; 256]; 4]; 2];
    let mut b = 0;
    while b < 4 {
        let mut x = 0;
        while x < 256 {
            pairs[0][b][x] = table[b][x] as u64;
            pairs[1][b][x] = (table[b][x] as u64) << 32;
            x += 1;
        }
        b += 1;
    }
    pairs
}

const SBOX: [u8; 256] = forward_sbox();
const INV_SBOX: [u8; 256] = inverse_sbox();

const ENCRYPT: [[u32; 256]; 4] = [
    encrypt_table(0),
    encrypt_table(8),
    encrypt_table(16),
    encrypt_table(24),
];

const DECRYPT: [[u32; 256]; 4] = [
    decrypt_table(0),
    decrypt_table(8),
    decrypt_table(16),
    decrypt_table(24),
];

struct Tables {
    encrypt: [[u32; 256]; 4],
    sbox: [u8; 256],
    inverse_sbox: [u8; 256],
    decrypt: [[u32; 256]; 4],
    paired_encrypt: [[[u64; 256]; 4]; 2],
    paired_decrypt: [[[u64; 256]; 4]; 2],
}

static TABLES: Tables = Tables {
    encrypt: ENCRYPT,
    sbox: SBOX,
    inverse_sbox: INV_SBOX,
    decrypt: DECRYPT,
    paired_encrypt: paired(&ENCRYPT),
    paired_decrypt: paired(&DECRYPT),
};

pub(crate) const MAX_WORDS: usize = 60;

const PAIRED_WIDTH: usize = 4;

fn sub_word(word: u32) -> u32 {
    let [a, b, c, d] = word.to_le_bytes();
    u32::from_le_bytes([
        TABLES.sbox[usize::from(a)],
        TABLES.sbox[usize::from(b)],
        TABLES.sbox[usize::from(c)],
        TABLES.sbox[usize::from(d)],
    ])
}

#[inline]
pub(crate) fn expand_key(
    key: &[u8],
    sub_word: fn(u32) -> u32,
) -> Option<(usize, [u32; MAX_WORDS])> {
    let nk = match key.len() {
        16 => 4,
        24 => 6,
        32 => 8,
        _ => return None,
    };
    let rounds = nk + 6;
    let mut words = [0u32; MAX_WORDS];
    for (word, bytes) in words.iter_mut().zip(key.as_chunks::<4>().0) {
        *word = u32::from_le_bytes(*bytes);
    }
    let total = 4 * (rounds + 1);
    let mut rcon = 1u8;
    let mut last = words[nk - 1];
    for start in (nk..total).step_by(nk) {
        for i in start..(start + nk).min(total) {
            let mut temp = last;
            if i == start {
                temp = sub_word(temp.rotate_right(8)) ^ u32::from(rcon);
                rcon = xtime(rcon);
            } else if nk > 6 && i - start == 4 {
                temp = sub_word(temp);
            }
            last = words[i - nk] ^ temp;
            words[i] = last;
        }
    }
    Some((rounds, words))
}

fn load(block: &[u8; 16]) -> [u32; 4] {
    let (words, _) = block.as_chunks::<4>();
    [
        u32::from_le_bytes(words[0]),
        u32::from_le_bytes(words[1]),
        u32::from_le_bytes(words[2]),
        u32::from_le_bytes(words[3]),
    ]
}

fn store(block: &mut [u8; 16], state: [u32; 4]) {
    for (bytes, word) in block.as_chunks_mut::<4>().0.iter_mut().zip(state) {
        *bytes = word.to_le_bytes();
    }
}

fn whiten<const K: usize>(blocks: &[[u8; 16]; K], key: [u32; 4]) -> [[u32; 4]; K] {
    blocks.map(|block| {
        let [a, b, c, d] = load(&block);
        [a ^ key[0], b ^ key[1], c ^ key[2], d ^ key[3]]
    })
}

fn whitened<const K: usize>(blocks: &[[u8; 16]; K], key: [u32; 4]) -> [[u8; 16]; K] {
    blocks.map(|block| {
        let [a, b, c, d] = load(&block);
        let mut out = [0; 16];
        store(&mut out, [a ^ key[0], b ^ key[1], c ^ key[2], d ^ key[3]]);
        out
    })
}

#[inline]
fn paired_round<const K: usize, const INVERSE: bool>(
    pairs: &[[[u64; 256]; 4]; 2],
    states: &mut [[u8; 16]; K],
    k: [u64; 2],
) {
    for s in states {
        let w = load(s);
        let mut sums = k;
        for (i, x) in w.into_iter().enumerate() {
            for b in 0..4 {
                let c = if INVERSE {
                    (i + b) % 4
                } else {
                    (i + 4 - b) % 4
                };
                sums[c / 2] ^= pairs[c % 2][b][byte(x, 8 * b as u32)];
            }
        }
        let (halves, _) = s.as_chunks_mut::<8>();
        halves[0] = sums[0].to_le_bytes();
        halves[1] = sums[1].to_le_bytes();
    }
}

fn pair_keys(k: [u32; 4]) -> [u64; 2] {
    [
        u64::from(k[0]) | u64::from(k[1]) << 32,
        u64::from(k[2]) | u64::from(k[3]) << 32,
    ]
}

fn byte(word: u32, shift: u32) -> usize {
    usize::from((word >> shift) as u8)
}

fn column(table: &[[u32; 256]; 4], a: u32, b: u32, c: u32, d: u32, key: u32) -> u32 {
    table[0][byte(a, 0)]
        ^ table[1][byte(b, 8)]
        ^ table[2][byte(c, 16)]
        ^ table[3][byte(d, 24)]
        ^ key
}

fn last_column(sbox: &[u8; 256], a: u32, b: u32, c: u32, d: u32, key: u32) -> u32 {
    u32::from_le_bytes([
        sbox[byte(a, 0)],
        sbox[byte(b, 8)],
        sbox[byte(c, 16)],
        sbox[byte(d, 24)],
    ]) ^ key
}

fn inverse_mix_word(word: u32) -> u32 {
    let [a, b, c, d] = word.to_le_bytes();
    let times = |x: u8| {
        let x2 = xtime(x);
        let x4 = xtime(x2);
        let x8 = xtime(x4);
        [x8 ^ x4 ^ x2, x8 ^ x, x8 ^ x4 ^ x, x8 ^ x2 ^ x]
    };
    let [a14, a9, a13, a11] = times(a);
    let [b14, b9, b13, b11] = times(b);
    let [c14, c9, c13, c11] = times(c);
    let [d14, d9, d13, d11] = times(d);
    u32::from_le_bytes([
        a14 ^ b11 ^ c13 ^ d9,
        a9 ^ b14 ^ c11 ^ d13,
        a13 ^ b9 ^ c14 ^ d11,
        a11 ^ b13 ^ c9 ^ d14,
    ])
}

#[derive(Clone, Copy)]
pub(crate) struct Counter {
    high: u128,
    key: u8,
    first: u32,
    second: [u32; 4],
}

pub(crate) struct Counters<'a> {
    table: &'a TableAes,
    next: u128,
    cached: Counter,
}

impl Counters<'_> {
    #[inline]
    pub(crate) fn second(&mut self) -> [u32; 4] {
        let high = self.next >> 8;
        if high != self.cached.high {
            self.cached = self.table.counter(high);
        }
        let Counter {
            key, first, second, ..
        } = self.cached;
        let v = TABLES.encrypt[0][usize::from(self.next as u8 ^ key)] ^ first;
        self.next = self.next.wrapping_add(1);
        [
            TABLES.encrypt[0][byte(v, 0)] ^ second[0],
            TABLES.encrypt[3][byte(v, 24)] ^ second[1],
            TABLES.encrypt[2][byte(v, 16)] ^ second[2],
            TABLES.encrypt[1][byte(v, 8)] ^ second[3],
        ]
    }
}

#[derive(Clone)]
pub struct TableAes {
    rounds: usize,
    encrypt_keys: [u32; MAX_WORDS],
    decrypt_keys: [u32; MAX_WORDS],
}

impl TableAes {
    #[must_use]
    #[inline]
    pub fn new(key: &[u8]) -> Option<Self> {
        let (rounds, encrypt_keys) = expand_key(key, sub_word)?;
        let mut decrypt_keys = [0u32; MAX_WORDS];
        let (decrypt_rounds, _) = decrypt_keys.as_chunks_mut::<4>();
        let (encrypt_rounds, _) = encrypt_keys.as_chunks::<4>();
        for (round, target) in decrypt_rounds[..=rounds].iter_mut().enumerate() {
            let source = encrypt_rounds[rounds - round];
            *target = if round == 0 || round == rounds {
                source
            } else {
                source.map(inverse_mix_word)
            };
        }
        Some(Self {
            rounds,
            encrypt_keys,
            decrypt_keys,
        })
    }

    #[inline]
    pub fn encrypt_block(&self, block: &mut [u8; 16]) {
        let blocks = core::array::from_mut(block);
        self.finish_from::<1, 1>(self.start(blocks), blocks);
    }

    #[inline]
    pub(crate) fn key_len(&self) -> usize {
        4 * (self.rounds - 6)
    }

    #[inline]
    pub fn cbc_encrypt_blocks(&self, iv: &mut [u8; 16], blocks: &mut [[u8; 16]]) {
        let mut chain = load(iv);
        for block in blocks {
            let [a, b, c, d] = load(block);
            chain = self.encrypt_words([a ^ chain[0], b ^ chain[1], c ^ chain[2], d ^ chain[3]]);
            store(block, chain);
        }
        store(iv, chain);
    }

    #[inline]
    fn encrypt_words(&self, [a, b, c, d]: [u32; 4]) -> [u32; 4] {
        let (keys, _) = self.encrypt_keys.as_chunks::<4>();
        let first = keys[0];
        let mut s = [a ^ first[0], b ^ first[1], c ^ first[2], d ^ first[3]];
        for k in &keys[1..self.rounds] {
            s = [
                column(&TABLES.encrypt, s[0], s[1], s[2], s[3], k[0]),
                column(&TABLES.encrypt, s[1], s[2], s[3], s[0], k[1]),
                column(&TABLES.encrypt, s[2], s[3], s[0], s[1], k[2]),
                column(&TABLES.encrypt, s[3], s[0], s[1], s[2], k[3]),
            ];
        }
        let k = keys[self.rounds];
        [
            last_column(&TABLES.sbox, s[0], s[1], s[2], s[3], k[0]),
            last_column(&TABLES.sbox, s[1], s[2], s[3], s[0], k[1]),
            last_column(&TABLES.sbox, s[2], s[3], s[0], s[1], k[2]),
            last_column(&TABLES.sbox, s[3], s[0], s[1], s[2], k[3]),
        ]
    }

    #[inline]
    pub fn decrypt_block(&self, block: &mut [u8; 16]) {
        let (keys, _) = self.decrypt_keys.as_chunks::<4>();
        let first = keys[0];
        let [a, b, c, d] = load(block);
        let mut s = [a ^ first[0], b ^ first[1], c ^ first[2], d ^ first[3]];
        for k in &keys[1..self.rounds] {
            s = [
                column(&TABLES.decrypt, s[0], s[3], s[2], s[1], k[0]),
                column(&TABLES.decrypt, s[1], s[0], s[3], s[2], k[1]),
                column(&TABLES.decrypt, s[2], s[1], s[0], s[3], k[2]),
                column(&TABLES.decrypt, s[3], s[2], s[1], s[0], k[3]),
            ];
        }
        let k = keys[self.rounds];
        store(
            block,
            [
                last_column(&TABLES.inverse_sbox, s[0], s[3], s[2], s[1], k[0]),
                last_column(&TABLES.inverse_sbox, s[1], s[0], s[3], s[2], k[1]),
                last_column(&TABLES.inverse_sbox, s[2], s[1], s[0], s[3], k[2]),
                last_column(&TABLES.inverse_sbox, s[3], s[2], s[1], s[0], k[3]),
            ],
        );
    }

    #[inline]
    pub fn encrypt_blocks(&self, blocks: &mut [[u8; 16]]) {
        let (groups, rest) = blocks.as_chunks_mut::<PAIRED_WIDTH>();
        for group in groups {
            let mut states = self.start_split(group);
            for round in 1..self.rounds {
                self.round_split(&mut states, round);
            }
            self.finish_split(&states, group);
        }
        for block in rest {
            self.encrypt_block(block);
        }
    }

    #[inline]
    pub fn decrypt_blocks(&self, blocks: &mut [[u8; 16]]) {
        let (groups, rest) = blocks.as_chunks_mut::<PAIRED_WIDTH>();
        for group in groups {
            let mut states = self.inverse_start_split(group);
            for round in 1..self.rounds {
                self.inverse_round_split(&mut states, round);
            }
            self.inverse_finish_split(&states, group);
        }
        for block in rest {
            self.decrypt_block(block);
        }
    }

    pub(crate) fn counters(&self, first: u128) -> Counters<'_> {
        Counters {
            table: self,
            next: first,
            cached: self.counter(first >> 8),
        }
    }

    fn counter(&self, high: u128) -> Counter {
        let (keys, _) = self.encrypt_keys.as_chunks::<4>();
        let [k0, k1, k2] = [keys[0], keys[1], keys[2]];
        let [a, b, c, d] = load(&(high << 8).to_le_bytes());
        let x = [a ^ k0[0], b ^ k0[1], c ^ k0[2], d ^ k0[3]];
        let one = [
            column(&TABLES.encrypt, 0, x[1], x[2], x[3], k1[0]) ^ TABLES.encrypt[0][0],
            column(&TABLES.encrypt, x[1], x[2], x[3], x[0], k1[1]),
            column(&TABLES.encrypt, x[2], x[3], x[0], x[1], k1[2]),
            column(&TABLES.encrypt, x[3], x[0], x[1], x[2], k1[3]),
        ];
        Counter {
            high,
            key: k0[0] as u8,
            first: one[0],
            second: [
                column(&TABLES.encrypt, 0, one[1], one[2], one[3], k2[0]) ^ TABLES.encrypt[0][0],
                column(&TABLES.encrypt, one[1], one[2], one[3], 0, k2[1]) ^ TABLES.encrypt[3][0],
                column(&TABLES.encrypt, one[2], one[3], 0, one[1], k2[2]) ^ TABLES.encrypt[2][0],
                column(&TABLES.encrypt, one[3], 0, one[1], one[2], k2[3]) ^ TABLES.encrypt[1][0],
            ],
        }
    }

    pub(crate) fn finish_from<const K: usize, const FIRST: usize>(
        &self,
        mut states: [[u32; 4]; K],
        blocks: &mut [[u8; 16]; K],
    ) {
        for round in FIRST..self.rounds {
            self.round(&mut states, round);
        }
        self.finish(states, blocks);
    }

    pub(crate) fn start_split<const K: usize>(&self, blocks: &[[u8; 16]; K]) -> [[u8; 16]; K] {
        let (keys, _) = self.encrypt_keys.as_chunks::<4>();
        whitened(blocks, keys[0])
    }

    #[inline]
    pub(crate) fn round_split<const K: usize>(&self, states: &mut [[u8; 16]; K], round: usize) {
        let (keys, _) = self.encrypt_keys.as_chunks::<4>();
        paired_round::<K, false>(&TABLES.paired_encrypt, states, pair_keys(keys[round]));
    }

    pub(crate) fn finish_split<const K: usize>(
        &self,
        states: &[[u8; 16]; K],
        blocks: &mut [[u8; 16]; K],
    ) {
        self.finish(states.map(|s| load(&s)), blocks);
    }

    pub(crate) fn inverse_start_split<const K: usize>(
        &self,
        blocks: &[[u8; 16]; K],
    ) -> [[u8; 16]; K] {
        let (keys, _) = self.decrypt_keys.as_chunks::<4>();
        whitened(blocks, keys[0])
    }

    #[inline]
    pub(crate) fn inverse_round_split<const K: usize>(
        &self,
        states: &mut [[u8; 16]; K],
        round: usize,
    ) {
        let (keys, _) = self.decrypt_keys.as_chunks::<4>();
        paired_round::<K, true>(&TABLES.paired_decrypt, states, pair_keys(keys[round]));
    }

    pub(crate) fn inverse_finish_split<const K: usize>(
        &self,
        states: &[[u8; 16]; K],
        blocks: &mut [[u8; 16]; K],
    ) {
        self.inverse_finish(states.map(|s| load(&s)), blocks);
    }

    pub(crate) fn start<const K: usize>(&self, blocks: &[[u8; 16]; K]) -> [[u32; 4]; K] {
        let (keys, _) = self.encrypt_keys.as_chunks::<4>();
        whiten(blocks, keys[0])
    }

    #[inline]
    pub(crate) fn round<const K: usize>(&self, states: &mut [[u32; 4]; K], round: usize) {
        let (keys, _) = self.encrypt_keys.as_chunks::<4>();
        let k = keys[round];
        for s in states {
            *s = [
                column(&TABLES.encrypt, s[0], s[1], s[2], s[3], k[0]),
                column(&TABLES.encrypt, s[1], s[2], s[3], s[0], k[1]),
                column(&TABLES.encrypt, s[2], s[3], s[0], s[1], k[2]),
                column(&TABLES.encrypt, s[3], s[0], s[1], s[2], k[3]),
            ];
        }
    }

    pub(crate) fn finish<const K: usize>(&self, states: [[u32; 4]; K], blocks: &mut [[u8; 16]; K]) {
        let (keys, _) = self.encrypt_keys.as_chunks::<4>();
        let k = keys[self.rounds];
        for (block, s) in blocks.iter_mut().zip(states) {
            store(
                block,
                [
                    last_column(&TABLES.sbox, s[0], s[1], s[2], s[3], k[0]),
                    last_column(&TABLES.sbox, s[1], s[2], s[3], s[0], k[1]),
                    last_column(&TABLES.sbox, s[2], s[3], s[0], s[1], k[2]),
                    last_column(&TABLES.sbox, s[3], s[0], s[1], s[2], k[3]),
                ],
            );
        }
    }

    pub(crate) fn inverse_finish<const K: usize>(
        &self,
        states: [[u32; 4]; K],
        blocks: &mut [[u8; 16]; K],
    ) {
        let (keys, _) = self.decrypt_keys.as_chunks::<4>();
        let k = keys[self.rounds];
        for (block, s) in blocks.iter_mut().zip(states) {
            store(
                block,
                [
                    last_column(&TABLES.inverse_sbox, s[0], s[3], s[2], s[1], k[0]),
                    last_column(&TABLES.inverse_sbox, s[1], s[0], s[3], s[2], k[1]),
                    last_column(&TABLES.inverse_sbox, s[2], s[1], s[0], s[3], k[2]),
                    last_column(&TABLES.inverse_sbox, s[3], s[2], s[1], s[0], k[3]),
                ],
            );
        }
    }
}

pub(crate) trait Columns<const K: usize> {
    fn round(&mut self, table: &TableAes, round: usize);

    fn finish(&self, table: &TableAes, blocks: &mut [[u8; 16]; K]);
}

impl<const K: usize> Columns<K> for [[u32; 4]; K] {
    #[inline]
    fn round(&mut self, table: &TableAes, round: usize) {
        table.round(self, round);
    }

    fn finish(&self, table: &TableAes, blocks: &mut [[u8; 16]; K]) {
        table.finish(*self, blocks);
    }
}

impl<const K: usize> Columns<K> for [[u8; 16]; K] {
    #[inline]
    fn round(&mut self, table: &TableAes, round: usize) {
        table.round_split(self, round);
    }

    fn finish(&self, table: &TableAes, blocks: &mut [[u8; 16]; K]) {
        table.finish_split(self, blocks);
    }
}
