use crate::Digest;
use crate::buffer::{Buffer, bit_length, oneshot};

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
}

pub fn compress256(state: &mut [u32; 8], blocks: &[[u8; 64]]) {
    sha2::block_api::compress256(state, blocks);
}

fn output(state: [u32; 8]) -> [u8; 32] {
    let mut digest = [0; 32];
    for (out, word) in digest.as_chunks_mut::<4>().0.iter_mut().zip(state) {
        *out = word.to_be_bytes();
    }
    digest
}
