use crate::Digest;
use crate::buffer::{Buffer, bit_length, oneshot};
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
}

fn output(state: [u32; 5]) -> [u8; 20] {
    let mut digest = [0; 20];
    for (out, word) in digest.as_chunks_mut::<4>().0.iter_mut().zip(state) {
        *out = word.to_be_bytes();
    }
    digest
}
