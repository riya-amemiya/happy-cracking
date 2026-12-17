use core::array::from_fn;

use crate::sbox;

pub(crate) const BLOCKS: usize = 128;

type Plane = [u32; 4];

type Byte = [Plane; 8];

type State = [Byte; 16];

type Masks = [u32; 8];

const PATTERNS: [Plane; 7] = [
    [0xaaaa_aaaa; 4],
    [0xcccc_cccc; 4],
    [0xf0f0_f0f0; 4],
    [0xff00_ff00; 4],
    [0xffff_0000; 4],
    [0, u32::MAX, 0, u32::MAX],
    [0, 0, u32::MAX, u32::MAX],
];

const XTIME: [u32; 8] = [u32::MAX, u32::MAX, 0, u32::MAX, u32::MAX, 0, 0, 0];

fn masks(byte: u8) -> Masks {
    from_fn(|bit| 0u32.wrapping_sub(u32::from(byte >> bit & 1)))
}

fn splat(masks: &Masks) -> Byte {
    masks.map(|mask| [mask; 4])
}

#[derive(Clone)]
pub(crate) struct Key {
    bytes: [u8; 16],
    masks: [Masks; 16],
}

impl Key {
    pub(crate) fn new(bytes: [u8; 16]) -> Self {
        Self {
            bytes,
            masks: bytes.map(masks),
        }
    }
}

const fn source(index: usize) -> usize {
    let (column, row) = (index / 4, index % 4);
    4 * ((column + row) % 4) + row
}

fn sub_bytes(bytes: &[u8; 16]) -> [u8; 16] {
    let mut planes: [[u16; 1]; 8] = from_fn(|bit| {
        [bytes.iter().enumerate().fold(0, |out, (index, byte)| {
            out | u16::from(byte >> bit & 1) << index
        })]
    });
    sbox::forward(&mut planes);
    from_fn(|index| {
        planes.iter().enumerate().fold(0, |out, (bit, plane)| {
            out | u8::from(plane[0] >> index & 1 == 1) << bit
        })
    })
}

fn xtime(byte: u8) -> u8 {
    byte << 1 ^ (0u8.wrapping_sub(byte >> 7) & 0x1b)
}

fn mix_bytes(bytes: &[u8; 16], key: &Key) -> [u8; 16] {
    let mut out = [0; 16];
    for (column, out) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let inputs: [u8; 4] = from_fn(|row| bytes[source(4 * column + row)]);
        let total = inputs.iter().fold(0, |sum, byte| sum ^ byte);
        for (row, byte) in out.iter_mut().enumerate() {
            *byte = inputs[row]
                ^ total
                ^ xtime(inputs[row] ^ inputs[(row + 1) % 4])
                ^ key.bytes[4 * column + row];
        }
    }
    out
}

pub(crate) struct Head {
    high: u32,
    column: [Masks; 3],
    second: [Masks; 16],
}

impl Head {
    pub(crate) fn fits(&self, first: u32) -> bool {
        self.high == first >> 8
    }
}

pub(crate) fn head(keys: &[Key], nonce: &[u8; 12], first: u32) -> Head {
    let counter = (first >> 8 << 8).to_be_bytes();
    let start: [u8; 16] = from_fn(|index| {
        let byte = if index < 12 {
            nonce[index]
        } else {
            counter[index - 12]
        };
        byte ^ keys[0].bytes[index]
    });
    let first_round = sub_bytes(&start);
    let second_round = sub_bytes(&mix_bytes(&first_round, &keys[1]));
    Head {
        high: first >> 8,
        column: from_fn(|row| masks(first_round[source(row)])),
        second: second_round.map(masks),
    }
}

fn mix_column(inputs: [&Byte; 4], keys: &[Masks], out: &mut [Byte]) {
    let total: Byte = from_fn(|bit| {
        from_fn(|lane| {
            inputs[0][bit][lane]
                ^ inputs[1][bit][lane]
                ^ inputs[2][bit][lane]
                ^ inputs[3][bit][lane]
        })
    });
    for (row, out) in out.iter_mut().enumerate() {
        let (here, next) = (inputs[row], inputs[(row + 1) % 4]);
        let pair: Byte = from_fn(|bit| from_fn(|lane| here[bit][lane] ^ next[bit][lane]));
        *out = from_fn(|bit| {
            from_fn(|lane| {
                let carried = if bit == 0 { 0 } else { pair[bit - 1][lane] };
                here[bit][lane]
                    ^ total[bit][lane]
                    ^ carried
                    ^ (pair[7][lane] & XTIME[bit])
                    ^ keys[row][bit]
            })
        });
    }
}

