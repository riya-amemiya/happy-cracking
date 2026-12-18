use hc_symmetric::aes_cipher;
use std::fmt::Write as _;

#[test]
fn test_ecb_roundtrip() {
    let key = "00112233445566778899aabbccddeeff";
    let plaintext = "00112233445566778899aabbccddeeff";
    let encrypted = aes_cipher::ecb_encrypt(plaintext, key).unwrap();
    let decrypted = aes_cipher::ecb_decrypt(&encrypted, key).unwrap();
    assert_eq!(decrypted, plaintext);
}

#[test]
fn test_ecb_known_vector() {
    // NIST AES-128 ECB test vector
    let key = "2b7e151628aed2a6abf7158809cf4f3c";
    let plaintext = "6bc1bee22e409f96e93d7e117393172a";
    let expected = "3ad77bb40d7a3660a89ecaf32466ef97";
    let result = aes_cipher::ecb_encrypt(plaintext, key).unwrap();
    assert_eq!(result, expected);
}

#[test]
fn test_ecb_decrypt_known_vector() {
    let key = "2b7e151628aed2a6abf7158809cf4f3c";
    let ciphertext = "3ad77bb40d7a3660a89ecaf32466ef97";
    let expected = "6bc1bee22e409f96e93d7e117393172a";
    let result = aes_cipher::ecb_decrypt(ciphertext, key).unwrap();
    assert_eq!(result, expected);
}

#[test]
fn test_ecb_uppercase_hex_matches_lowercase() {
    let key = "2B7E151628AED2A6ABF7158809CF4F3C";
    let plaintext = "6BC1BEE22E409F96E93D7E117393172A";
    let expected = "3ad77bb40d7a3660a89ecaf32466ef97";
    let result = aes_cipher::ecb_encrypt(plaintext, key).unwrap();
    assert_eq!(result, expected);
}

#[test]
fn test_ecb_multi_block() {
    let key = "00112233445566778899aabbccddeeff";
    let plaintext = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
    let encrypted = aes_cipher::ecb_encrypt(plaintext, key).unwrap();
    let decrypted = aes_cipher::ecb_decrypt(&encrypted, key).unwrap();
    assert_eq!(decrypted, plaintext);
}

#[test]
fn test_cbc_roundtrip() {
    let key = "00112233445566778899aabbccddeeff";
    let iv = "00000000000000000000000000000000";
    let plaintext = "00112233445566778899aabbccddeeff";
    let encrypted = aes_cipher::cbc_encrypt(plaintext, key, iv).unwrap();
    let decrypted = aes_cipher::cbc_decrypt(&encrypted, key, iv).unwrap();
    assert_eq!(decrypted, plaintext);
}

#[test]
fn test_cbc_multi_block_roundtrip() {
    let key = "2b7e151628aed2a6abf7158809cf4f3c";
    let iv = "000102030405060708090a0b0c0d0e0f";
    let plaintext = "6bc1bee22e409f96e93d7e117393172aae2d8a571e03ac9c9eb76fac45af8e51";
    let encrypted = aes_cipher::cbc_encrypt(plaintext, key, iv).unwrap();
    let decrypted = aes_cipher::cbc_decrypt(&encrypted, key, iv).unwrap();
    assert_eq!(decrypted, plaintext);
}

#[test]
fn test_ecb_detect_positive() {
    // Two identical blocks will produce identical ciphertext blocks in ECB mode
    let key = "00112233445566778899aabbccddeeff";
    let plaintext = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
    let encrypted = aes_cipher::ecb_encrypt(plaintext, key).unwrap();
    let (detected, count) = aes_cipher::ecb_detect(&encrypted).unwrap();
    assert!(detected);
    assert_eq!(count, 1);
}

#[test]
fn test_ecb_detect_negative() {
    // CBC mode with non-zero IV should not produce duplicate blocks
    let key = "00112233445566778899aabbccddeeff";
    let iv = "0102030405060708090a0b0c0d0e0f10";
    let plaintext = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
    let encrypted = aes_cipher::cbc_encrypt(plaintext, key, iv).unwrap();
    let (detected, _) = aes_cipher::ecb_detect(&encrypted).unwrap();
    assert!(!detected);
}

#[test]
fn test_invalid_key_length() {
    let key = "0011223344556677";
    let plaintext = "00112233445566778899aabbccddeeff";
    assert!(aes_cipher::ecb_encrypt(plaintext, key).is_err());
}

#[test]
fn test_invalid_input_length() {
    let key = "00112233445566778899aabbccddeeff";
    let plaintext = "001122334455";
    assert!(aes_cipher::ecb_encrypt(plaintext, key).is_err());
}

#[test]
fn ecb_encrypt_rejects_invalid_hex() {
    let key = "00112233445566778899aabbccddeeff";
    let plaintext = "zz".repeat(16);
    let err = aes_cipher::ecb_encrypt(&plaintext, key).unwrap_err();
    assert!(err.to_string().contains("Failed to decode hex input"));
}

#[test]
fn test_invalid_iv_length() {
    let key = "00112233445566778899aabbccddeeff";
    let iv = "0011223344556677";
    let plaintext = "00112233445566778899aabbccddeeff";
    assert!(aes_cipher::cbc_encrypt(plaintext, key, iv).is_err());
}

