use happy_cracking::crypto::quotedprintable as qp;

fn hex_digit(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

fn decode_bytewise(s: &str) -> Result<Vec<u8>, &'static str> {
    let bytes = s.as_bytes();
    let mut result = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'=' {
            if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                i += 2;
                continue;
            }
            if i + 2 < bytes.len() && bytes[i + 1] == b'\r' && bytes[i + 2] == b'\n' {
                i += 3;
                continue;
            }
            if i + 2 >= bytes.len() {
                return Err("truncated");
            }
            let hi = hex_digit(bytes[i + 1]).ok_or("hex")?;
            let lo = hex_digit(bytes[i + 2]).ok_or("hex")?;
            result.push((hi << 4) | lo);
            i += 3;
        } else {
            result.push(b);
            i += 1;
        }
    }
    Ok(result)
}

fn assert_same_decode(s: &str) {
    match (qp::decode(s), decode_bytewise(s)) {
        (Ok(got), Ok(want)) => assert_eq!(got, want, "mismatch on {s:?}"),
        (Err(_), Err(_)) => {}
        (got, want) => panic!("error mismatch on {s:?}: {got:?} vs {want:?}"),
    }
}

#[test]
fn encode_equals_sign() {
    assert_eq!(qp::encode(b"="), "=3D");
}

#[test]
fn encode_plain_ascii() {
    assert_eq!(qp::encode(b"Hello World"), "Hello World");
}

#[test]
fn encode_non_ascii_byte() {
    assert_eq!(qp::encode(&[0xE9]), "=E9");
}

#[test]
fn encode_trailing_space() {
    assert_eq!(qp::encode(b"abc "), "abc=20");
}

#[test]
fn decode_equals_sign() {
    assert_eq!(qp::decode("=3D").unwrap(), b"=");
}

#[test]
fn decode_lowercase_hex() {
    assert_eq!(qp::decode("=e9").unwrap(), &[0xE9]);
}

#[test]
fn decode_soft_line_break() {
    assert_eq!(qp::decode("Hello=\nWorld").unwrap(), b"HelloWorld");
}

#[test]
fn decode_crlf_soft_line_break() {
    assert_eq!(qp::decode("Hello=\r\nWorld").unwrap(), b"HelloWorld");
}

#[test]
fn encode_empty() {
    assert_eq!(qp::encode(b""), "");
}

#[test]
fn decode_empty() {
    assert_eq!(qp::decode("").unwrap(), Vec::<u8>::new());
}

#[test]
fn roundtrip() {
    let original = b"Caf\xc3\xa9 = good. Tabs\tand spaces   here.";
    let encoded = qp::encode(original);
    let decoded = qp::decode(&encoded).unwrap();
    assert_eq!(decoded, original);
}

#[test]
fn roundtrip_long_line_soft_break() {
    let original = vec![b'A'; 200];
    let encoded = qp::encode(&original);
    assert!(encoded.contains("=\n"));
    let decoded = qp::decode(&encoded).unwrap();
    assert_eq!(decoded, original);
}

#[test]
fn decode_malformed_escape() {
    assert!(qp::decode("=ZZ").is_err());
}

#[test]
fn decode_truncated_escape() {
    assert!(qp::decode("ab=").is_err());
}

#[test]
fn flag_roundtrip() {
    let original = b"flag{quoted=printable_2045}";
    let encoded = qp::encode(original);
    let decoded = qp::decode(&encoded).unwrap();
    assert_eq!(decoded, original);
}

#[test]
fn decode_matches_bytewise_reference() {
    let cases = [
        "",
        "Hello World",
        "=3D",
        "=e9",
        "=E9",
        "Hello=\nWorld",
        "Hello=\r\nWorld",
        "ab=",
        "=ZZ",
        "=",
        "==",
        "=3",
        "café=",
        "Caf\u{e9} = good.",
        "=\n=\r\nHello",
        "end=",
        "flag{quoted=printable_2045}",
    ];
    for s in cases {
        assert_same_decode(s);
    }

    let long = vec![b'A'; 200];
    assert_same_decode(&qp::encode(&long));

    let mixed: Vec<u8> = (0u8..=255).cycle().take(4096).collect();
    assert_same_decode(&qp::encode(&mixed));

    assert_same_decode(&qp::encode(&[0x80u8; 256]));
}
