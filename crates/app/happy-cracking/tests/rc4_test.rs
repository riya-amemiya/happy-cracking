use happy_cracking::crypto::rc4;
use std::process::Command;

const CTRL_PLAIN: &str = "a\r\u{1b}[31mb";

fn run_rc4(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_happy-cracking"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn rc4_cipher_cli_escapes_control_characters() {
    let ct = rc4::rc4(CTRL_PLAIN.as_bytes(), b"Key").unwrap();
    let hex_in = hc_encoding::hex::encode_bytes(&ct);
    let key_hex = hc_encoding::hex::encode_bytes(b"Key");
    let output = run_rc4(&["rc4", "cipher", &hex_in, "--key", &key_hex]);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(!stdout.contains('\r'), "{stdout:?}");
    assert!(!stdout.contains('\u{1b}'), "{stdout:?}");
    assert!(stdout.contains("a\\rU+001B[31mb"), "{stdout:?}");
}

#[test]
fn rc4_cipher_cli_prints_plain_ascii() {
    let ct = rc4::rc4(b"Hello", b"Key").unwrap();
    let hex_in = hc_encoding::hex::encode_bytes(&ct);
    let key_hex = hc_encoding::hex::encode_bytes(b"Key");
    let output = run_rc4(&["rc4", "cipher", &hex_in, "--key", &key_hex]);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("ASCII: Hello"), "{stdout:?}");
}

#[test]
fn rc4_cipher_ascii_cli_prints_known_vector_hex() {
    let output = run_rc4(&["rc4", "cipher-ascii", "Plaintext", "--key", "Key"]);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("Hex: bbf316e8d940af0ad3"), "{stdout:?}");
}
