use crate::buffer::{Buffer, bit_length, oneshot};
use crate::{Digest, LANES, lanes};

const INIT: [u32; 4] = [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];

#[derive(Clone)]
pub struct Md4 {
    state: [u32; 4],
    buffer: Buffer<64>,
}

impl Digest for Md4 {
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
        a = round1(a, b, c, d, x[0], 3);
        d = round1(d, a, b, c, x[1], 7);
        c = round1(c, d, a, b, x[2], 11);
        b = round1(b, c, d, a, x[3], 19);
        a = round1(a, b, c, d, x[4], 3);
        d = round1(d, a, b, c, x[5], 7);
        c = round1(c, d, a, b, x[6], 11);
        b = round1(b, c, d, a, x[7], 19);
        a = round1(a, b, c, d, x[8], 3);
        d = round1(d, a, b, c, x[9], 7);
        c = round1(c, d, a, b, x[10], 11);
        b = round1(b, c, d, a, x[11], 19);
        a = round1(a, b, c, d, x[12], 3);
        d = round1(d, a, b, c, x[13], 7);
        c = round1(c, d, a, b, x[14], 11);
        b = round1(b, c, d, a, x[15], 19);
        a = round2(a, b, c, d, x[0], 3);
        d = round2(d, a, b, c, x[4], 5);
        c = round2(c, d, a, b, x[8], 9);
        b = round2(b, c, d, a, x[12], 13);
        a = round2(a, b, c, d, x[1], 3);
        d = round2(d, a, b, c, x[5], 5);
        c = round2(c, d, a, b, x[9], 9);
        b = round2(b, c, d, a, x[13], 13);
        a = round2(a, b, c, d, x[2], 3);
        d = round2(d, a, b, c, x[6], 5);
        c = round2(c, d, a, b, x[10], 9);
        b = round2(b, c, d, a, x[14], 13);
        a = round2(a, b, c, d, x[3], 3);
        d = round2(d, a, b, c, x[7], 5);
        c = round2(c, d, a, b, x[11], 9);
        b = round2(b, c, d, a, x[15], 13);
        a = round3(a, b, c, d, x[0], 3);
        d = round3(d, a, b, c, x[8], 9);
        c = round3(c, d, a, b, x[4], 11);
        b = round3(b, c, d, a, x[12], 15);
        a = round3(a, b, c, d, x[2], 3);
        d = round3(d, a, b, c, x[10], 9);
        c = round3(c, d, a, b, x[6], 11);
        b = round3(b, c, d, a, x[14], 15);
        a = round3(a, b, c, d, x[1], 3);
        d = round3(d, a, b, c, x[9], 9);
        c = round3(c, d, a, b, x[5], 11);
        b = round3(b, c, d, a, x[13], 15);
        a = round3(a, b, c, d, x[3], 3);
        d = round3(d, a, b, c, x[11], 9);
        c = round3(c, d, a, b, x[7], 11);
        b = round3(b, c, d, a, x[15], 15);
        for (word, add) in state.iter_mut().zip([a, b, c, d]) {
            word[lane] = word[lane].wrapping_add(add);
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
