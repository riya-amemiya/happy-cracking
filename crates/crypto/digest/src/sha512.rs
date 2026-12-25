use crate::buffer::{Buffer, bit_length, oneshot};
use crate::lanes::Shifts;
use crate::{Digest, LANES, lanes};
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

const K: [u64; 80] = [
    0x428a_2f98_d728_ae22,
    0x7137_4491_23ef_65cd,
    0xb5c0_fbcf_ec4d_3b2f,
    0xe9b5_dba5_8189_dbbc,
    0x3956_c25b_f348_b538,
    0x59f1_11f1_b605_d019,
    0x923f_82a4_af19_4f9b,
    0xab1c_5ed5_da6d_8118,
    0xd807_aa98_a303_0242,
    0x1283_5b01_4570_6fbe,
    0x2431_85be_4ee4_b28c,
    0x550c_7dc3_d5ff_b4e2,
    0x72be_5d74_f27b_896f,
    0x80de_b1fe_3b16_96b1,
    0x9bdc_06a7_25c7_1235,
    0xc19b_f174_cf69_2694,
    0xe49b_69c1_9ef1_4ad2,
    0xefbe_4786_384f_25e3,
    0x0fc1_9dc6_8b8c_d5b5,
    0x240c_a1cc_77ac_9c65,
    0x2de9_2c6f_592b_0275,
    0x4a74_84aa_6ea6_e483,
    0x5cb0_a9dc_bd41_fbd4,
    0x76f9_88da_8311_53b5,
    0x983e_5152_ee66_dfab,
    0xa831_c66d_2db4_3210,
    0xb003_27c8_98fb_213f,
    0xbf59_7fc7_beef_0ee4,
    0xc6e0_0bf3_3da8_8fc2,
    0xd5a7_9147_930a_a725,
    0x06ca_6351_e003_826f,
    0x1429_2967_0a0e_6e70,
    0x27b7_0a85_46d2_2ffc,
    0x2e1b_2138_5c26_c926,
    0x4d2c_6dfc_5ac4_2aed,
    0x5338_0d13_9d95_b3df,
    0x650a_7354_8baf_63de,
    0x766a_0abb_3c77_b2a8,
    0x81c2_c92e_47ed_aee6,
    0x9272_2c85_1482_353b,
    0xa2bf_e8a1_4cf1_0364,
    0xa81a_664b_bc42_3001,
    0xc24b_8b70_d0f8_9791,
    0xc76c_51a3_0654_be30,
    0xd192_e819_d6ef_5218,
    0xd699_0624_5565_a910,
    0xf40e_3585_5771_202a,
    0x106a_a070_32bb_d1b8,
    0x19a4_c116_b8d2_d0c8,
    0x1e37_6c08_5141_ab53,
    0x2748_774c_df8e_eb99,
    0x34b0_bcb5_e19b_48a8,
    0x391c_0cb3_c5c9_5a63,
    0x4ed8_aa4a_e341_8acb,
    0x5b9c_ca4f_7763_e373,
    0x682e_6ff3_d6b2_b8a3,
    0x748f_82ee_5def_b2fc,
    0x78a5_636f_4317_2f60,
    0x84c8_7814_a1f0_ab72,
    0x8cc7_0208_1a64_39ec,
    0x90be_fffa_2363_1e28,
    0xa450_6ceb_de82_bde9,
    0xbef9_a3f7_b2c6_7915,
    0xc671_78f2_e372_532b,
    0xca27_3ece_ea26_619c,
    0xd186_b8c7_21c0_c207,
    0xeada_7dd6_cde0_eb1e,
    0xf57d_4f7f_ee6e_d178,
    0x06f0_67aa_7217_6fba,
    0x0a63_7dc5_a2c8_98a6,
    0x113f_9804_bef9_0dae,
    0x1b71_0b35_131c_471b,
    0x28db_77f5_2304_7d84,
    0x32ca_ab7b_40c7_2493,
    0x3c9e_be0a_15c9_bebc,
    0x431d_67c4_9c10_0d4c,
    0x4cc5_d4be_cb3e_42b6,
    0x597f_299c_fc65_7e2a,
    0x5fcb_6fab_3ad6_faec,
    0x6c44_198c_4a47_5817,
];

const SHIFTS: Shifts = Shifts {
    big0: [28, 34, 39],
    big1: [14, 18, 41],
    small0: [1, 8, 7],
    small1: [19, 61, 6],
};

fn wide<const N: usize>(
    init: [u64; 8],
    messages: [&[u8]; LANES],
    single: impl Fn(&[u8]) -> [u8; N],
) -> [[u8; N]; LANES] {
    let length = |message: &[u8]| u128::from(bit_length(message)).to_be_bytes();
    let words = |block: &[u8; 128]| -> [u64; 16] {
        let bytes = block.as_chunks::<8>().0;
        std::array::from_fn(|n| u64::from_be_bytes(bytes[n]))
    };
    let rounds = |state: &mut [[u64; LANES]; 8], words: &[[u64; LANES]; 16]| {
        lanes::sha2(state, words, &K, &SHIFTS);
    };
    lanes::run(messages, init, length, words, rounds)
        .map_or_else(|| messages.map(single), |states| states.map(output))
}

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

    fn digest_lanes(messages: [&[u8]; LANES]) -> [[u8; 48]; LANES] {
        if Self::batched() {
            wide(INIT_384, messages, Self::digest)
        } else {
            messages.map(Self::digest)
        }
    }

    fn batched() -> bool {
        !lanes::native_sha512()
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

    fn digest_lanes(messages: [&[u8]; LANES]) -> [[u8; 64]; LANES] {
        if Self::batched() {
            wide(INIT_512, messages, Self::digest)
        } else {
            messages.map(Self::digest)
        }
    }

    fn batched() -> bool {
        !lanes::native_sha512()
    }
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
            assert_eq!(
                wide(INIT_512, messages, Sha512::digest),
                messages.map(Sha512::digest),
                "length {len}"
            );
            assert_eq!(
                wide(INIT_384, messages, Sha384::digest),
                messages.map(Sha384::digest),
                "length {len}"
            );
        }
    }

    #[test]
    fn wide_matches_digest_for_different_lengths_of_the_same_block_count() {
        let lanes = lane_messages();
        let lengths = [0, 1, 7, 20, 31, 64, 110, 111];
        let messages = from_fn(|lane| &lanes[lane][..lengths[lane]]);
        assert_eq!(
            wide(INIT_512, messages, Sha512::digest),
            messages.map(Sha512::digest)
        );
    }

    #[test]
    fn wide_matches_digest_for_different_block_counts() {
        let lanes = lane_messages();
        let lengths = [0, 111, 112, 128, 239, 240, 256, 300];
        let messages = from_fn(|lane| &lanes[lane][..lengths[lane]]);
        assert_eq!(
            wide(INIT_384, messages, Sha384::digest),
            messages.map(Sha384::digest)
        );
    }
}
