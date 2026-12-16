use crate::Digest;
use sha1::Digest as _;

#[derive(Clone)]
pub struct Sha1(sha1::Sha1);

impl Digest for Sha1 {
    type Output = [u8; 20];
    const OUTPUT_SIZE: usize = 20;
    const BLOCK_SIZE: usize = 64;

    fn new() -> Self {
        Self(sha1::Sha1::new())
    }

    fn update(&mut self, data: &[u8]) {
        self.0.update(data);
    }

    fn finalize(self) -> Self::Output {
        self.0.finalize().into()
    }

    fn digest(data: &[u8]) -> Self::Output {
        sha1::Sha1::digest(data).into()
    }
}
