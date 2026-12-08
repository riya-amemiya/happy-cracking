use happy_cracking::crypto::xor;
use std::process::Command;

const CTRL_PLAIN: &str = "a\r\u{1b}[31mb";
const CTRL_HEX: &str = "610d1b5b33316d62";

fn run_xor(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_happy-cracking"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn xor_bytes_single_key() {
    let data = b"Hello";
    let key = b"A";
    let result = xor::xor_bytes(data, key);
    assert_eq!(result, vec![0x09, 0x24, 0x2d, 0x2d, 0x2e]);
}

#[test]
fn xor_bytes_single_byte_matches_bytewise_on_long_buffer() {
    let data: Vec<u8> = (0..=255).cycle().take(300).collect();
    let result = xor::xor_bytes(&data, &[0x5a]);
    let expected: Vec<u8> = data.iter().map(|&b| b ^ 0x5a).collect();
    assert_eq!(result, expected);
}

#[test]
fn xor_bytes_single_byte_empty_data() {
    let result = xor::xor_bytes(b"", &[0x41]);
    assert!(result.is_empty());
}

#[test]
fn xor_bytes_roundtrip() {
    let data = b"Secret message";
    let key = b"KEY";
    let encrypted = xor::xor_bytes(data, key);
    let decrypted = xor::xor_bytes(&encrypted, key);
    assert_eq!(decrypted, data);
}

#[test]
fn xor_bytes_repeating_key() {
    let data = b"AAAA";
    let key = b"AB";
    let result = xor::xor_bytes(data, key);
    assert_eq!(result, vec![0x00, 0x03, 0x00, 0x03]);
}

#[test]
fn xor_bytes_empty_data() {
    let data = b"";
    let key = b"key";
    let result = xor::xor_bytes(data, key);
    assert!(result.is_empty());
}

#[test]
fn single_byte_xor_bruteforce_contains_original() {
    let original = b"flag";
    let key = 0x42u8;
    let encrypted: Vec<u8> = original.iter().map(|&b| b ^ key).collect();

    let found = xor::single_byte_xor_bruteforce(&encrypted).find(|(k, _)| *k == key);
    assert!(found.is_some());

    let (_, decrypted) = found.unwrap();
    assert_eq!(decrypted, original);
}

#[test]
fn single_byte_xor_bruteforce_returns_256_results() {
    let data = b"test";
    assert_eq!(xor::single_byte_xor_bruteforce(data).count(), 256);
}

