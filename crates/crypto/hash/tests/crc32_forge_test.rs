use hc_hash::crc32_forge::{self, MAX_CRC32_TARGET_HEX_LEN};

#[test]
fn test_crc32_compute_known_values() {
    assert_eq!(crc32_forge::crc32_compute(b""), 0x00000000);
    assert_eq!(crc32_forge::crc32_compute(b"hello"), 0x3610a686);
    assert_eq!(crc32_forge::crc32_compute(b"123456789"), 0xcbf43926);
}

#[test]
fn test_forge_deadbeef() {
    let data = b"Hello, World!";
    let target = 0xDEADBEEF_u32;
    let forge_bytes = crc32_forge::forge_crc32(data, target);
    let mut combined = data.to_vec();
    combined.extend_from_slice(&forge_bytes);
    assert_eq!(crc32_forge::crc32_compute(&combined), target);
}

#[test]
fn test_forge_zero_target() {
    let data = b"test data";
    let target = 0x00000000_u32;
    let forge_bytes = crc32_forge::forge_crc32(data, target);
    let mut combined = data.to_vec();
    combined.extend_from_slice(&forge_bytes);
    assert_eq!(crc32_forge::crc32_compute(&combined), target);
}

#[test]
fn test_forge_max_target() {
    let data = b"flag{crc32_forge}";
    let target = 0xFFFFFFFF_u32;
    let forge_bytes = crc32_forge::forge_crc32(data, target);
    let mut combined = data.to_vec();
    combined.extend_from_slice(&forge_bytes);
    assert_eq!(crc32_forge::crc32_compute(&combined), target);
}

#[test]
fn test_forge_empty_data() {
    let data = b"";
    let target = 0x12345678_u32;
    let forge_bytes = crc32_forge::forge_crc32(data, target);
    let mut combined = data.to_vec();
    combined.extend_from_slice(&forge_bytes);
    assert_eq!(crc32_forge::crc32_compute(&combined), target);
}

#[test]
fn test_forge_preserves_original_crc() {
    let data = b"hello";
    let original_crc = crc32_forge::crc32_compute(data);
    let forge_bytes = crc32_forge::forge_crc32(data, original_crc);
    let mut combined = data.to_vec();
    combined.extend_from_slice(&forge_bytes);
    assert_eq!(crc32_forge::crc32_compute(&combined), original_crc);
}

#[test]
fn test_forge_different_data_same_target() {
    let target = 0xCAFEBABE_u32;

    let data1 = b"Alice";
    let forge1 = crc32_forge::forge_crc32(data1, target);
    let mut combined1 = data1.to_vec();
    combined1.extend_from_slice(&forge1);

    let data2 = b"Bob";
    let forge2 = crc32_forge::forge_crc32(data2, target);
    let mut combined2 = data2.to_vec();
    combined2.extend_from_slice(&forge2);

    assert_eq!(crc32_forge::crc32_compute(&combined1), target);
    assert_eq!(crc32_forge::crc32_compute(&combined2), target);
}

#[test]
fn test_forge_ctf_scenario() {
    let flag = b"flag{crc32_is_not_secure}";
    let target = 0x13371337_u32;
    let forge_bytes = crc32_forge::forge_crc32(flag, target);
    let mut payload = flag.to_vec();
    payload.extend_from_slice(&forge_bytes);
    assert_eq!(crc32_forge::crc32_compute(&payload), target);
}

#[test]
fn test_forge_bytes_are_exactly_4() {
    let data = b"test";
    let target = 0xABCDABCD_u32;
    let forge_bytes = crc32_forge::forge_crc32(data, target);
    assert_eq!(forge_bytes.len(), 4);
}

#[test]
fn test_crc32_compute_single_byte() {
    // Single byte 'a' = 0x61
    let crc = crc32_forge::crc32_compute(b"a");
    assert_eq!(crc, 0xe8b7be43);
}

