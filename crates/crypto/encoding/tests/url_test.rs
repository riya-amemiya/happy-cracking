use hc_encoding::url;

#[test]
fn test_encode_basic() {
    assert_eq!(url::encode("hello world"), "hello%20world");
}

#[test]
fn test_encode_special_chars() {
    assert_eq!(url::encode("a=1&b=2"), "a%3D1%26b%3D2");
}

#[test]
fn test_decode_basic() {
    assert_eq!(url::decode("hello%20world").unwrap(), "hello world");
}

#[test]
fn test_decode_special_chars() {
    assert_eq!(url::decode("a%3D1%26b%3D2").unwrap(), "a=1&b=2");
}

#[test]
fn test_roundtrip() {
    let original = "Hello World! @#$%";
    let encoded = url::encode(original);
    let decoded = url::decode(&encoded).unwrap();
    assert_eq!(decoded, original);
}

#[test]
fn test_encode_empty() {
    assert_eq!(url::encode(""), "");
}

#[test]
fn test_encode_keeps_unreserved_chars() {
    assert_eq!(url::encode("AZaz09-._~"), "AZaz09-._~");
}

#[test]
fn test_encode_escapes_every_other_ascii_byte() {
    assert_eq!(url::encode("flag{a b/c+d}"), "flag%7Ba%20b%2Fc%2Bd%7D");
}

#[test]
fn test_encode_escapes_utf8_bytes() {
    assert_eq!(url::encode("\u{e9}\u{1f600}"), "%C3%A9%F0%9F%98%80");
}

#[test]
fn test_decode_empty() {
    assert_eq!(url::decode("").unwrap(), "");
}

#[test]
fn test_decode_lowercase_hex() {
    assert_eq!(url::decode("flag%7bok%7d").unwrap(), "flag{ok}");
}

#[test]
fn test_decode_utf8_bytes() {
    assert_eq!(
        url::decode("%C3%A9%F0%9F%98%80").unwrap(),
        "\u{e9}\u{1f600}"
    );
}

#[test]
fn test_decode_keeps_plus() {
    assert_eq!(url::decode("a+b").unwrap(), "a+b");
}

#[test]
fn test_decode_keeps_invalid_escapes() {
    assert_eq!(url::decode("100%").unwrap(), "100%");
    assert_eq!(url::decode("%4").unwrap(), "%4");
    assert_eq!(url::decode("%zz%41").unwrap(), "%zzA");
    assert_eq!(url::decode("%%41").unwrap(), "%A");
}

#[test]
fn test_decode_trims_whitespace() {
    assert_eq!(url::decode("  flag%7Bx%7D\n").unwrap(), "flag{x}");
}

#[test]
fn test_decode_invalid_utf8_errors() {
    let err = url::decode("%FF").unwrap_err();
    assert!(err.to_string().starts_with("Failed to decode URL: "));
}
