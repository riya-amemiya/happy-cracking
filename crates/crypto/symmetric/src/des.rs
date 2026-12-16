const SBOXES: [[u8; 64]; 8] = [
    [
        14, 4, 13, 1, 2, 15, 11, 8, 3, 10, 6, 12, 5, 9, 0, 7, 0, 15, 7, 4, 14, 2, 13, 1, 10, 6, 12,
        11, 9, 5, 3, 8, 4, 1, 14, 8, 13, 6, 2, 11, 15, 12, 9, 7, 3, 10, 5, 0, 15, 12, 8, 2, 4, 9,
        1, 7, 5, 11, 3, 14, 10, 0, 6, 13,
    ],
    [
        15, 1, 8, 14, 6, 11, 3, 4, 9, 7, 2, 13, 12, 0, 5, 10, 3, 13, 4, 7, 15, 2, 8, 14, 12, 0, 1,
        10, 6, 9, 11, 5, 0, 14, 7, 11, 10, 4, 13, 1, 5, 8, 12, 6, 9, 3, 2, 15, 13, 8, 10, 1, 3, 15,
        4, 2, 11, 6, 7, 12, 0, 5, 14, 9,
    ],
    [
        10, 0, 9, 14, 6, 3, 15, 5, 1, 13, 12, 7, 11, 4, 2, 8, 13, 7, 0, 9, 3, 4, 6, 10, 2, 8, 5,
        14, 12, 11, 15, 1, 13, 6, 4, 9, 8, 15, 3, 0, 11, 1, 2, 12, 5, 10, 14, 7, 1, 10, 13, 0, 6,
        9, 8, 7, 4, 15, 14, 3, 11, 5, 2, 12,
    ],
    [
        7, 13, 14, 3, 0, 6, 9, 10, 1, 2, 8, 5, 11, 12, 4, 15, 13, 8, 11, 5, 6, 15, 0, 3, 4, 7, 2,
        12, 1, 10, 14, 9, 10, 6, 9, 0, 12, 11, 7, 13, 15, 1, 3, 14, 5, 2, 8, 4, 3, 15, 0, 6, 10, 1,
        13, 8, 9, 4, 5, 11, 12, 7, 2, 14,
    ],
    [
        2, 12, 4, 1, 7, 10, 11, 6, 8, 5, 3, 15, 13, 0, 14, 9, 14, 11, 2, 12, 4, 7, 13, 1, 5, 0, 15,
        10, 3, 9, 8, 6, 4, 2, 1, 11, 10, 13, 7, 8, 15, 9, 12, 5, 6, 3, 0, 14, 11, 8, 12, 7, 1, 14,
        2, 13, 6, 15, 0, 9, 10, 4, 5, 3,
    ],
    [
        12, 1, 10, 15, 9, 2, 6, 8, 0, 13, 3, 4, 14, 7, 5, 11, 10, 15, 4, 2, 7, 12, 9, 5, 6, 1, 13,
        14, 0, 11, 3, 8, 9, 14, 15, 5, 2, 8, 12, 3, 7, 0, 4, 10, 1, 13, 11, 6, 4, 3, 2, 12, 9, 5,
        15, 10, 11, 14, 1, 7, 6, 0, 8, 13,
    ],
    [
        4, 11, 2, 14, 15, 0, 8, 13, 3, 12, 9, 7, 5, 10, 6, 1, 13, 0, 11, 7, 4, 9, 1, 10, 14, 3, 5,
        12, 2, 15, 8, 6, 1, 4, 11, 13, 12, 3, 7, 14, 10, 15, 6, 8, 0, 5, 9, 2, 6, 11, 13, 8, 1, 4,
        10, 7, 9, 5, 0, 15, 14, 2, 3, 12,
    ],
    [
        13, 2, 8, 4, 6, 15, 11, 1, 10, 9, 3, 14, 5, 0, 12, 7, 1, 15, 13, 8, 10, 3, 7, 4, 12, 5, 6,
        11, 0, 14, 9, 2, 7, 11, 4, 1, 9, 12, 14, 2, 0, 6, 10, 13, 15, 3, 5, 8, 2, 1, 14, 7, 4, 10,
        8, 13, 15, 12, 9, 0, 3, 5, 6, 11,
    ],
];

