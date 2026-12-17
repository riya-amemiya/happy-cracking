use hc_aes::{Aes, TableAes};
use hc_encoding::hex::decode_hex;

fn block(hex: &str) -> [u8; 16] {
    decode_hex(hex).unwrap().try_into().unwrap()
}

fn cipher(key: &str) -> Aes {
    Aes::new(&decode_hex(key).unwrap()).unwrap()
}

const FIPS_PLAINTEXT: &str = "00112233445566778899aabbccddeeff";

const FIPS_VECTORS: [(&str, &str); 3] = [
    (
        "000102030405060708090a0b0c0d0e0f",
        "69c4e0d86a7b0430d8cdb78070b4c55a",
    ),
    (
        "000102030405060708090a0b0c0d0e0f1011121314151617",
        "dda97ca4864cdfe06eaf70a0ec0d7191",
    ),
    (
        "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
        "8ea2b7ca516745bfeafc49904b496089",
    ),
];

const ECB_PLAINTEXT: [&str; 4] = [
    "6bc1bee22e409f96e93d7e117393172a",
    "ae2d8a571e03ac9c9eb76fac45af8e51",
    "30c81c46a35ce411e5fbc1191a0a52ef",
    "f69f2445df4f9b17ad2b417be66c3710",
];

const ECB_VECTORS: [(&str, [&str; 4]); 3] = [
    (
        "2b7e151628aed2a6abf7158809cf4f3c",
        [
            "3ad77bb40d7a3660a89ecaf32466ef97",
            "f5d3d58503b9699de785895a96fdbaaf",
            "43b1cd7f598ece23881b00e3ed030688",
            "7b0c785e27e8ad3f8223207104725dd4",
        ],
    ),
    (
        "8e73b0f7da0e6452c810f32b809079e562f8ead2522c6b7b",
        [
            "bd334f1d6e45f25ff712a214571fa5cc",
            "974104846d0ad3ad7734ecb3ecee4eef",
            "ef7afd2270e2e60adce0ba2face6444e",
            "9a4b41ba738d6c72fb16691603c18e0e",
        ],
    ),
    (
        "603deb1015ca71be2b73aef0857d77811f352c073b6108d72d9810a30914dff4",
        [
            "f3eed1bdb5d2a03c064b5a7e3db181f8",
            "591ccb10d410ed26dc5ba74a31362870",
            "b6ed21b99ca6f4f9f153e7b1beafed1d",
            "23304b7a39f9f3ff067d8d8f9e24ecc7",
        ],
    ),
];

struct XorShift(u64);

impl XorShift {
    fn fill(&mut self, bytes: &mut [u8]) {
        for byte in bytes {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            *byte = self.0 as u8;
        }
    }
}

fn compare_with_table_aes(
    apply: fn(&Aes, &mut [[u8; 16]]),
    apply_table: fn(&TableAes, &mut [u8; 16]),
) {
    let mut random = XorShift(0x9e37_79b9_7f4a_7c15);
    for key_len in [16, 24, 32] {
        let mut key = vec![0; key_len];
        random.fill(&mut key);
        let aes = Aes::new(&key).unwrap();
        let table = TableAes::new(&key).unwrap();
        for len in (1..=20).chain([24, 25, 31, 32, 33, 48, 63, 64, 65, 97, 130]) {
            let mut blocks = vec![[0; 16]; len];
            random.fill(blocks.as_flattened_mut());
            let mut expected = blocks.clone();
            for block in &mut expected {
                apply_table(&table, block);
            }
            apply(&aes, &mut blocks);
            assert_eq!(blocks, expected, "key of {key_len} bytes, {len} blocks");
        }
    }
}

#[test]
fn aes_encrypts_the_fips_197_examples() {
    for (key, expected) in FIPS_VECTORS {
        let mut data = block(FIPS_PLAINTEXT);
        cipher(key).encrypt_block(&mut data);
        assert_eq!(data, block(expected));
    }
}

#[test]
fn aes_decrypts_the_fips_197_examples() {
    for (key, ciphertext) in FIPS_VECTORS {
        let mut data = block(ciphertext);
        cipher(key).decrypt_block(&mut data);
        assert_eq!(data, block(FIPS_PLAINTEXT));
    }
}

#[test]
fn aes_encrypts_the_nist_ecb_vectors() {
    for (key, expected) in ECB_VECTORS {
        let mut data = ECB_PLAINTEXT.map(block);
        cipher(key).encrypt_blocks(&mut data);
        assert_eq!(data, expected.map(block));
    }
}

#[test]
fn aes_decrypts_the_nist_ecb_vectors() {
    for (key, ciphertext) in ECB_VECTORS {
        let mut data = ciphertext.map(block);
        cipher(key).decrypt_blocks(&mut data);
        assert_eq!(data, ECB_PLAINTEXT.map(block));
    }
}

#[test]
fn aes_encrypts_every_batch_length_like_table_aes() {
    compare_with_table_aes(Aes::encrypt_blocks, TableAes::encrypt_block);
}

#[test]
fn aes_decrypts_every_batch_length_like_table_aes() {
    compare_with_table_aes(Aes::decrypt_blocks, TableAes::decrypt_block);
}
