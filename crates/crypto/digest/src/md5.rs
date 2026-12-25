use crate::buffer::{Buffer, bit_length, oneshot};
use crate::{Digest, LANES, lanes};

const INIT: [u32; 4] = [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];

const K: [u32; 64] = [
    0xd76a_a478,
    0xe8c7_b756,
    0x2420_70db,
    0xc1bd_ceee,
    0xf57c_0faf,
    0x4787_c62a,
    0xa830_4613,
    0xfd46_9501,
    0x6980_98d8,
    0x8b44_f7af,
    0xffff_5bb1,
    0x895c_d7be,
    0x6b90_1122,
    0xfd98_7193,
    0xa679_438e,
    0x49b4_0821,
    0xf61e_2562,
    0xc040_b340,
    0x265e_5a51,
    0xe9b6_c7aa,
    0xd62f_105d,
    0x0244_1453,
    0xd8a1_e681,
    0xe7d3_fbc8,
    0x21e1_cde6,
    0xc337_07d6,
    0xf4d5_0d87,
    0x455a_14ed,
    0xa9e3_e905,
    0xfcef_a3f8,
    0x676f_02d9,
    0x8d2a_4c8a,
    0xfffa_3942,
    0x8771_f681,
    0x6d9d_6122,
    0xfde5_380c,
    0xa4be_ea44,
    0x4bde_cfa9,
    0xf6bb_4b60,
    0xbebf_bc70,
    0x289b_7ec6,
    0xeaa1_27fa,
    0xd4ef_3085,
    0x0488_1d05,
    0xd9d4_d039,
    0xe6db_99e5,
    0x1fa2_7cf8,
    0xc4ac_5665,
    0xf429_2244,
    0x432a_ff97,
    0xab94_23a7,
    0xfc93_a039,
    0x655b_59c3,
    0x8f0c_cc92,
    0xffef_f47d,
    0x8584_5dd1,
    0x6fa8_7e4f,
    0xfe2c_e6e0,
    0xa301_4314,
    0x4e08_11a1,
    0xf753_7e82,
    0xbd3a_f235,
    0x2ad7_d2bb,
    0xeb86_d391,
];

#[derive(Clone)]
pub struct Md5 {
    state: [u32; 4],
    buffer: Buffer<64>,
}

impl Digest for Md5 {
    type Output = [u8; 16];
    const OUTPUT_SIZE: usize = 16;
    const BLOCK_SIZE: usize = 64;

    fn new() -> Self {
        Self {
            state: INIT,
            buffer: Buffer::new(),
        }
    }

    fn update(&mut self, data: &[u8]) {
        self.buffer
            .update(data, |blocks| compress(&mut self.state, blocks));
    }

    fn finalize(mut self) -> [u8; 16] {
        let bits = self.buffer.bit_length().to_le_bytes();
        self.buffer
            .finish(bits, |blocks| compress(&mut self.state, blocks));
        output(self.state)
    }

    fn digest(data: &[u8]) -> [u8; 16] {
        let mut state = INIT;
        oneshot(data, bit_length(data).to_le_bytes(), |blocks| {
            compress(&mut state, blocks);
        });
        output(state)
    }

    fn digest_lanes(messages: [&[u8]; LANES]) -> [[u8; 16]; LANES] {
        let length = |message: &[u8]| bit_length(message).to_le_bytes();
        lanes::run(messages, INIT, length, words, rounds)
            .map_or_else(|| messages.map(Self::digest), |states| states.map(output))
    }

    fn batched() -> bool {
        true
    }
}

fn output(state: [u32; 4]) -> [u8; 16] {
    let mut digest = [0; 16];
    for (out, word) in digest.as_chunks_mut::<4>().0.iter_mut().zip(state) {
        *out = word.to_le_bytes();
    }
    digest
}

fn compress(state: &mut [u32; 4], blocks: &[[u8; 64]]) {
    for block in blocks {
        lanes::single(state, words(block), rounds::<1>);
    }
}

fn words(block: &[u8; 64]) -> [u32; 16] {
    let bytes = block.as_chunks::<4>().0;
    std::array::from_fn(|n| u32::from_le_bytes(bytes[n]))
}

