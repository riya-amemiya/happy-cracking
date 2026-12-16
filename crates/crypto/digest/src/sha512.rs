use crate::Digest;
use crate::buffer::{Buffer, bit_length, oneshot};
use sha2::block_api::compress512;

const INIT_384: [u64; 8] = [
    0xcbbb_9d5d_c105_9ed8,
    0x629a_292a_367c_d507,
    0x9159_015a_3070_dd17,
    0x152f_ecd8_f70e_5939,
    0x6733_2667_ffc0_0b31,
    0x8eb4_4a87_6858_1511,
    0xdb0c_2e0d_64f9_8fa7,
    0x47b5_481d_befa_4fa4,
];

const INIT_512: [u64; 8] = [
    0x6a09_e667_f3bc_c908,
    0xbb67_ae85_84ca_a73b,
    0x3c6e_f372_fe94_f82b,
    0xa54f_f53a_5f1d_36f1,
    0x510e_527f_ade6_82d1,
    0x9b05_688c_2b3e_6c1f,
    0x1f83_d9ab_fb41_bd6b,
    0x5be0_cd19_137e_2179,
];

#[derive(Clone)]
struct Core {
    state: [u64; 8],
    buffer: Buffer<128>,
}

impl Core {
    const fn new(state: [u64; 8]) -> Self {
        Self {
            state,
            buffer: Buffer::new(),
        }
    }

    fn update(&mut self, data: &[u8]) {
        self.buffer
            .update(data, |blocks| compress512(&mut self.state, blocks));
    }

    fn finalize<const N: usize>(mut self) -> [u8; N] {
        let bits = u128::from(self.buffer.bit_length()).to_be_bytes();
        self.buffer
            .finish(bits, |blocks| compress512(&mut self.state, blocks));
        output(self.state)
    }
}

fn oneshot512<const N: usize>(mut state: [u64; 8], data: &[u8]) -> [u8; N] {
    oneshot(data, u128::from(bit_length(data)).to_be_bytes(), |blocks| {
        compress512(&mut state, blocks);
    });
    output(state)
}

fn output<const N: usize>(state: [u64; 8]) -> [u8; N] {
    let mut full = [0; 64];
    for (out, word) in full.as_chunks_mut::<8>().0.iter_mut().zip(state) {
        *out = word.to_be_bytes();
    }
    let mut digest = [0; N];
    digest.copy_from_slice(&full[..N]);
    digest
}

#[derive(Clone)]
pub struct Sha384(Core);

impl Digest for Sha384 {
    type Output = [u8; 48];
    const OUTPUT_SIZE: usize = 48;
    const BLOCK_SIZE: usize = 128;

    fn new() -> Self {
        Self(Core::new(INIT_384))
    }

    fn update(&mut self, data: &[u8]) {
        self.0.update(data);
    }

    fn finalize(self) -> [u8; 48] {
        self.0.finalize()
    }

    fn digest(data: &[u8]) -> [u8; 48] {
        oneshot512(INIT_384, data)
    }
}

#[derive(Clone)]
pub struct Sha512(Core);

impl Digest for Sha512 {
    type Output = [u8; 64];
    const OUTPUT_SIZE: usize = 64;
    const BLOCK_SIZE: usize = 128;

    fn new() -> Self {
        Self(Core::new(INIT_512))
    }

    fn update(&mut self, data: &[u8]) {
        self.0.update(data);
    }

    fn finalize(self) -> [u8; 64] {
        self.0.finalize()
    }

    fn digest(data: &[u8]) -> [u8; 64] {
        oneshot512(INIT_512, data)
    }
}
