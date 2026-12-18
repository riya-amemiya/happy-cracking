use std::array::from_fn;

use hc_aes::{Aes, HybridAes, TableAes};
use hc_encoding::hex::decode_hex;

fn block(hex: &str) -> [u8; 16] {
    decode_hex(hex).unwrap().try_into().unwrap()
}

const PLAINTEXT: &str = "00112233445566778899aabbccddeeff";

const VECTORS: [(&str, &str); 3] = [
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

#[test]
fn table_aes_encrypts_the_fips_197_examples() {
    for (key, expected) in VECTORS {
        let cipher = TableAes::new(&decode_hex(key).unwrap()).unwrap();
        let mut data = block(PLAINTEXT);
        cipher.encrypt_block(&mut data);
        assert_eq!(data, block(expected));
    }
}

#[test]
fn table_aes_decrypts_the_fips_197_examples() {
    for (key, ciphertext) in VECTORS {
        let cipher = TableAes::new(&decode_hex(key).unwrap()).unwrap();
        let mut data = block(ciphertext);
        cipher.decrypt_block(&mut data);
        assert_eq!(data, block(PLAINTEXT));
    }
}

#[test]
fn aes_encrypts_and_decrypts_the_fips_197_examples() {
    for (key, expected) in VECTORS {
        let cipher = Aes::new(&decode_hex(key).unwrap()).unwrap();
        let mut data = [block(PLAINTEXT); 3];
        cipher.encrypt_blocks(&mut data);
        assert_eq!(data, [block(expected); 3]);
        cipher.decrypt_blocks(&mut data);
        assert_eq!(data, [block(PLAINTEXT); 3]);
    }
}

#[test]
fn aes_rejects_keys_of_other_lengths() {
    for len in [0, 15, 17, 20, 31, 33, 64] {
        assert!(Aes::new(&vec![0; len]).is_none());
        assert!(TableAes::new(&vec![0; len]).is_none());
    }
}

struct XorShift(u64);

impl XorShift {
    fn byte(&mut self) -> u8 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 as u8
    }

    fn fill(&mut self, bytes: &mut [u8]) {
        for byte in bytes {
            *byte = self.byte();
        }
    }
}

fn compare_with_one_block_at_a_time(
    apply: fn(&HybridAes, &TableAes, &mut [[u8; 16]]),
    apply_block: fn(&TableAes, &mut [u8; 16]),
) {
    let mut random = XorShift(0x2545_f491_4f6c_dd1d);
    for key_len in [16, 24, 32] {
        let mut key = vec![0; key_len];
        random.fill(&mut key);
        let hybrid = HybridAes::new(&key).unwrap();
        let table = TableAes::new(&key).unwrap();
        for len in 0..=60 {
            let mut blocks = vec![[0; 16]; len];
            random.fill(blocks.as_flattened_mut());
            let mut expected = blocks.clone();
            for block in &mut expected {
                apply_block(&table, block);
            }
            apply(&hybrid, &table, &mut blocks);
            assert_eq!(blocks, expected, "key of {key_len} bytes, {len} blocks");
        }
    }
}

#[test]
fn hybrid_aes_encrypts_runs_of_blocks_like_table_aes() {
    compare_with_one_block_at_a_time(
        |hybrid, _, blocks| hybrid.encrypt_blocks(blocks),
        TableAes::encrypt_block,
    );
}

#[test]
fn hybrid_aes_decrypts_runs_of_blocks_like_table_aes() {
    compare_with_one_block_at_a_time(
        |hybrid, _, blocks| hybrid.decrypt_blocks(blocks),
        TableAes::decrypt_block,
    );
}

#[test]
fn table_aes_encrypts_runs_of_blocks_like_one_block_at_a_time() {
    compare_with_one_block_at_a_time(
        |_, table, blocks| table.encrypt_blocks(blocks),
        TableAes::encrypt_block,
    );
}

#[test]
fn table_aes_decrypts_runs_of_blocks_like_one_block_at_a_time() {
    compare_with_one_block_at_a_time(
        |_, table, blocks| table.decrypt_blocks(blocks),
        TableAes::decrypt_block,
    );
}

#[test]
fn table_aes_chains_cbc_blocks_and_returns_the_last_ciphertext_as_the_next_iv() {
    let mut random = XorShift(0x9e37_79b9_7f4a_7c15);
    for key_len in [16, 24, 32] {
        let mut key = vec![0; key_len];
        random.fill(&mut key);
        let cipher = TableAes::new(&key).unwrap();
        let mut iv: [u8; 16] = from_fn(|_| random.byte());
        let mut blocks = vec![[0; 16]; 5];
        random.fill(blocks.as_flattened_mut());
        let mut expected = blocks.clone();
        let mut prev = iv;
        for block in &mut expected {
            for (b, p) in block.iter_mut().zip(prev) {
                *b ^= p;
            }
            cipher.encrypt_block(block);
            prev = *block;
        }
        cipher.cbc_encrypt_blocks(&mut iv, &mut blocks);
        assert_eq!(blocks, expected, "key of {key_len} bytes");
        assert_eq!(iv, prev, "key of {key_len} bytes");
    }
}

#[test]
fn hybrid_aes_xors_the_encrypted_little_endian_counters_into_the_input() {
    let mut random = XorShift(0xd1b5_4a32_d192_ed03);
    for key_len in [16, 24, 32] {
        let mut key = vec![0; key_len];
        random.fill(&mut key);
        let hybrid = HybridAes::new(&key).unwrap();
        let table = TableAes::new(&key).unwrap();
        for first in [1, 0xf0, 0x1_00f5, u128::MAX - 20] {
            for len in [0, 1, 15, 16, 17, 191, 192, 193, 400, 4100] {
                let mut input = vec![0; len];
                random.fill(&mut input);
                let expected: Vec<u8> = input
                    .chunks(16)
                    .zip(0u128..)
                    .flat_map(|(text, index)| {
                        let mut stream = first.wrapping_add(index).to_le_bytes();
                        table.encrypt_block(&mut stream);
                        text.iter()
                            .zip(stream)
                            .map(|(text, key)| text ^ key)
                            .collect::<Vec<_>>()
                    })
                    .collect();
                let mut output = vec![0; len];
                hybrid.apply_ctr_le(first, &input, &mut output);
                assert_eq!(
                    output, expected,
                    "key of {key_len} bytes, counter {first}, {len} bytes"
                );
            }
        }
    }
}
