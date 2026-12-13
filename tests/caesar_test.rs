use happy_cracking::crypto::caesar;
use happy_cracking::crypto::rot;
use std::process::Command;

const CTRL_PLAIN: &str = "123\r\u{1b}[31;456";

fn run_caesar(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_happy-cracking"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn encrypt_decrypt_roundtrip() {
    let plaintext = "The quick brown fox";
    let encrypted = rot::rotate(plaintext, 7);
    let decrypted = rot::rotate(&encrypted, 26 - 7);
    assert_eq!(decrypted, plaintext);
}

#[test]
fn test_check_bruteforce_input_len_rejects_excessive() {
    let input = "A".repeat(caesar::MAX_BRUTEFORCE_BYTES + 1);
    let err = caesar::check_bruteforce_input_len(&input, caesar::MAX_BRUTEFORCE_BYTES).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn test_check_bruteforce_input_len_accepts_limit() {
    let input = "A".repeat(caesar::MAX_BRUTEFORCE_BYTES);
    caesar::check_bruteforce_input_len(&input, caesar::MAX_BRUTEFORCE_BYTES).unwrap();
}

#[test]
fn bruteforce_run_rejects_excessive_input() {
    let err = caesar::run(caesar::CaesarAction::Bruteforce {
        input: "A".repeat(caesar::MAX_BRUTEFORCE_BYTES + 1),
    })
    .unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn bruteforce_run_accepts_default_ciphertext() {
    caesar::run(caesar::CaesarAction::Bruteforce {
        input: "Khoor".to_string(),
    })
    .unwrap();
}

#[test]
fn encrypt_decrypt_accept_input_beyond_bruteforce_cap() {
    let original = "A".repeat(caesar::MAX_BRUTEFORCE_BYTES + 8);
    let encrypted = rot::rotate(&original, 3);
    assert_eq!(rot::rotate(&encrypted, 23), original);
}

#[test]
fn display_caesar_text_escapes_control_characters() {
    assert_eq!(caesar::display_caesar_text("flag{caesar}"), "flag{caesar}");
    assert_eq!(caesar::display_caesar_text("a\nb"), "a\\nb");
    assert_eq!(caesar::display_caesar_text("a\tb"), "a\\tb");
    assert_eq!(caesar::display_caesar_text("a\rb"), "a\\rb");
    assert_eq!(caesar::display_caesar_text("a\0b"), "aU+0000b");
    assert_eq!(caesar::display_caesar_text("a\u{1b}[31mb"), "aU+001B[31mb");
    assert_eq!(caesar::display_caesar_text("a\u{7f}b"), "aU+007Fb");
    assert!(!caesar::display_caesar_text("a\rb").contains('\r'));
    assert!(!caesar::display_caesar_text("a\u{1b}b").contains('\u{1b}'));
}

#[test]
fn rotate_keeps_raw_control_characters() {
    let rotated = rot::rotate(CTRL_PLAIN, 3);
    assert_eq!(rotated, CTRL_PLAIN);
    assert!(rotated.contains('\r'));
    assert!(rotated.contains('\u{1b}'));
}

#[test]
fn caesar_bruteforce_cli_escapes_control_characters() {
    let input = format!("Khoor{CTRL_PLAIN}");
    let output = run_caesar(&["caesar", "bruteforce", &input]);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(!stdout.contains('\r'), "{stdout:?}");
    assert!(!stdout.contains('\u{1b}'), "{stdout:?}");
    assert!(stdout.contains("123\\rU+001B[31;456"), "{stdout:?}");
}

#[test]
fn caesar_bruteforce_cli_prints_plain_ascii() {
    let output = run_caesar(&["caesar", "bruteforce", "Khoor"]);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("Shift  0: Khoor"), "{stdout:?}");
    assert!(stdout.contains("Shift 23: Hello"), "{stdout:?}");
}
