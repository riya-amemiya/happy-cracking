use std::array::from_fn;

use crate::buffer::{Buffer, bit_length, oneshot};
use crate::{Digest, LANES, lanes};
use sha1::block_api;

pub const INIT: [u32; 5] = [
    0x6745_2301,
    0xefcd_ab89,
    0x98ba_dcfe,
    0x1032_5476,
    0xc3d2_e1f0,
];

pub fn compress(state: &mut [u32; 5], blocks: &[[u8; 64]]) {
    block_api::compress(state, blocks);
}

pub fn compress_lanes(state: &mut [[u32; LANES]; 5], words: &[[u32; LANES]; 16]) {
    let mut w = *words;
    let [mut a, mut b, mut c, mut d, mut e] = *state;
    for t in 0..80 {
        let slot = t % 16;
        if t >= 16 {
            let (near, middle, far, old) =
                (w[(t + 13) % 16], w[(t + 8) % 16], w[(t + 2) % 16], w[slot]);
            w[slot] =
                from_fn(|lane| (near[lane] ^ middle[lane] ^ far[lane] ^ old[lane]).rotate_left(1));
        }
        let x = w[slot];
        let next: [u32; LANES] = match t / 20 {
            0 => from_fn(|lane| {
                let chosen = (b[lane] & c[lane]) | (!b[lane] & d[lane]);
                mix(a[lane], chosen, e[lane], 0x5a82_7999, x[lane])
            }),
            2 => from_fn(|lane| {
                let majority = (b[lane] & c[lane]) | (b[lane] & d[lane]) | (c[lane] & d[lane]);
                mix(a[lane], majority, e[lane], 0x8f1b_bcdc, x[lane])
            }),
            quarter => {
                let constant = if quarter == 1 {
                    0x6ed9_eba1
                } else {
                    0xca62_c1d6
                };
                from_fn(|lane| {
                    let parity = b[lane] ^ c[lane] ^ d[lane];
                    mix(a[lane], parity, e[lane], constant, x[lane])
                })
            }
        };
        e = d;
        d = c;
        c = b.map(|word| word.rotate_left(30));
        b = a;
        a = next;
    }
    for (word, add) in state.iter_mut().zip([a, b, c, d, e]) {
        *word = from_fn(|lane| word[lane].wrapping_add(add[lane]));
    }
}

const fn mix(a: u32, f: u32, e: u32, k: u32, w: u32) -> u32 {
    a.rotate_left(5)
        .wrapping_add(f)
        .wrapping_add(e)
        .wrapping_add(k)
        .wrapping_add(w)
}

#[derive(Clone)]
pub struct Sha1 {
    state: [u32; 5],
    buffer: Buffer<64>,
}

impl Digest for Sha1 {
    type Output = [u8; 20];
    const OUTPUT_SIZE: usize = 20;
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

    fn finalize(mut self) -> [u8; 20] {
        let bits = self.buffer.bit_length().to_be_bytes();
        self.buffer
            .finish(bits, |blocks| compress(&mut self.state, blocks));
        output(self.state)
    }

    fn digest(data: &[u8]) -> [u8; 20] {
        let mut state = INIT;
        oneshot(data, bit_length(data).to_be_bytes(), |blocks| {
            compress(&mut state, blocks);
        });
        output(state)
    }

    fn digest_lanes(messages: [&[u8]; LANES]) -> [[u8; 20]; LANES] {
        if Self::batched() {
            wide(messages)
        } else {
            messages.map(Self::digest)
        }
    }

    fn batched() -> bool {
        !lanes::native_sha()
    }
}

fn wide(messages: [&[u8]; LANES]) -> [[u8; 20]; LANES] {
    let length = |message: &[u8]| bit_length(message).to_be_bytes();
    lanes::run(messages, INIT, length, words, compress_lanes)
        .map_or_else(|| messages.map(Sha1::digest), |states| states.map(output))
}

fn words(block: &[u8; 64]) -> [u32; 16] {
    let bytes = block.as_chunks::<4>().0;
    from_fn(|n| u32::from_be_bytes(bytes[n]))
}

fn output(state: [u32; 5]) -> [u8; 20] {
    let mut digest = [0; 20];
    for (out, word) in digest.as_chunks_mut::<4>().0.iter_mut().zip(state) {
        *out = word.to_be_bytes();
    }
    digest
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lane_messages() -> [Vec<u8>; LANES] {
        from_fn(|lane| (0..300).map(|i| (i * 7 + lane * 31 + 1) as u8).collect())
    }

    #[test]
    fn wide_matches_digest_at_every_length_up_to_300_bytes() {
        let lanes = lane_messages();
        for len in 0..=300 {
            let messages = from_fn(|lane| &lanes[lane][..len]);
            assert_eq!(wide(messages), messages.map(Sha1::digest), "length {len}");
        }
    }

    #[test]
    fn wide_matches_digest_for_different_lengths_of_the_same_block_count() {
        let lanes = lane_messages();
        let lengths = [0, 1, 7, 20, 31, 40, 54, 55];
        let messages = from_fn(|lane| &lanes[lane][..lengths[lane]]);
        assert_eq!(wide(messages), messages.map(Sha1::digest));
    }

    #[test]
    fn wide_matches_digest_for_different_block_counts() {
        let lanes = lane_messages();
        let lengths = [0, 55, 56, 64, 119, 120, 200, 300];
        let messages = from_fn(|lane| &lanes[lane][..lengths[lane]]);
        assert_eq!(wide(messages), messages.map(Sha1::digest));
    }

    #[test]
    fn compress_lanes_matches_compress() {
        let lanes = lane_messages();
        let blocks: [[u8; 64]; LANES] =
            from_fn(|lane| *lanes[lane][lane..].first_chunk::<64>().unwrap());
        let mut state = INIT.map(|word| [word; LANES]);
        let loaded = blocks.map(|block| words(&block));
        compress_lanes(&mut state, &from_fn(|n| from_fn(|lane| loaded[lane][n])));
        for (lane, block) in blocks.iter().enumerate() {
            let mut expected = INIT;
            compress(&mut expected, std::slice::from_ref(block));
            assert_eq!(from_fn(|n| state[n][lane]), expected);
        }
    }
}
