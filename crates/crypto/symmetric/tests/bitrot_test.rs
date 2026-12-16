use hc_symmetric::bitrot;

#[test]
fn test_rotate_left_8_by_1() {
    // 0x80 (10000000) rotl 1 = 0x01 (00000001)
    let result = bitrot::rotate_left(&[0x80], 1, 8).unwrap();
    assert_eq!(result, vec![0x01]);
}

#[test]
fn test_rotate_right_8_by_1() {
    // 0x01 (00000001) rotr 1 = 0x80 (10000000)
    let result = bitrot::rotate_right(&[0x01], 1, 8).unwrap();
    assert_eq!(result, vec![0x80]);
}

#[test]
fn test_rotate_left_roundtrip_8() {
    let data = vec![0xAB, 0xCD];
    let rotated = bitrot::rotate_left(&data, 3, 8).unwrap();
    let restored = bitrot::rotate_right(&rotated, 3, 8).unwrap();
    assert_eq!(restored, data);
}

#[test]
fn test_rotate_left_8_full_rotation() {
    let data = vec![0xAB];
    let result = bitrot::rotate_left(&data, 8, 8).unwrap();
    assert_eq!(result, data);
}

#[test]
fn test_rotate_right_8_full_rotation() {
    let data = vec![0xCD];
    let result = bitrot::rotate_right(&data, 8, 8).unwrap();
    assert_eq!(result, data);
}

#[test]
fn test_rotate_left_16() {
    // 0x0001 rotl 1 = 0x0002
    let result = bitrot::rotate_left(&[0x00, 0x01], 1, 16).unwrap();
    assert_eq!(result, vec![0x00, 0x02]);
}

#[test]
fn test_rotate_right_16() {
    // 0x0002 rotr 1 = 0x0001
    let result = bitrot::rotate_right(&[0x00, 0x02], 1, 16).unwrap();
    assert_eq!(result, vec![0x00, 0x01]);
}

#[test]
fn test_rotate_left_roundtrip_16() {
    let data = vec![0xAB, 0xCD];
    let rotated = bitrot::rotate_left(&data, 5, 16).unwrap();
    let restored = bitrot::rotate_right(&rotated, 5, 16).unwrap();
    assert_eq!(restored, data);
}

#[test]
fn test_rotate_left_32() {
    // 0x00000001 rotl 1 = 0x00000002
    let result = bitrot::rotate_left(&[0x00, 0x00, 0x00, 0x01], 1, 32).unwrap();
    assert_eq!(result, vec![0x00, 0x00, 0x00, 0x02]);
}

#[test]
fn test_rotate_right_32() {
    // 0x00000002 rotr 1 = 0x00000001
    let result = bitrot::rotate_right(&[0x00, 0x00, 0x00, 0x02], 1, 32).unwrap();
    assert_eq!(result, vec![0x00, 0x00, 0x00, 0x01]);
}

#[test]
fn test_rotate_left_roundtrip_32() {
    let data = vec![0xDE, 0xAD, 0xBE, 0xEF];
    let rotated = bitrot::rotate_left(&data, 13, 32).unwrap();
    let restored = bitrot::rotate_right(&rotated, 13, 32).unwrap();
    assert_eq!(restored, data);
}

#[test]
fn test_empty_input() {
    let result = bitrot::rotate_left(&[], 1, 8).unwrap();
    assert!(result.is_empty());
}

#[test]
fn test_invalid_width() {
    let result = bitrot::rotate_left(&[0xFF], 1, 7);
    assert!(result.is_err());
}

#[test]
fn test_invalid_16_alignment() {
    let result = bitrot::rotate_left(&[0xFF], 1, 16);
    assert!(result.is_err());
}

#[test]
fn test_invalid_32_alignment() {
    let result = bitrot::rotate_left(&[0xFF, 0xFF], 1, 32);
    assert!(result.is_err());
}

#[test]
fn test_multiple_bytes_8() {
    let data = vec![0xFF, 0x00, 0xAA];
    let left = bitrot::rotate_left(&data, 4, 8).unwrap();
    let right = bitrot::rotate_right(&left, 4, 8).unwrap();
    assert_eq!(right, data);
}

#[test]
fn decode_bitrot_hex_with_limit_rejects_oversized_dump() {
    let err = bitrot::decode_bitrot_hex_with_limit("41424344", 2).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn decode_bitrot_hex_with_limit_accepts_dump_at_limit() {
    let data = bitrot::decode_bitrot_hex_with_limit("4142", 2).unwrap();
    assert_eq!(data, b"AB");
}

#[test]
fn decode_bitrot_hex_with_limit_accepts_empty() {
    let data = bitrot::decode_bitrot_hex_with_limit("", 16).unwrap();
    assert!(data.is_empty());
}

#[test]
fn decode_bitrot_hex_with_limit_rejects_invalid_hex() {
    let err = bitrot::decode_bitrot_hex_with_limit("zz", 16).unwrap_err();
    assert!(!err.to_string().contains("Denial of Service"));
}

#[test]
fn rotate_left_hex_matches_hex_crate_lowercase() {
    let data = bitrot::decode_bitrot_hex_with_limit("deadbeef", 16).unwrap();
    let rotated = bitrot::rotate_left(&data, 1, 32).unwrap();
    let got = bitrot::rotate_left_hex("deadbeef", 1, 32).unwrap();
    assert_eq!(got, hc_encoding::hex::encode_bytes(&rotated));
    assert_eq!(got, got.to_ascii_lowercase());
}

#[test]
fn rotate_left_hex_accepts_uppercase() {
    let lower = bitrot::rotate_left_hex("deadbeef", 1, 32).unwrap();
    let upper = bitrot::rotate_left_hex("DEADBEEF", 1, 32).unwrap();
    assert_eq!(lower, upper);
}

#[test]
fn rotate_right_hex_roundtrip() {
    let rotated = bitrot::rotate_left_hex("cafebabe", 7, 32).unwrap();
    let restored = bitrot::rotate_right_hex(&rotated, 7, 32).unwrap();
    assert_eq!(restored, "cafebabe");
}

#[test]
fn rotate_left_hex_empty() {
    assert_eq!(bitrot::rotate_left_hex("", 1, 8).unwrap(), "");
}
