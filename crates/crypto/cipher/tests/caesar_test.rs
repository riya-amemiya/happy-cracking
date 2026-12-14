use hc_cipher::caesar;
use hc_cipher::rot;

const CTRL_PLAIN: &str = "123\r\u{1b}[31;456";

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