const P: [u8; 32] = [
    16, 7, 20, 21, 29, 12, 28, 17, 1, 15, 23, 26, 5, 18, 31, 10, 2, 8, 24, 14, 32, 27, 3, 9, 19,
    13, 30, 6, 22, 11, 4, 25,
];

const PC1: [u8; 56] = [
    57, 49, 41, 33, 25, 17, 9, 1, 58, 50, 42, 34, 26, 18, 10, 2, 59, 51, 43, 35, 27, 19, 11, 3, 60,
    52, 44, 36, 63, 55, 47, 39, 31, 23, 15, 7, 62, 54, 46, 38, 30, 22, 14, 6, 61, 53, 45, 37, 29,
    21, 13, 5, 28, 20, 12, 4,
];

const PC2: [u8; 48] = [
    14, 17, 11, 24, 1, 5, 3, 28, 15, 6, 21, 10, 23, 19, 12, 4, 26, 8, 16, 7, 27, 20, 13, 2, 41, 52,
    31, 37, 47, 55, 30, 40, 51, 45, 33, 48, 44, 49, 39, 56, 34, 53, 46, 42, 50, 36, 29, 32,
];

const SHIFTS: [u32; 16] = [1, 1, 2, 2, 2, 2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 1];

const fn permute(input: u64, table: &[u8], width: u32) -> u64 {
    let mut output = 0;
    let mut i = 0;
    while i < table.len() {
        output = (output << 1) | ((input >> (width - table[i] as u32)) & 1);
        i += 1;
    }
    output
}

const fn pack(subkey: u64) -> u64 {
    let mut packed = 0;
    let mut group = 0;
    while group < 8 {
        let bits = (subkey >> (42 - 6 * group)) & 0x3f;
        let word = if group % 2 == 0 { 32 } else { 0 };
        packed |= bits << (word + 24 - 8 * (group / 2));
        group += 1;
    }
    packed
}

static SP: [[u32; 64]; 8] = {
    let mut table = [[0; 64]; 8];
    let mut sbox = 0;
    while sbox < 8 {
        let mut input = 0;
        while input < 64 {
            let row = ((input >> 4) & 2) | (input & 1);
            let column = (input >> 1) & 0xf;
            let output = (SBOXES[sbox][row * 16 + column] as u64) << (28 - 4 * sbox);
            table[sbox][input] = (permute(output, &P, 32) as u32).rotate_left(1);
            input += 1;
        }
        sbox += 1;
    }
    table
};

static PC1_BYTES: [[u64; 256]; 8] = {
    let mut table = [[0; 256]; 8];
    let mut byte = 0;
    while byte < 8 {
        let mut value = 0;
        while value < 256 {
            table[byte][value] = permute((value as u64) << (56 - 8 * byte), &PC1, 64);
            value += 1;
        }
        byte += 1;
    }
    table
};

static PC2_BYTES: [[u64; 256]; 7] = {
    let mut table = [[0; 256]; 7];
    let mut byte = 0;
    while byte < 7 {
        let mut value = 0;
        while value < 256 {
            table[byte][value] = pack(permute((value as u64) << (48 - 8 * byte), &PC2, 56));
            value += 1;
        }
        byte += 1;
    }
    table
};

pub(crate) struct Des {
    keys: [u64; 16],
}

pub(crate) struct TripleDes {
    first: Des,
    second: Des,
    third: Des,
}

impl Des {
    pub(crate) fn new(key: [u8; 8]) -> Self {
        let key = u64::from_be_bytes(key);
        let cd = (0..8).fold(0, |cd, byte| {
            cd | PC1_BYTES[byte][((key >> (56 - 8 * byte)) & 0xff) as usize]
        });
        let mut c = (cd >> 28) as u32;
        let mut d = (cd & 0x0fff_ffff) as u32;
        let keys = SHIFTS.map(|shift| {
            c = ((c << shift) | (c >> (28 - shift))) & 0x0fff_ffff;
            d = ((d << shift) | (d >> (28 - shift))) & 0x0fff_ffff;
            let cd = (u64::from(c) << 28) | u64::from(d);
            (0..7).fold(0, |packed, byte| {
                packed | PC2_BYTES[byte][((cd >> (48 - 8 * byte)) & 0xff) as usize]
            })
        });
        Self { keys }
    }

