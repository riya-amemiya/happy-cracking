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

#[test]
fn decode_to_slice_decodes_into_a_slice_of_half_the_length() {
    let encoded = hex::encode_bytes(&(0u8..=255).collect::<Vec<u8>>());
    let mut decoded = [0u8; 256];
    assert!(hex::decode_to_slice(encoded.as_bytes(), &mut decoded));
    assert_eq!(decoded.to_vec(), (0u8..=255).collect::<Vec<u8>>());
}

#[test]
fn decode_to_slice_refuses_a_slice_of_another_length() {
    let mut decoded = [0u8; 5];
    assert!(!hex::decode_to_slice(b"666c6167", &mut decoded[..3]));
    assert!(!hex::decode_to_slice(b"666c6167", &mut decoded[..]));
    assert!(!hex::decode_to_slice(b"666c616", &mut decoded[..3]));
}

#[test]
fn decode_to_slice_refuses_a_character_that_is_not_a_hex_digit() {
    let mut encoded = "ab".repeat(64).into_bytes();
    encoded[40] = b'z';
    let mut decoded = [0u8; 64];
    assert!(!hex::decode_to_slice(&encoded, &mut decoded));
}

#[test]
fn decode_to_slice_reads_every_hex_digit_and_refuses_every_other_byte() {
    let mut decoded = [0u8; 1];
    for byte in 0..=u8::MAX {
        let value = char::from(byte).to_digit(16);
        for (pair, expected) in [([byte, b'0'], value.map(|v| v << 4)), ([b'0', byte], value)] {
            assert_eq!(
                hex::decode_to_slice(&pair, &mut decoded),
                expected.is_some(),
                "byte {byte:#04x}"
            );
            if let Some(expected) = expected {
                assert_eq!(u32::from(decoded[0]), expected, "byte {byte:#04x}");
            }
        }
    }
}

#[test]
fn decode_to_slice_refuses_a_bad_byte_at_any_position_of_a_long_input() {
    let raw: Vec<u8> = (0u8..=255).cycle().take(200).collect();
    let encoded = hex::encode_bytes(&raw).into_bytes();
    let mut decoded = vec![0u8; raw.len()];
    for at in [0, 1, 31, 32, 63, 64, 127, 128, 255, 256, 398, 399] {
        for bad in [b'/', b':', b'@', b'G', b'`', b'g', b' ', 0x80, 0xc6] {
            let mut broken = encoded.clone();
            broken[at] = bad;
            assert!(
                !hex::decode_to_slice(&broken, &mut decoded),
                "byte {bad:#04x} at {at}"
            );
        }
    }
    assert!(hex::decode_to_slice(&encoded, &mut decoded));
    assert_eq!(decoded, raw);
}

#[test]
fn encode_to_slice_encodes_into_a_slice_of_twice_the_length() {
    let raw: Vec<u8> = (0u8..=255).collect();
    let mut encoded = [0u8; 512];
    assert!(hex::encode_to_slice(&raw, &mut encoded));
    assert_eq!(encoded.to_vec(), hex::encode_bytes(&raw).into_bytes());
}

#[test]
fn encode_to_slice_refuses_a_slice_of_another_length() {
    let mut encoded = [0u8; 9];
    assert!(!hex::encode_to_slice(b"flag", &mut encoded[..7]));
    assert!(!hex::encode_to_slice(b"flag", &mut encoded[..]));
}