fn mix(state: &State, key: &Key, out: &mut State) {
    for (column, out) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let inputs: [&Byte; 4] = from_fn(|row| &state[source(4 * column + row)]);
        mix_column(inputs, &key.masks[4 * column..], out);
    }
}

#[inline]
fn exchange<const SHIFT: u32>(high: &mut Plane, low: &mut Plane, mask: u32) {
    let delta: Plane = from_fn(|lane| ((high[lane] >> SHIFT) ^ low[lane]) & mask);
    *high = from_fn(|lane| high[lane] ^ (delta[lane] << SHIFT));
    *low = from_fn(|lane| low[lane] ^ delta[lane]);
}

fn store(state: &State, key: &Key, blocks: &mut [[u8; 16]; BLOCKS]) {
    let mut columns = [[[0u32; 4]; 32]; 4];
    for (quad, rows) in columns
        .as_flattened_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .enumerate()
    {
        let byte = &state[source(quad / 2)];
        let [mut a, mut b, mut c, mut d] = from_fn(|bit| byte[4 * (quad % 2) + bit]);
        exchange::<1>(&mut a, &mut b, 0x5555_5555);
        exchange::<1>(&mut c, &mut d, 0x5555_5555);
        exchange::<2>(&mut a, &mut c, 0x3333_3333);
        exchange::<2>(&mut b, &mut d, 0x3333_3333);
        for (row, plane) in [a, b, c, d].into_iter().enumerate() {
            rows[row] = plane;
        }
    }
    for half in columns.as_flattened_mut().as_chunks_mut::<16>().0 {
        for first in 0..4 {
            let [mut a, mut b, mut c, mut d] = from_fn(|row| half[first + 4 * row]);
            exchange::<4>(&mut a, &mut b, 0x0f0f_0f0f);
            exchange::<4>(&mut c, &mut d, 0x0f0f_0f0f);
            exchange::<8>(&mut a, &mut c, 0x00ff_00ff);
            exchange::<8>(&mut b, &mut d, 0x00ff_00ff);
            for (row, plane) in [a, b, c, d].into_iter().enumerate() {
                half[first + 4 * row] = plane;
            }
        }
    }
    for rows in &mut columns {
        let (tops, bottoms) = rows.split_at_mut(16);
        for (top, bottom) in tops.iter_mut().zip(bottoms) {
            exchange::<16>(top, bottom, 0x0000_ffff);
        }
    }
    let keys = key.bytes.as_chunks::<4>().0;
    let key: [u32; 4] = from_fn(|column| u32::from_le_bytes(keys[column]));
    for offset in 0..32 {
        let [a, b, c, d]: [Plane; 4] = from_fn(|column| columns[column][offset]);
        for lane in 0..4 {
            let words = [
                a[lane] ^ key[0],
                b[lane] ^ key[1],
                c[lane] ^ key[2],
                d[lane] ^ key[3],
            ];
            let block = &mut blocks[32 * lane + offset];
            for (out, word) in block.as_chunks_mut::<4>().0.iter_mut().zip(words) {
                *out = word.to_le_bytes();
            }
        }
    }
}

#[inline(never)]
pub(crate) fn encrypt_counters(
    keys: &[Key],
    head: &Head,
    first: u32,
    blocks: &mut [[u8; 16]; BLOCKS],
) {
    let rounds = keys.len() - 1;
    let top = masks(first as u8 & 0x80)[7];
    let mut low: Byte = from_fn(|bit| {
        let key = keys[0].masks[15][bit];
        if bit < 7 {
            PATTERNS[bit].map(|word| word ^ key)
        } else {
            [top ^ key; 4]
        }
    });
    sbox::forward(&mut low);
    let mut current = [[[0u32; 4]; 8]; 16];
    let mut spare = [[[0u32; 4]; 8]; 16];
    let column = head.column.each_ref().map(splat);
    mix_column(
        [&column[0], &column[1], &column[2], &low],
        &keys[1].masks,
        &mut current[..4],
    );
    for byte in &mut current[..4] {
        sbox::forward(byte);
    }
    for (byte, masks) in current[4..].iter_mut().zip(&head.second[4..]) {
        *byte = splat(masks);
    }
    for [first, second] in keys[2..rounds].as_chunks::<2>().0 {
        round(&current, first, &mut spare);
        round(&spare, second, &mut current);
    }
    store(&current, &keys[rounds], blocks);
}

fn round(state: &State, key: &Key, out: &mut State) {
    mix(state, key, out);
    for byte in out.iter_mut() {
        sbox::forward(byte);
    }
}