#[test]
fn decode_xor_hex_with_limit_rejects_oversized_dump() {
    let err = xor::decode_xor_hex_with_limit("41424344", 2).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn decode_xor_hex_with_limit_accepts_dump_at_limit() {
    let data = xor::decode_xor_hex_with_limit("4142", 2).unwrap();
    assert_eq!(data, b"AB");
}

#[test]
fn decode_xor_hex_with_limit_accepts_empty() {
    let data = xor::decode_xor_hex_with_limit("", 16).unwrap();
    assert!(data.is_empty());
}

#[test]
fn decode_xor_hex_with_limit_rejects_invalid_hex() {
    let err = xor::decode_xor_hex_with_limit("zz", 16).unwrap_err();
    assert!(!err.to_string().contains("Denial of Service"));
}

#[test]
fn bruteforce_run_reads_hex_under_limit() {
    let original = b"flag";
    let encrypted: Vec<u8> = original.iter().map(|&b| b ^ 0x42).collect();
    xor::run(xor::XorAction::Bruteforce {
        input: hex::encode(&encrypted),
        printable: true,
    })
    .unwrap();
}

#[test]
fn bruteforce_run_rejects_excessive_input() {
    let start = std::time::Instant::now();
    let err = xor::run(xor::XorAction::Bruteforce {
        input: "00".repeat(xor::MAX_BRUTEFORCE_BYTES + 1),
        printable: false,
    })
    .unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
    assert!(
        start.elapsed().as_millis() < 100,
        "oversized bruteforce hex must be rejected before decoding"
    );
}

#[test]
fn decode_xor_hex_accepts_bruteforce_limit() {
    let hex = "00".repeat(xor::MAX_BRUTEFORCE_BYTES);
    let data = xor::decode_xor_hex_with_limit(&hex, xor::MAX_BRUTEFORCE_BYTES).unwrap();
    assert_eq!(data.len(), xor::MAX_BRUTEFORCE_BYTES);
}

#[test]
fn cipher_run_accepts_input_beyond_bruteforce_cap() {
    xor::run(xor::XorAction::Cipher {
        input: "00".repeat(xor::MAX_BRUTEFORCE_BYTES + 1),
        key: "00".into(),
        ascii: false,
    })
    .unwrap();
}

#[test]
fn library_bruteforce_accepts_input_beyond_cli_cap() {
    let data = vec![0u8; xor::MAX_BRUTEFORCE_BYTES + 1];
    assert_eq!(xor::single_byte_xor_bruteforce(&data).count(), 256);
}

#[test]
fn cipher_run_reads_key_hex_under_limit() {
    xor::run(xor::XorAction::Cipher {
        input: hex::encode(b"Hello"),
        key: hex::encode(b"A"),
        ascii: false,
    })
    .unwrap();
}

#[test]
fn ascii_key_bytes_with_limit_rejects_oversized_key() {
    let start = std::time::Instant::now();
    let err = xor::ascii_key_bytes_with_limit("abcd", 2).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
    assert!(
        start.elapsed().as_millis() < 100,
        "oversized ASCII key must be rejected before XOR"
    );
}

#[test]
fn ascii_key_bytes_with_limit_accepts_len_at_limit() {
    let data = xor::ascii_key_bytes_with_limit("AB", 2).unwrap();
    assert_eq!(data, b"AB");
}

#[test]
fn ascii_key_bytes_with_limit_accepts_empty() {
    let data = xor::ascii_key_bytes_with_limit("", 16).unwrap();
    assert!(data.is_empty());
}

#[test]
fn cipher_run_reads_ascii_key_under_limit() {
    xor::run(xor::XorAction::Cipher {
        input: hex::encode(b"Hello"),
        key: "A".into(),
        ascii: true,
    })
    .unwrap();
}

#[test]
fn cipher_run_rejects_invalid_key_hex() {
    let err = xor::run(xor::XorAction::Cipher {
        input: "00".into(),
        key: "zz".into(),
        ascii: false,
    })
    .unwrap_err();
    assert!(!err.to_string().contains("Denial of Service"));
}

#[test]
fn single_byte_xor_is_printable_matches_allocated_filter() {
    let data: Vec<u8> = (0u8..=255).cycle().take(64).collect();
    let expected: Vec<u8> = xor::single_byte_xor_bruteforce(&data)
        .filter(|(_, result)| result.iter().all(|&b| b.is_ascii_graphic() || b == b' '))
        .map(|(k, _)| k)
        .collect();
    let got: Vec<u8> = (0u8..=255)
        .filter(|&key| xor::single_byte_xor_is_printable(&data, key))
        .collect();
    assert_eq!(got, expected);
}

#[test]
fn single_byte_xor_is_printable_accepts_known_plaintext() {
    let original = b"flag{xor}";
    let key = 0x42u8;
    let encrypted: Vec<u8> = original.iter().map(|&b| b ^ key).collect();
    assert!(xor::single_byte_xor_is_printable(&encrypted, key));
    assert!(!xor::single_byte_xor_is_printable(&encrypted, key ^ 0xff));
}

#[test]
fn single_byte_xor_is_printable_empty_is_vacuously_true() {
    assert!(xor::single_byte_xor_is_printable(b"", 0x00));
    assert!(xor::single_byte_xor_is_printable(b"", 0xff));
}

#[test]
fn xor_bytes_empty_key() {
    let data = b"Hello";
    let key = b"";
    let result = xor::xor_bytes(data, key);
    assert_eq!(result, data);
}

fn xor_hex_matches_decode_xor_encode(input_hex: &str, key: &[u8]) {
    let (hex_out, plain) = xor::xor_hex(input_hex, key).unwrap();
    let decoded = xor::decode_xor_hex_with_limit(input_hex, xor::MAX_XOR_BYTES).unwrap();
    let expected = xor::xor_bytes(&decoded, key);
    assert_eq!(plain, expected);
    assert_eq!(hex_out, hex::encode(&expected));
}

#[test]
fn xor_hex_hello_key_41() {
    let (hex_out, plain) = xor::xor_hex("48656c6c6f", &[0x41]).unwrap();
    assert_eq!(hex_out, "09242d2d2e");
    assert_eq!(plain, [0x09, 0x24, 0x2d, 0x2d, 0x2e]);
}

#[test]
fn xor_hex_uppercases_to_lowercase() {
    let (hex_out, plain) = xor::xor_hex("48656C6C6F", &[0x41]).unwrap();
    assert_eq!(hex_out, "09242d2d2e");
    assert_eq!(plain, [0x09, 0x24, 0x2d, 0x2d, 0x2e]);
}

#[test]
fn xor_hex_repeating_key() {
    xor_hex_matches_decode_xor_encode("41414141", b"AB");
}

#[test]
fn xor_hex_empty_input() {
    let (hex_out, plain) = xor::xor_hex("", &[0x41]).unwrap();
    assert!(hex_out.is_empty());
    assert!(plain.is_empty());
}

#[test]
fn xor_hex_empty_key_is_identity_lowercase() {
    let (hex_out, plain) = xor::xor_hex("48656C6C6F", b"").unwrap();
    assert_eq!(hex_out, "48656c6c6f");
    assert_eq!(plain, b"Hello");
}

#[test]
fn xor_hex_roundtrip() {
    let (ct, _) = xor::xor_hex("48656c6c6f", b"KEY").unwrap();
    let (pt_hex, pt) = xor::xor_hex(&ct, b"KEY").unwrap();
    assert_eq!(pt, b"Hello");
    assert_eq!(pt_hex, "48656c6c6f");
}

#[test]
fn xor_hex_rejects_invalid() {
    let err = xor::xor_hex("zz", &[0x00]).unwrap_err();
    assert!(err.to_string().contains("Failed to decode input hex"));
    assert!(!err.to_string().contains("Denial of Service"));
}

#[test]
fn xor_hex_rejects_odd_length() {
    let err = xor::xor_hex("abc", &[0x00]).unwrap_err();
    assert!(err.to_string().contains("Failed to decode input hex"));
}

#[test]
fn xor_hex_rejects_oversized() {
    let err = xor::xor_hex_with_limit("41424344", &[0x00], 2).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn xor_hex_4k_matches_library_path() {
    let data: Vec<u8> = (0u8..=255).cycle().take(4096).collect();
    xor_hex_matches_decode_xor_encode(&hex::encode(&data), b"KEY");
}

#[test]
fn display_xor_text_escapes_control_characters() {
    assert_eq!(xor::display_xor_text("flag{xor}"), "flag{xor}");
    assert_eq!(xor::display_xor_text("a\nb"), "a\\nb");
    assert_eq!(xor::display_xor_text("a\tb"), "a\\tb");
    assert_eq!(xor::display_xor_text("a\rb"), "a\\rb");
    assert_eq!(xor::display_xor_text("a\0b"), "aU+0000b");
    assert_eq!(xor::display_xor_text("a\u{1b}[31mb"), "aU+001B[31mb");
    assert_eq!(xor::display_xor_text("a\u{7f}b"), "aU+007Fb");
    assert!(!xor::display_xor_text("a\rb").contains('\r'));
    assert!(!xor::display_xor_text("a\u{1b}b").contains('\u{1b}'));
}

#[test]
fn xor_hex_keeps_raw_control_characters() {
    let (_, plain) = xor::xor_hex(CTRL_HEX, &[0x00]).unwrap();
    assert_eq!(plain, CTRL_PLAIN.as_bytes());
    assert!(std::str::from_utf8(&plain).unwrap().contains('\r'));
    assert!(std::str::from_utf8(&plain).unwrap().contains('\u{1b}'));
}

#[test]
fn xor_cipher_cli_escapes_control_characters() {
    let output = run_xor(&["xor", "cipher", CTRL_HEX, "--key", "00"]);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(!stdout.contains('\r'), "{stdout:?}");
    assert!(!stdout.contains('\u{1b}'), "{stdout:?}");
    assert!(stdout.contains("a\\rU+001B[31mb"), "{stdout:?}");
}

#[test]
fn xor_cipher_cli_prints_plain_ascii() {
    let output = run_xor(&["xor", "cipher", "48656c6c6f", "--key", "00"]);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("ASCII: Hello"), "{stdout:?}");
}

#[test]
fn xor_bruteforce_cli_escapes_control_characters() {
    let output = run_xor(&["xor", "bruteforce", CTRL_HEX]);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(!stdout.contains('\r'), "{stdout:?}");
    assert!(!stdout.contains('\u{1b}'), "{stdout:?}");
    assert!(stdout.contains("a\\rU+001B[31mb"), "{stdout:?}");
}

#[test]
fn xor_crack_cli_escapes_newlines_in_plaintext() {
    let plain = b"Burning 'em, if you ain't quick and nimble\nI go crazy when I hear a cymbal";
    let ct = xor::xor_bytes(plain, b"ICE");
    let hex = hex::encode(&ct);
    let output = run_xor(&["xor", "crack", &hex, "--key-length", "3", "--max-len", "10"]);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("nimble\\nI go crazy"), "{stdout:?}");
    assert!(!stdout.contains("nimble\nI go crazy"), "{stdout:?}");
}
