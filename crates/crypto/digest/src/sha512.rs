use crate::Digest;
use sha2::Digest as _;

#[derive(Clone)]
pub struct Sha384(sha2::Sha384);

impl Digest for Sha384 {
    type Output = [u8; 48];
    const OUTPUT_SIZE: usize = 48;
    const BLOCK_SIZE: usize = 128;

    fn new() -> Self {
        Self(sha2::Sha384::new())
    }

    fn update(&mut self, data: &[u8]) {
        self.0.update(data);
    }

    fn finalize(self) -> Self::Output {
        self.0.finalize().into()
    }

    fn digest(data: &[u8]) -> Self::Output {
        sha2::Sha384::digest(data).into()
    }
}

#[derive(Clone)]
pub struct Sha512(sha2::Sha512);

impl Digest for Sha512 {
    type Output = [u8; 64];
    const OUTPUT_SIZE: usize = 64;
    const BLOCK_SIZE: usize = 128;

    fn new() -> Self {
        Self(sha2::Sha512::new())
    }

    fn update(&mut self, data: &[u8]) {
        self.0.update(data);
    }

    fn finalize(self) -> Self::Output {
        self.0.finalize().into()
    }

    fn digest(data: &[u8]) -> Self::Output {
        sha2::Sha512::digest(data).into()
    }
}
