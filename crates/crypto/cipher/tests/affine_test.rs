use hc_cipher::affine;

const CTRL_PLAIN: &str = "123\r\u{1b}[31;456";

#[test]
fn test_encrypt_basic() {
    // a=5, b=8: E(x) = (5x + 8) mod 26
    assert_eq!(affine::encrypt("HELLO", 5, 8).unwrap(), "RCLLA");
}

#[test]
fn test_decrypt_basic() {
    assert_eq!(affine::decrypt("RCLLA", 5, 8).unwrap(), "HELLO");
}

#[test]
fn test_encrypt_lowercase() {
    assert_eq!(affine::encrypt("hello", 5, 8).unwrap(), "rclla");
}

#[test]
fn test_preserve_non_alpha() {
    assert_eq!(
        affine::encrypt("HELLO, WORLD!", 5, 8).unwrap(),
        "RCLLA, OAPLX!"
    );
}

#[test]
fn test_roundtrip() {
    let original = "The quick brown fox";
    let encrypted = affine::encrypt(original, 7, 3).unwrap();
    let decrypted = affine::decrypt(&encrypted, 7, 3).unwrap();
    assert_eq!(decrypted, original);
}

#[test]
fn test_invalid_a_error() {
    // a=2 is not coprime with 26
    assert!(affine::encrypt("HELLO", 2, 5).is_err());
}

#[test]
fn test_encrypt_equivalent_a_mod_26() {
    let got = affine::encrypt("HELLO", i32::MAX, 8).unwrap();
    let expected = affine::encrypt("HELLO", 23, 8).unwrap();
    assert_eq!(got, expected);
}

#[test]
fn test_decrypt_equivalent_b_mod_26() {
    let ciphertext = affine::encrypt("HELLO", 5, 2).unwrap();
    let got = affine::decrypt(&ciphertext, 5, i32::MIN).unwrap();
    assert_eq!(got, "HELLO");
}

#[test]
fn test_roundtrip_extreme_coefficients() {
    let original = "FLAG";
    let encrypted = affine::encrypt(original, i32::MAX, i32::MAX).unwrap();
    let decrypted = affine::decrypt(&encrypted, i32::MAX, i32::MAX).unwrap();
    assert_eq!(decrypted, original);
}

#[test]
fn test_bruteforce_keys_match_decrypt() {
    let ciphertext = "RCLLA, OAPLX!";
    for a in [1, 3, 5, 7, 9, 11, 15, 17, 19, 21, 23, 25] {
        for b in 0..26 {
            let got = affine::decrypt(ciphertext, a, b).unwrap();
            if a == 5 && b == 8 {
                assert_eq!(got, "HELLO, WORLD!");
            }
            assert_eq!(got.len(), ciphertext.len());
        }
    }
}

#[test]
fn test_decrypt_preserves_non_ascii() {
    let encrypted = affine::encrypt("hello ß world", 5, 8).unwrap();
    assert_eq!(encrypted, "rclla ß oaplx");
    assert_eq!(affine::decrypt(&encrypted, 5, 8).unwrap(), "hello ß world");
}

#[test]
fn test_check_bruteforce_input_len_rejects_excessive() {
    let input = "A".repeat(affine::MAX_BRUTEFORCE_BYTES + 1);
    let err = affine::check_bruteforce_input_len(&input, affine::MAX_BRUTEFORCE_BYTES).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn test_check_bruteforce_input_len_accepts_limit() {
    let input = "A".repeat(affine::MAX_BRUTEFORCE_BYTES);
    affine::check_bruteforce_input_len(&input, affine::MAX_BRUTEFORCE_BYTES).unwrap();
}

#[test]
fn bruteforce_run_rejects_excessive_input() {
    let err = affine::run(affine::AffineAction::Bruteforce {
        input: "A".repeat(affine::MAX_BRUTEFORCE_BYTES + 1),
    })
    .unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn bruteforce_run_accepts_default_ciphertext() {
    affine::run(affine::AffineAction::Bruteforce {
        input: "RCLLA".to_string(),
    })
    .unwrap();
}

#[test]
fn encrypt_decrypt_accept_input_beyond_bruteforce_cap() {
    let original = "A".repeat(affine::MAX_BRUTEFORCE_BYTES + 8);
    let encrypted = affine::encrypt(&original, 5, 8).unwrap();
    assert_eq!(affine::decrypt(&encrypted, 5, 8).unwrap(), original);
}

#[test]
fn display_affine_text_escapes_control_characters() {
    assert_eq!(affine::display_affine_text("flag{affine}"), "flag{affine}");
    assert_eq!(affine::display_affine_text("a\nb"), "a\\nb");
    assert_eq!(affine::display_affine_text("a\tb"), "a\\tb");
    assert_eq!(affine::display_affine_text("a\rb"), "a\\rb");
    assert_eq!(affine::display_affine_text("a\0b"), "aU+0000b");
    assert_eq!(affine::display_affine_text("a\u{1b}[31mb"), "aU+001B[31mb");
    assert_eq!(affine::display_affine_text("a\u{7f}b"), "aU+007Fb");
    assert!(!affine::display_affine_text("a\rb").contains('\r'));
    assert!(!affine::display_affine_text("a\u{1b}b").contains('\u{1b}'));
}

#[test]
fn decrypt_keeps_raw_control_characters() {
    let decrypted = affine::decrypt(CTRL_PLAIN, 5, 8).unwrap();
    assert_eq!(decrypted, CTRL_PLAIN);
    assert!(decrypted.contains('\r'));
    assert!(decrypted.contains('\u{1b}'));
}
