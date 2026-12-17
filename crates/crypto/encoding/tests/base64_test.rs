use hc_encoding::base64;

#[test]
fn encode_empty_string() {
    assert_eq!(base64::encode(""), "");
}

#[test]
fn encode_hello() {
    assert_eq!(base64::encode("Hello"), "SGVsbG8=");
}

#[test]
fn encode_hello_world() {
    assert_eq!(base64::encode("Hello, World!"), "SGVsbG8sIFdvcmxkIQ==");
}

#[test]
fn encode_japanese() {
    assert_eq!(base64::encode("こんにちは"), "44GT44KT44Gr44Gh44Gv");
}

#[test]
fn decode_empty_string() {
    assert_eq!(base64::decode("").unwrap(), "");
}

#[test]
fn decode_hello() {
    assert_eq!(base64::decode("SGVsbG8=").unwrap(), "Hello");
}

#[test]
fn decode_hello_world() {
    assert_eq!(
        base64::decode("SGVsbG8sIFdvcmxkIQ==").unwrap(),
        "Hello, World!"
    );
}

#[test]
fn decode_japanese() {
    assert_eq!(
        base64::decode("44GT44KT44Gr44Gh44Gv").unwrap(),
        "こんにちは"
    );
}

#[test]
fn roundtrip() {
    let original = "flag{base64_is_not_encryption}";
    let encoded = base64::encode(original);
    let decoded = base64::decode(&encoded).unwrap();
    assert_eq!(decoded, original);
}

#[test]
fn roundtrip_every_length_up_to_48() {
    let alphabet: String = (0u8..=127).map(char::from).collect();
    for len in 0..=48 {
        let s = &alphabet[..len];
        assert_eq!(base64::decode(&base64::encode(s)).unwrap(), s);
    }
}

#[test]
fn decode_invalid_base64() {
    assert!(base64::decode("!!!invalid!!!").is_err());
}

#[test]
fn decode_trims_surrounding_whitespace() {
    assert_eq!(base64::decode("  SGVsbG8=\n").unwrap(), "Hello");
}

#[test]
fn decode_rejects_missing_padding() {
    assert!(base64::decode("SGVsbG8").is_err());
}

#[test]
fn decode_rejects_padding_before_last_quad() {
    assert!(base64::decode("SG==bG8=").is_err());
}

#[test]
fn decode_rejects_padding_inside_quad() {
    assert!(base64::decode("SG=sbG8=").is_err());
}

#[test]
fn decode_rejects_nonzero_trailing_bits() {
    assert!(base64::decode("SGVsbG9=").is_err());
}

#[test]
fn decode_rejects_invalid_utf8() {
    assert!(base64::decode("/w==").is_err());
}

#[test]
fn encode_url_safe_empty() {
    assert_eq!(base64::encode_url_safe(b""), "");
}

#[test]
fn encode_url_safe_omits_padding() {
    assert_eq!(base64::encode_url_safe(b"flag{x}"), "ZmxhZ3t4fQ");
}

#[test]
fn encode_url_safe_uses_dash_and_underscore() {
    assert_eq!(base64::encode_url_safe(&[0xfb, 0xff]), "-_8");
}

#[test]
fn decode_url_safe_empty() {
    assert_eq!(base64::decode_url_safe("").unwrap(), b"");
}

#[test]
fn decode_url_safe_without_padding() {
    assert_eq!(base64::decode_url_safe("ZmxhZ3t4fQ").unwrap(), b"flag{x}");
}

#[test]
fn decode_url_safe_dash_and_underscore() {
    assert_eq!(base64::decode_url_safe("-_8").unwrap(), [0xfb, 0xff]);
}

#[test]
fn decode_url_safe_rejects_padding() {
    assert!(base64::decode_url_safe("ZmxhZ3t4fQ==").is_err());
}

#[test]
fn decode_url_safe_rejects_standard_alphabet() {
    assert!(base64::decode_url_safe("+/8").is_err());
}

#[test]
fn decode_url_safe_rejects_one_leftover_char() {
    assert!(base64::decode_url_safe("ZmxhZ").is_err());
}

#[test]
fn decode_url_safe_rejects_nonzero_trailing_bits() {
    assert!(base64::decode_url_safe("ZmxhZ3t4fR").is_err());
}

#[test]
fn url_safe_roundtrip_all_bytes() {
    let bytes = (0..=255u8).collect::<Vec<_>>();
    let encoded = base64::encode_url_safe(&bytes);
    assert!(encoded.ends_with("_P3-_w"));
    assert_eq!(base64::decode_url_safe(&encoded).unwrap(), bytes);
}