#[test]
fn decode_crc32_hex_with_limit_rejects_oversized_dump() {
    let err = crc32_forge::decode_crc32_hex_with_limit("41424344", 2).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn decode_crc32_hex_with_limit_accepts_dump_at_limit() {
    let data = crc32_forge::decode_crc32_hex_with_limit("4142", 2).unwrap();
    assert_eq!(data, b"AB");
}

#[test]
fn decode_crc32_hex_with_limit_accepts_empty() {
    let data = crc32_forge::decode_crc32_hex_with_limit("", 16).unwrap();
    assert!(data.is_empty());
}

#[test]
fn decode_crc32_hex_with_limit_rejects_invalid_hex() {
    let err = crc32_forge::decode_crc32_hex_with_limit("zz", 16).unwrap_err();
    assert!(!err.to_string().contains("Denial of Service"));
}

#[test]
fn forge_crc32_hex_matches_byte_forge() {
    let data = b"deadbeef";
    let target = 0xCAFE_BABE_u32;
    let from_bytes = crc32_forge::forge_crc32(data, target);
    let from_hex =
        crc32_forge::forge_crc32_hex(&hc_encoding::hex::encode_bytes(data), target).unwrap();
    assert_eq!(from_hex, from_bytes);
    let mut combined = data.to_vec();
    combined.extend_from_slice(&from_hex);
    assert_eq!(crc32_forge::crc32_compute(&combined), target);
}

#[test]
fn forge_crc32_hex_matches_byte_forge_across_remainders() {
    let target = 0xCAFE_BABE_u32;
    for len in 0..=24 {
        let data: Vec<u8> = (0..len).map(|i| (i * 31) as u8).collect();
        let from_bytes = crc32_forge::forge_crc32(&data, target);
        let from_hex =
            crc32_forge::forge_crc32_hex(&hc_encoding::hex::encode_bytes(&data), target).unwrap();
        assert_eq!(from_hex, from_bytes, "len={len}");
        let mut combined = data.clone();
        combined.extend_from_slice(&from_hex);
        assert_eq!(crc32_forge::crc32_compute(&combined), target, "len={len}");
    }
}

#[test]
fn forge_crc32_hex_accepts_uppercase() {
    let target = 0xCAFE_BABE_u32;
    let lower = crc32_forge::forge_crc32_hex("deadbeef", target).unwrap();
    let upper = crc32_forge::forge_crc32_hex("DEADBEEF", target).unwrap();
    assert_eq!(lower, upper);
    assert_eq!(lower, [0x7f, 0xd9, 0xa5, 0xc6]);
}

#[test]
fn forge_crc32_hex_accepts_empty() {
    let suffix = crc32_forge::forge_crc32_hex("", 0x1234_5678).unwrap();
    assert_eq!(suffix, crc32_forge::forge_crc32(b"", 0x1234_5678));
}

#[test]
fn forge_crc32_hex_rejects_invalid() {
    let err = crc32_forge::forge_crc32_hex("zz", 0xDEAD_BEEF)
        .unwrap_err()
        .to_string();
    assert!(err.contains("Invalid hex input"), "unexpected error: {err}");
}

#[test]
fn forge_crc32_hex_rejects_odd_length() {
    let err = crc32_forge::forge_crc32_hex("abc", 0xDEAD_BEEF)
        .unwrap_err()
        .to_string();
    assert!(err.contains("Invalid hex input"), "unexpected error: {err}");
}

#[test]
fn forge_run_accepts_hex_under_limit() {
    crc32_forge::run(crc32_forge::Crc32ForgeAction::Forge {
        input: hc_encoding::hex::encode_bytes(b"hello"),
        target: "deadbeef".into(),
    })
    .unwrap();
}

#[test]
fn verify_run_accepts_hex_under_limit() {
    let data = b"hello";
    let suffix = crc32_forge::forge_crc32(data, 0xDEAD_BEEF);
    crc32_forge::run(crc32_forge::Crc32ForgeAction::Verify {
        input: hc_encoding::hex::encode_bytes(data),
        suffix: hc_encoding::hex::encode_bytes(&suffix),
        target: "deadbeef".into(),
    })
    .unwrap();
}

#[test]
fn parse_crc32_target_rejects_oversized() {
    let start = std::time::Instant::now();
    let err = crc32_forge::parse_crc32_target(&"0".repeat(MAX_CRC32_TARGET_HEX_LEN + 1))
        .unwrap_err()
        .to_string();
    assert!(
        err.contains(&MAX_CRC32_TARGET_HEX_LEN.to_string()),
        "unexpected error: {err}"
    );
    assert!(
        start.elapsed().as_millis() < 100,
        "oversized target must be rejected before from_str_radix"
    );
}

#[test]
fn parse_crc32_target_accepts_len_at_limit() {
    assert_eq!(
        crc32_forge::parse_crc32_target("DEADBEEF").unwrap(),
        0xDEAD_BEEF
    );
}

#[test]
fn parse_crc32_target_accepts_shorter() {
    assert_eq!(crc32_forge::parse_crc32_target("abc").unwrap(), 0xABC);
}

#[test]
fn parse_crc32_target_rejects_empty() {
    let err = crc32_forge::parse_crc32_target("").unwrap_err().to_string();
    assert!(
        err.contains("Invalid hex target CRC32"),
        "unexpected error: {err}"
    );
}

#[test]
fn parse_crc32_target_rejects_invalid() {
    let err = crc32_forge::parse_crc32_target("zz")
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("Invalid hex target CRC32"),
        "unexpected error: {err}"
    );
}

#[test]
fn forge_run_rejects_oversized_target() {
    let start = std::time::Instant::now();
    let err = crc32_forge::run(crc32_forge::Crc32ForgeAction::Forge {
        input: hc_encoding::hex::encode_bytes(b"hello"),
        target: "0".repeat(MAX_CRC32_TARGET_HEX_LEN + 1),
    })
    .unwrap_err()
    .to_string();
    assert!(
        err.contains(&MAX_CRC32_TARGET_HEX_LEN.to_string()),
        "unexpected error: {err}"
    );
    assert!(
        start.elapsed().as_millis() < 100,
        "oversized target must be rejected before CRC32 forge"
    );
}

#[test]
fn verify_run_rejects_oversized_target() {
    let start = std::time::Instant::now();
    let err = crc32_forge::run(crc32_forge::Crc32ForgeAction::Verify {
        input: hc_encoding::hex::encode_bytes(b"hello"),
        suffix: "00000000".into(),
        target: "a".repeat(MAX_CRC32_TARGET_HEX_LEN + 1),
    })
    .unwrap_err()
    .to_string();
    assert!(
        err.contains(&MAX_CRC32_TARGET_HEX_LEN.to_string()),
        "unexpected error: {err}"
    );
    assert!(
        start.elapsed().as_millis() < 100,
        "oversized target must be rejected before CRC32 verify"
    );
}
