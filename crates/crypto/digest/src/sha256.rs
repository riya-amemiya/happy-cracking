use crate::Digest;
use sha2::Digest as _;

#[derive(Clone)]
pub struct Sha256(sha2::Sha256);

impl Digest for Sha256 {
    type Output = [u8; 32];
    const OUTPUT_SIZE: usize = 32;
    const BLOCK_SIZE: usize = 64;

    fn new() -> Self {
        Self(sha2::Sha256::new())
    }

    fn update(&mut self, data: &[u8]) {
        self.0.update(data);
    }

    fn finalize(self) -> Self::Output {
        self.0.finalize().into()
    }

    fn digest(data: &[u8]) -> Self::Output {
        sha2::Sha256::digest(data).into()
    }
}

pub fn compress256(state: &mut [u32; 8], blocks: &[[u8; 64]]) {
    sha2::block_api::compress256(state, blocks);
}
