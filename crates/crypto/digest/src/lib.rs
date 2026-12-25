mod buffer;
mod lanes;
pub mod md4;
pub mod md5;
pub mod sha1;
pub mod sha256;
pub mod sha512;

pub use md4::Md4;
pub use md5::Md5;
pub use sha1::Sha1;
pub use sha256::Sha256;
pub use sha512::{Sha384, Sha512};

pub const LANES: usize = 8;

pub trait Digest: Clone {
    type Output: AsRef<[u8]> + Copy;
    const OUTPUT_SIZE: usize;
    const BLOCK_SIZE: usize;

    #[must_use]
    fn new() -> Self;

    fn update(&mut self, data: &[u8]);

    #[must_use]
    fn finalize(self) -> Self::Output;

    #[must_use]
    fn digest(data: &[u8]) -> Self::Output;

    #[must_use]
    fn digest_lanes(messages: [&[u8]; LANES]) -> [Self::Output; LANES] {
        messages.map(Self::digest)
    }

    #[must_use]
    fn batched() -> bool {
        false
    }
}