    pub(crate) fn encrypt(&self, block: [u8; 8]) -> [u8; 8] {
        last(forward(first(block), &self.keys))
    }

    pub(crate) fn decrypt(&self, block: [u8; 8]) -> [u8; 8] {
        last(backward(first(block), &self.keys))
    }
}

impl TripleDes {
    pub(crate) fn new(key: [u8; 24]) -> Self {
        let part = |at: usize| Des::new([0, 1, 2, 3, 4, 5, 6, 7].map(|i| key[at + i]));
        Self {
            first: part(0),
            second: part(8),
            third: part(16),
        }
    }

    pub(crate) fn encrypt(&self, block: [u8; 8]) -> [u8; 8] {
        let halves = forward(first(block), &self.first.keys);
        let halves = backward(halves, &self.second.keys);
        last(forward(halves, &self.third.keys))
    }

    pub(crate) fn decrypt(&self, block: [u8; 8]) -> [u8; 8] {
        let halves = backward(first(block), &self.third.keys);
        let halves = forward(halves, &self.second.keys);
        last(backward(halves, &self.first.keys))
    }
}

fn feistel(right: u32, key: u64) -> u32 {
    let even = right.rotate_right(4) ^ (key >> 32) as u32;
    let odd = right ^ key as u32;
    SP[0][(even >> 24) as usize & 0x3f]
        ^ SP[2][(even >> 16) as usize & 0x3f]
        ^ SP[4][(even >> 8) as usize & 0x3f]
        ^ SP[6][even as usize & 0x3f]
        ^ SP[1][(odd >> 24) as usize & 0x3f]
        ^ SP[3][(odd >> 16) as usize & 0x3f]
        ^ SP[5][(odd >> 8) as usize & 0x3f]
        ^ SP[7][odd as usize & 0x3f]
}

fn forward((mut left, mut right): (u32, u32), keys: &[u64; 16]) -> (u32, u32) {
    for &[one, two] in keys.as_chunks::<2>().0 {
        left ^= feistel(right, one);
        right ^= feistel(left, two);
    }
    (right, left)
}

fn backward((mut left, mut right): (u32, u32), keys: &[u64; 16]) -> (u32, u32) {
    for &[two, one] in keys.as_chunks::<2>().0.iter().rev() {
        left ^= feistel(right, one);
        right ^= feistel(left, two);
    }
    (right, left)
}

fn exchange(high: u32, low: u32, shift: u32, mask: u32) -> (u32, u32) {
    let moved = ((high >> shift) ^ low) & mask;
    (high ^ (moved << shift), low ^ moved)
}

fn first(block: [u8; 8]) -> (u32, u32) {
    let block = u64::from_be_bytes(block);
    let (left, right) = exchange((block >> 32) as u32, block as u32, 4, 0x0f0f_0f0f);
    let (left, right) = exchange(left, right, 16, 0x0000_ffff);
    let (right, left) = exchange(right, left, 2, 0x3333_3333);
    let (right, left) = exchange(right, left, 8, 0x00ff_00ff);
    let right = right.rotate_left(1);
    let moved = (left ^ right) & 0xaaaa_aaaa;
    ((left ^ moved).rotate_left(1), right ^ moved)
}

fn last((right, left): (u32, u32)) -> [u8; 8] {
    let right = right.rotate_right(1);
    let moved = (left ^ right) & 0xaaaa_aaaa;
    let (left, right) = ((left ^ moved).rotate_right(1), right ^ moved);
    let (left, right) = exchange(left, right, 8, 0x00ff_00ff);
    let (left, right) = exchange(left, right, 2, 0x3333_3333);
    let (right, left) = exchange(right, left, 16, 0x0000_ffff);
    let (right, left) = exchange(right, left, 4, 0x0f0f_0f0f);
    ((u64::from(right) << 32) | u64::from(left)).to_be_bytes()
}
