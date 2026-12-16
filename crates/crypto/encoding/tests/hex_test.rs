use hc_encoding::hex;
use std::fmt::Write as _;

#[test]
fn encode_empty_string() {
    assert_eq!(hex::encode(""), "");
}

#[test]
fn encode_hello() {
    assert_eq!(hex::encode("Hello"), "48656c6c6f");
}

#[test]
fn encode_flag() {
    assert_eq!(hex::encode("flag{hex}"), "666c61677b6865787d");
}

#[test]
fn decode_empty_string() {
    assert_eq!(hex::decode("").unwrap(), "");
}

#[test]
fn decode_hello() {
    assert_eq!(hex::decode("48656c6c6f").unwrap(), "Hello");
}

#[test]
fn decode_flag() {
    assert_eq!(hex::decode("666c61677b6865787d").unwrap(), "flag{hex}");
}

#[test]
fn decode_uppercase() {
    assert_eq!(hex::decode("48454C4C4F").unwrap(), "HELLO");
}

#[test]
fn roundtrip() {
    let original = "CTF{h3x_1s_us3ful}";
    let encoded = hex::encode(original);
    let decoded = hex::decode(&encoded).unwrap();
    assert_eq!(decoded, original);
}

fn byte_by_byte(text: &str) -> String {
    text.bytes().fold(String::new(), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
}

#[test]
fn encode_matches_byte_by_byte_formatting_across_simd_chunk_tails() {
    let alphabet: String = (0u8..=127).map(char::from).collect();
    for len in 0..=40 {
        let s = &alphabet[..len];
        assert_eq!(
            hex::encode(s),
            byte_by_byte(s),
            "encode mismatch at len={len}"
        );
    }
    let long = alphabet.repeat(20);
    assert_eq!(hex::encode(&long), byte_by_byte(&long));
}

#[test]
fn encode_bytes_writes_lowercase_digits() {
    assert_eq!(hex::encode_bytes(&[0x00, 0x7f, 0xab, 0xff]), "007fabff");
}

#[test]
fn decode_hex_reads_both_cases() {
    assert_eq!(
        hex::decode_hex("00Ab7fFF").unwrap(),
        vec![0x00, 0xab, 0x7f, 0xff]
    );
}

#[test]
fn decode_hex_reads_empty_input() {
    assert!(hex::decode_hex("").unwrap().is_empty());
}

#[test]
fn decode_hex_keeps_surrounding_spaces_as_invalid() {
    assert_eq!(
        hex::decode_hex(" 00 ").unwrap_err().to_string(),
        "Invalid character ' ' at position 0"
    );
}

#[test]
fn decode_hex_rejects_odd_length() {
    assert_eq!(
        hex::decode_hex("abc").unwrap_err().to_string(),
        "Odd number of digits"
    );
}

#[test]
fn decode_hex_names_the_first_invalid_character() {
    assert_eq!(
        hex::decode_hex("00zz11").unwrap_err().to_string(),
        "Invalid character 'z' at position 2"
    );
}

#[test]
fn decode_hex_names_an_invalid_character_past_the_simd_chunk() {
    let input = format!("{}g0", "00".repeat(20));
    assert_eq!(
        hex::decode_hex(&input).unwrap_err().to_string(),
        "Invalid character 'g' at position 40"
    );
}

#[test]
fn decode_hex_with_limit_keeps_the_reason_under_its_context() {
    let err = hex::decode_hex_with_limit("0g", 16).unwrap_err();
    assert_eq!(err.to_string(), "Failed to decode hex");
    assert_eq!(
        err.root_cause().to_string(),
        "Invalid character 'g' at position 1"
    );
}

#[test]
fn decode_invalid_hex() {
    assert!(hex::decode("GG").is_err());
}

#[test]
fn decode_odd_length() {
    assert!(hex::decode("ABC").is_err());
}

#[test]
fn decode_hex_with_limit_rejects_oversized_dump() {
    let err = hex::decode_hex_with_limit("41424344", 2).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn decode_hex_with_limit_accepts_dump_at_limit() {
    let data = hex::decode_hex_with_limit("4142", 2).unwrap();
    assert_eq!(data, b"AB");
}

#[test]
fn decode_hex_with_limit_accepts_empty() {
    let data = hex::decode_hex_with_limit("", 16).unwrap();
    assert!(data.is_empty());
}

#[test]
fn decode_hex_with_limit_rejects_invalid_hex() {
    let err = hex::decode_hex_with_limit("zz", 16).unwrap_err();
    assert!(!err.to_string().contains("Denial of Service"));
}

#[test]
fn decode_returns_the_encoded_bytes_across_simd_chunk_tails() {
    let raw: Vec<u8> = (0u8..=255).cycle().take(256).collect();
    for len in 0..=40 {
        let encoded = hex::encode_bytes(&raw[..len]);
        assert_eq!(
            hex::decode_hex_with_limit(&encoded, hex::MAX_HEX_BYTES).unwrap(),
            &raw[..len],
            "decode mismatch at len={len}"
        );
        let upper = encoded.to_ascii_uppercase();
        assert_eq!(
            hex::decode_hex_with_limit(&upper, hex::MAX_HEX_BYTES).unwrap(),
            &raw[..len],
            "uppercase decode mismatch at len={len}"
        );
    }
    let long = raw.repeat(20);
    assert_eq!(
        hex::decode_hex_with_limit(&hex::encode_bytes(&long), hex::MAX_HEX_BYTES).unwrap(),
        long
    );
}

#[test]
fn decode_rejects_invalid_in_simd_chunk() {
    let mut encoded = "ab".repeat(64);
    encoded.replace_range(40..42, "zz");
    assert!(hex::decode(&encoded).is_err());
    encoded.replace_range(0..2, "GG");
    assert!(hex::decode(&encoded).is_err());
}