fn rounds<const N: usize>(state: &mut [[u32; N]; 4], words: &[[u32; N]; 16]) {
    for lane in 0..N {
        let x: [u32; 16] = std::array::from_fn(|n| words[n][lane]);
        let [mut a, mut b, mut c, mut d] = std::array::from_fn(|n| state[n][lane]);
        a = f(a, b, c, d, x[0], K[0], 7);
        d = f(d, a, b, c, x[1], K[1], 12);
        c = f(c, d, a, b, x[2], K[2], 17);
        b = f(b, c, d, a, x[3], K[3], 22);
        a = f(a, b, c, d, x[4], K[4], 7);
        d = f(d, a, b, c, x[5], K[5], 12);
        c = f(c, d, a, b, x[6], K[6], 17);
        b = f(b, c, d, a, x[7], K[7], 22);
        a = f(a, b, c, d, x[8], K[8], 7);
        d = f(d, a, b, c, x[9], K[9], 12);
        c = f(c, d, a, b, x[10], K[10], 17);
        b = f(b, c, d, a, x[11], K[11], 22);
        a = f(a, b, c, d, x[12], K[12], 7);
        d = f(d, a, b, c, x[13], K[13], 12);
        c = f(c, d, a, b, x[14], K[14], 17);
        b = f(b, c, d, a, x[15], K[15], 22);

        a = g(a, b, c, d, x[1], K[16], 5);
        d = g(d, a, b, c, x[6], K[17], 9);
        c = g(c, d, a, b, x[11], K[18], 14);
        b = g(b, c, d, a, x[0], K[19], 20);
        a = g(a, b, c, d, x[5], K[20], 5);
        d = g(d, a, b, c, x[10], K[21], 9);
        c = g(c, d, a, b, x[15], K[22], 14);
        b = g(b, c, d, a, x[4], K[23], 20);
        a = g(a, b, c, d, x[9], K[24], 5);
        d = g(d, a, b, c, x[14], K[25], 9);
        c = g(c, d, a, b, x[3], K[26], 14);
        b = g(b, c, d, a, x[8], K[27], 20);
        a = g(a, b, c, d, x[13], K[28], 5);
        d = g(d, a, b, c, x[2], K[29], 9);
        c = g(c, d, a, b, x[7], K[30], 14);
        b = g(b, c, d, a, x[12], K[31], 20);

        a = h(a, b, c, d, x[5], K[32], 4);
        d = h(d, a, b, c, x[8], K[33], 11);
        c = h(c, d, a, b, x[11], K[34], 16);
        b = h(b, c, d, a, x[14], K[35], 23);
        a = h(a, b, c, d, x[1], K[36], 4);
        d = h(d, a, b, c, x[4], K[37], 11);
        c = h(c, d, a, b, x[7], K[38], 16);
        b = h(b, c, d, a, x[10], K[39], 23);
        a = h(a, b, c, d, x[13], K[40], 4);
        d = h(d, a, b, c, x[0], K[41], 11);
        c = h(c, d, a, b, x[3], K[42], 16);
        b = h(b, c, d, a, x[6], K[43], 23);
        a = h(a, b, c, d, x[9], K[44], 4);
        d = h(d, a, b, c, x[12], K[45], 11);
        c = h(c, d, a, b, x[15], K[46], 16);
        b = h(b, c, d, a, x[2], K[47], 23);

        a = i(a, b, c, d, x[0], K[48], 6);
        d = i(d, a, b, c, x[7], K[49], 10);
        c = i(c, d, a, b, x[14], K[50], 15);
        b = i(b, c, d, a, x[5], K[51], 21);
        a = i(a, b, c, d, x[12], K[52], 6);
        d = i(d, a, b, c, x[3], K[53], 10);
        c = i(c, d, a, b, x[10], K[54], 15);
        b = i(b, c, d, a, x[1], K[55], 21);
        a = i(a, b, c, d, x[8], K[56], 6);
        d = i(d, a, b, c, x[15], K[57], 10);
        c = i(c, d, a, b, x[6], K[58], 15);
        b = i(b, c, d, a, x[13], K[59], 21);
        a = i(a, b, c, d, x[4], K[60], 6);
        d = i(d, a, b, c, x[11], K[61], 10);
        c = i(c, d, a, b, x[2], K[62], 15);
        b = i(b, c, d, a, x[9], K[63], 21);
        for (word, add) in state.iter_mut().zip([a, b, c, d]) {
            word[lane] = word[lane].wrapping_add(add);
        }
    }
}

const fn f(w: u32, x: u32, y: u32, z: u32, m: u32, k: u32, s: u32) -> u32 {
    ((x & y) | (!x & z))
        .wrapping_add(w)
        .wrapping_add(m)
        .wrapping_add(k)
        .rotate_left(s)
        .wrapping_add(x)
}

const fn g(w: u32, x: u32, y: u32, z: u32, m: u32, k: u32, s: u32) -> u32 {
    (x & z)
        .wrapping_add(y & !z)
        .wrapping_add(w)
        .wrapping_add(m)
        .wrapping_add(k)
        .rotate_left(s)
        .wrapping_add(x)
}

const fn h(w: u32, x: u32, y: u32, z: u32, m: u32, k: u32, s: u32) -> u32 {
    (x ^ y ^ z)
        .wrapping_add(w)
        .wrapping_add(m)
        .wrapping_add(k)
        .rotate_left(s)
        .wrapping_add(x)
}

const fn i(w: u32, x: u32, y: u32, z: u32, m: u32, k: u32, s: u32) -> u32 {
    (y ^ (x | !z))
        .wrapping_add(w)
        .wrapping_add(m)
        .wrapping_add(k)
        .rotate_left(s)
        .wrapping_add(x)
}
