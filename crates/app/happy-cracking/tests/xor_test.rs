use happy_cracking::crypto::xor;
use std::process::Command;

const CTRL_HEX: &str = "610d1b5b33316d62";

fn run_xor(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_happy-cracking"))
        .args(args)
        .output()
        .unwrap()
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
    let hex = hc_encoding::hex::encode_bytes(&ct);
    let output = run_xor(&["xor", "crack", &hex, "--key-length", "3", "--max-len", "10"]);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("nimble\\nI go crazy"), "{stdout:?}");
    assert!(!stdout.contains("nimble\nI go crazy"), "{stdout:?}");
}