#[test]
fn decode_aes_hex_with_limit_rejects_oversized_dump() {
    let err = aes_cipher::decode_aes_hex_with_limit("41424344", 2).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn decode_aes_hex_with_limit_accepts_dump_at_limit() {
    let data = aes_cipher::decode_aes_hex_with_limit("4142", 2).unwrap();
    assert_eq!(data, b"AB");
}

#[test]
fn decode_aes_hex_with_limit_accepts_empty() {
    let data = aes_cipher::decode_aes_hex_with_limit("", 16).unwrap();
    assert!(data.is_empty());
}

#[test]
fn decode_aes_hex_with_limit_rejects_invalid_hex() {
    let err = aes_cipher::decode_aes_hex_with_limit("zz", 16).unwrap_err();
    assert!(!err.to_string().contains("Denial of Service"));
    assert!(err.to_string().contains("Failed to decode hex input"));
}

#[test]
fn decode_aes_hex_with_limit_accepts_uppercase() {
    let lower = aes_cipher::decode_aes_hex_with_limit("4a4b", 16).unwrap();
    let upper = aes_cipher::decode_aes_hex_with_limit("4A4B", 16).unwrap();
    assert_eq!(lower, b"JK");
    assert_eq!(upper, lower);
    let mixed = aes_cipher::decode_aes_hex_with_limit("48656C6c6F", 16).unwrap();
    assert_eq!(mixed, b"Hello");
}

#[test]
fn ecb_detect_uppercase_duplicate_blocks() {
    let dump = "00112233445566778899aabbccddeeff00112233445566778899AABBCCDDEEFF";
    let (detected, count) = aes_cipher::ecb_detect(dump).unwrap();
    assert!(detected);
    assert_eq!(count, 1);
}

#[test]
fn ecb_encrypt_rejects_oversized_key_hex() {
    let key = "00".repeat(17);
    let plaintext = "00112233445566778899aabbccddeeff";
    let err = aes_cipher::ecb_encrypt(plaintext, &key).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn cbc_encrypt_rejects_oversized_iv_hex() {
    let key = "00112233445566778899aabbccddeeff";
    let iv = "00".repeat(17);
    let plaintext = "00112233445566778899aabbccddeeff";
    let err = aes_cipher::cbc_encrypt(plaintext, key, &iv).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn ecb_encrypts_every_block_of_an_input_longer_than_one_chunk() {
    let key = "2b7e151628aed2a6abf7158809cf4f3c";
    let plaintext = "6bc1bee22e409f96e93d7e117393172a".repeat(600);
    let result = aes_cipher::ecb_encrypt(&plaintext, key).unwrap();
    assert_eq!(result, "3ad77bb40d7a3660a89ecaf32466ef97".repeat(600));
    assert_eq!(aes_cipher::ecb_decrypt(&result, key).unwrap(), plaintext);
}

#[test]
fn ecb_encrypts_and_decrypts_inputs_long_enough_for_the_hybrid_cipher() {
    let key = "2b7e151628aed2a6abf7158809cf4f3c";
    let plaintext = (0..2100u32).fold(String::new(), |mut text, i| {
        write!(text, "{i:032x}").unwrap();
        text
    });
    let encrypted = aes_cipher::ecb_encrypt(&plaintext, key).unwrap();
    for (i, block) in encrypted.as_bytes().chunks(32).enumerate() {
        let single = aes_cipher::ecb_encrypt(&format!("{i:032x}"), key).unwrap();
        assert_eq!(single.as_bytes(), block, "block {i}");
    }
    assert_eq!(aes_cipher::ecb_decrypt(&encrypted, key).unwrap(), plaintext);
}

#[test]
fn cbc_decrypts_inputs_long_enough_for_the_hybrid_cipher() {
    let key = "2b7e151628aed2a6abf7158809cf4f3c";
    let iv = "000102030405060708090a0b0c0d0e0f";
    let plaintext = (0..2100u32).fold(String::new(), |mut text, i| {
        write!(text, "{i:032x}").unwrap();
        text
    });
    let encrypted = aes_cipher::cbc_encrypt(&plaintext, key, iv).unwrap();
    assert_eq!(
        aes_cipher::cbc_decrypt(&encrypted, key, iv).unwrap(),
        plaintext
    );
}

#[test]
fn cbc_chains_blocks_across_chunks() {
    let key = "2b7e151628aed2a6abf7158809cf4f3c";
    let iv = "000102030405060708090a0b0c0d0e0f";
    let plaintext = (0..600u32).fold(String::new(), |mut text, i| {
        write!(text, "{i:032x}").unwrap();
        text
    });
    let encrypted = aes_cipher::cbc_encrypt(&plaintext, key, iv).unwrap();
    let blocks: Vec<&str> = encrypted
        .as_bytes()
        .chunks(32)
        .map(|c| std::str::from_utf8(c).unwrap())
        .collect();
    for i in 1..blocks.len() {
        let previous = u128::from_str_radix(blocks[i - 1], 16).unwrap();
        let block = (i as u128) ^ previous;
        let single = aes_cipher::ecb_encrypt(&format!("{block:032x}"), key).unwrap();
        assert_eq!(single, blocks[i]);
    }
    assert_eq!(
        aes_cipher::cbc_decrypt(&encrypted, key, iv).unwrap(),
        plaintext
    );
}

#[test]
fn ecb_encrypt_rejects_invalid_hex_after_the_first_chunk() {
    let key = "2b7e151628aed2a6abf7158809cf4f3c";
    let mut plaintext = "6bc1bee22e409f96e93d7e117393172a".repeat(600);
    plaintext.replace_range(9000..9001, "z");
    let err = aes_cipher::ecb_encrypt(&plaintext, key).unwrap_err();
    assert!(err.to_string().contains("Failed to decode hex input"));
}
