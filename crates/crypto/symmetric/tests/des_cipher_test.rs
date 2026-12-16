use hc_symmetric::des_cipher;

#[test]
fn test_des_roundtrip() {
    let key = "0123456789abcdef";
    let plaintext = "0123456789abcdef";
    let encrypted = des_cipher::des_encrypt(plaintext, key).unwrap();
    let decrypted = des_cipher::des_decrypt(&encrypted, key).unwrap();
    assert_eq!(decrypted, plaintext);
}

#[test]
fn test_des_known_vector() {
    let key = "0123456789abcdef";
    let plaintext = "4e6f772069732074";
    let encrypted = des_cipher::des_encrypt(plaintext, key).unwrap();
    let decrypted = des_cipher::des_decrypt(&encrypted, key).unwrap();
    assert_eq!(decrypted, plaintext);
}

#[test]
fn test_des_encrypts_the_fips_example() {
    let key = "133457799bbcdff1";
    let encrypted = des_cipher::des_encrypt("0123456789abcdef", key).unwrap();
    assert_eq!(encrypted, "85e813540f0ab405");
    assert_eq!(
        des_cipher::des_decrypt(&encrypted, key).unwrap(),
        "0123456789abcdef"
    );
}

#[test]
fn test_des_encrypts_now_is_t() {
    let encrypted = des_cipher::des_encrypt("4e6f772069732074", "0123456789abcdef").unwrap();
    assert_eq!(encrypted, "3fa40e8a984d4815");
}

#[test]
fn test_tdes_encrypts_three_blocks_with_three_keys() {
    let key = "0123456789abcdef23456789abcdef01456789abcdef0123";
    let plaintext = "54686520717569636b2062726f776e20666f78206a756d70";
    let encrypted = des_cipher::tdes_encrypt(plaintext, key).unwrap();
    assert_eq!(
        encrypted,
        "1ccf23869d09333ecce21c8112256fe668d5c05dd9b6b900"
    );
    assert_eq!(
        des_cipher::tdes_decrypt(&encrypted, key).unwrap(),
        plaintext
    );
}

#[test]
fn test_tdes_with_one_key_three_times_matches_des() {
    let plaintext = "0011223344556677";
    assert_eq!(
        des_cipher::tdes_encrypt(
            plaintext,
            "133457799bbcdff1133457799bbcdff1133457799bbcdff1"
        )
        .unwrap(),
        des_cipher::des_encrypt(plaintext, "133457799bbcdff1").unwrap()
    );
}

#[test]
fn test_des_multi_block() {
    let key = "0123456789abcdef";
    let plaintext = "0123456789abcdef0123456789abcdef";
    let encrypted = des_cipher::des_encrypt(plaintext, key).unwrap();
    let decrypted = des_cipher::des_decrypt(&encrypted, key).unwrap();
    assert_eq!(decrypted, plaintext);
}

#[test]
fn test_tdes_roundtrip() {
    let key = "0123456789abcdef0123456789abcdef0123456789abcdef";
    let plaintext = "0123456789abcdef";
    let encrypted = des_cipher::tdes_encrypt(plaintext, key).unwrap();
    let decrypted = des_cipher::tdes_decrypt(&encrypted, key).unwrap();
    assert_eq!(decrypted, plaintext);
}

#[test]
fn test_tdes_multi_block() {
    let key = "0123456789abcdefaabbccddeeff0011fedcba9876543210";
    let plaintext = "0123456789abcdef0123456789abcdef";
    let encrypted = des_cipher::tdes_encrypt(plaintext, key).unwrap();
    let decrypted = des_cipher::tdes_decrypt(&encrypted, key).unwrap();
    assert_eq!(decrypted, plaintext);
}

#[test]
fn test_des_invalid_key_length() {
    let key = "01234567";
    let plaintext = "0123456789abcdef";
    assert!(des_cipher::des_encrypt(plaintext, key).is_err());
}

#[test]
fn test_des_invalid_input_length() {
    let key = "0123456789abcdef";
    let plaintext = "0123456789ab";
    assert!(des_cipher::des_encrypt(plaintext, key).is_err());
}

#[test]
fn test_tdes_invalid_key_length() {
    let key = "0123456789abcdef";
    let plaintext = "0123456789abcdef";
    assert!(des_cipher::tdes_encrypt(plaintext, key).is_err());
}

#[test]
fn test_des_empty_input() {
    let key = "0123456789abcdef";
    assert!(des_cipher::des_encrypt("", key).is_err());
}

#[test]
fn decode_des_hex_with_limit_rejects_oversized_dump() {
    let err = des_cipher::decode_des_hex_with_limit("41424344", 2).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn decode_des_hex_with_limit_accepts_dump_at_limit() {
    let data = des_cipher::decode_des_hex_with_limit("4142", 2).unwrap();
    assert_eq!(data, b"AB");
}

#[test]
fn decode_des_hex_with_limit_accepts_empty() {
    let data = des_cipher::decode_des_hex_with_limit("", 16).unwrap();
    assert!(data.is_empty());
}

#[test]
fn decode_des_hex_with_limit_rejects_invalid_hex() {
    let err = des_cipher::decode_des_hex_with_limit("zz", 16).unwrap_err();
    assert!(!err.to_string().contains("Denial of Service"));
}

#[test]
fn des_encrypt_rejects_oversized_key_hex() {
    let key = "00".repeat(9);
    let plaintext = "0123456789abcdef";
    let err = des_cipher::des_encrypt(plaintext, &key).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn tdes_encrypt_rejects_oversized_key_hex() {
    let key = "00".repeat(25);
    let plaintext = "0123456789abcdef";
    let err = des_cipher::tdes_encrypt(plaintext, &key).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}
