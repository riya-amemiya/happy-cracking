use crate::buffer::{Buffer, bit_length, oneshot};
use crate::lanes::Shifts;
use crate::{Digest, LANES, lanes};

const INIT: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

const K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

const SHIFTS: Shifts = Shifts {
    big0: [2, 13, 22],
    big1: [6, 11, 25],
    small0: [7, 18, 3],
    small1: [17, 19, 10],
};

#[derive(Clone)]
pub struct Sha256 {
    state: [u32; 8],
    buffer: Buffer<64>,
}

impl Digest for Sha256 {
    type Output = [u8; 32];
    const OUTPUT_SIZE: usize = 32;
    const BLOCK_SIZE: usize = 64;

    fn new() -> Self {
        Self {
            state: INIT,
            buffer: Buffer::new(),
        }
    }

    fn update(&mut self, data: &[u8]) {
        self.buffer
            .update(data, |blocks| compress256(&mut self.state, blocks));
    }

    fn finalize(mut self) -> [u8; 32] {
        let bits = self.buffer.bit_length().to_be_bytes();
        self.buffer
            .finish(bits, |blocks| compress256(&mut self.state, blocks));
        output(self.state)
    }

    fn digest(data: &[u8]) -> [u8; 32] {
        let mut state = INIT;
        oneshot(data, bit_length(data).to_be_bytes(), |blocks| {
            compress256(&mut state, blocks);
        });
        output(state)
    }

    fn digest_lanes(messages: [&[u8]; LANES]) -> [[u8; 32]; LANES] {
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

pub fn compress256(state: &mut [u32; 8], blocks: &[[u8; 64]]) {
    sha2::block_api::compress256(state, blocks);
}

fn wide(messages: [&[u8]; LANES]) -> [[u8; 32]; LANES] {
    let length = |message: &[u8]| bit_length(message).to_be_bytes();
    let rounds = |state: &mut [[u32; LANES]; 8], words: &[[u32; LANES]; 16]| {
        lanes::sha2(state, words, &K, &SHIFTS);
    };
    lanes::run(messages, INIT, length, words, rounds)
        .map_or_else(|| messages.map(Sha256::digest), |states| states.map(output))
}

fn words(block: &[u8; 64]) -> [u32; 16] {
    let bytes = block.as_chunks::<4>().0;
    std::array::from_fn(|n| u32::from_be_bytes(bytes[n]))
}

fn output(state: [u32; 8]) -> [u8; 32] {
    let mut digest = [0; 32];
    for (out, word) in digest.as_chunks_mut::<4>().0.iter_mut().zip(state) {
        *out = word.to_be_bytes();
    }
    digest
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::array::from_fn;

    fn lane_messages() -> [Vec<u8>; LANES] {
        from_fn(|lane| (0..300).map(|i| (i * 7 + lane * 31 + 1) as u8).collect())
    }

    #[test]
    fn wide_matches_digest_at_every_length_up_to_300_bytes() {
        let lanes = lane_messages();
        for len in 0..=300 {
            let messages = from_fn(|lane| &lanes[lane][..len]);
            assert_eq!(wide(messages), messages.map(Sha256::digest), "length {len}");
        }
    }

    #[test]
    fn wide_matches_digest_for_different_lengths_of_the_same_block_count() {
        let lanes = lane_messages();
        let lengths = [0, 1, 7, 20, 31, 40, 54, 55];
        let messages = from_fn(|lane| &lanes[lane][..lengths[lane]]);
        assert_eq!(wide(messages), messages.map(Sha256::digest));
    }

    #[test]
    fn wide_matches_digest_for_different_block_counts() {
        let lanes = lane_messages();
        let lengths = [0, 55, 56, 64, 119, 120, 200, 300];
        let messages = from_fn(|lane| &lanes[lane][..lengths[lane]]);
        assert_eq!(wide(messages), messages.map(Sha256::digest));
    }
}
