use happy_cracking::crypto::rot;

#[test]
fn rot13_hello() {
    assert_eq!(rot::rot13("Hello"), "Uryyb");
}

#[test]
fn rot13_roundtrip() {
    let original = "Hello, World!";
    let encoded = rot::rot13(original);
    let decoded = rot::rot13(&encoded);
    assert_eq!(decoded, original);
}

#[test]
fn rot13_preserves_non_alpha() {
    assert_eq!(rot::rot13("Hello, World! 123"), "Uryyb, Jbeyq! 123");
}

#[test]
fn rot13_uppercase_lowercase() {
    assert_eq!(rot::rot13("ABCxyz"), "NOPklm");
}

#[test]
fn rotate_by_0() {
    assert_eq!(rot::rotate("Hello", 0), "Hello");
}

#[test]
fn rotate_by_1() {
    assert_eq!(rot::rotate("ABC", 1), "BCD");
}

#[test]
fn rotate_by_25() {
    assert_eq!(rot::rotate("B", 25), "A");
}

#[test]
fn rotate_by_26_is_identity() {
    assert_eq!(rot::rotate("Hello", 26), "Hello");
}

#[test]
fn rotate_wraps_around() {
    assert_eq!(rot::rotate("XYZ", 3), "ABC");
}

#[test]
fn caesar_encrypt_decrypt() {
    let plaintext = "The quick brown fox";
    let shift = 7;
    let encrypted = rot::rotate(plaintext, shift);
    let decrypted = rot::rotate(&encrypted, 26 - shift);
    assert_eq!(decrypted, plaintext);
}

#[test]
fn rot47_basic() {
    assert_eq!(rot::rot47("Hello World!"), "w6==@ (@C=5P");
}

#[test]
fn rot47_roundtrip() {
    let original = "flag{r0t47_1s_fun!}";
    let encoded = rot::rot47(original);
    let decoded = rot::rot47(&encoded);
    assert_eq!(decoded, original);
}

#[test]
fn rot47_preserves_space() {
    let input = "A B\tC";
    let result = rot::rot47(input);
    assert!(result.contains(' '));
    assert!(result.contains('\t'));
}

#[test]
fn rot47_preserves_control_chars() {
    let input = "Hello\n\r\0World";
    let result = rot::rot47(input);
    assert!(result.contains('\n'));
    assert!(result.contains('\r'));
    assert!(result.contains('\0'));
}

fn rot47_ref(input: &str) -> String {
    let mut bytes = input.as_bytes().to_vec();
    for b in &mut bytes {
        if (33..=126).contains(b) {
            *b = (*b - 33 + 47) % 94 + 33;
        }
    }
    String::from_utf8(bytes).expect("ref rot47 preserves UTF-8")
}

#[test]
fn rot47_empty() {
    assert_eq!(rot::rot47(""), "");
}

#[test]
fn rot47_preserves_unicode() {
    let input = "café Hello こんにちは";
    assert_eq!(rot::rot47(input), rot47_ref(input));
}

#[test]
fn rot47_printable_ascii_roundtrip() {
    let printable: String = (33u8..=126).map(char::from).collect();
    assert_eq!(rot::rot47(&rot::rot47(&printable)), printable);
    assert_eq!(rot::rot47(&printable), rot47_ref(&printable));
}

#[test]
fn rot47_simd_tails_match_ref() {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz 0123!";
    for len in 0..=40usize {
        let raw = &alphabet[..len.min(alphabet.len())];
        let s = std::str::from_utf8(raw).unwrap();
        assert_eq!(rot::rot47(s), rot47_ref(s), "len={len}");
    }
}

#[test]
fn rot47_long_ascii_roundtrip() {
    let pangram = "The quick brown fox jumps over the lazy dog. ";
    let long = pangram.repeat(200);
    let shifted = rot::rot47(&long);
    assert_eq!(rot::rot47(&shifted), long);
    assert_eq!(shifted, rot47_ref(&long));
}

fn rotate_ref(input: &str, shift: u8) -> String {
    let mut bytes = input.as_bytes().to_vec();
    for b in &mut bytes {
        if b.is_ascii_alphabetic() {
            let base = if b.is_ascii_lowercase() { b'a' } else { b'A' };
            *b = (*b - base + shift) % 26 + base;
        }
    }
    String::from_utf8(bytes).expect("ref rotate preserves UTF-8")
}

#[test]
fn rotate_empty() {
    assert_eq!(rot::rotate("", 13), "");
    assert_eq!(rot::rot13(""), "");
}

#[test]
fn rotate_preserves_unicode() {
    let input = "café flag{rot} こんにちは";
    assert_eq!(rot::rotate(input, 13), rotate_ref(input, 13));
    assert_eq!(rot::rot13(input), "pnsé synt{ebg} こんにちは");
}

#[test]
fn rotate_all_shifts_match_ref() {
    let samples = [
        "",
        "Hello",
        "XYZ",
        "abcxyzABCXYZ",
        "Hello, World! 123",
        "flag{rot13_is_a_classic_cipher_for_ctf}",
        "café",
        "The quick brown fox jumps over the lazy dog.",
    ];
    for sample in samples {
        for shift in 0..=26u8 {
            assert_eq!(
                rot::rotate(sample, shift),
                rotate_ref(sample, shift),
                "shift={shift} sample={sample:?}"
            );
        }
    }
}

#[test]
fn rotate_simd_tails_match_ref() {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz 0123!";
    for len in 0..=40usize {
        let raw = &alphabet[..len.min(alphabet.len())];
        let s = std::str::from_utf8(raw).unwrap();
        for shift in 0u8..26 {
            assert_eq!(
                rot::rotate(s, shift),
                rotate_ref(s, shift),
                "len={len} shift={shift}"
            );
        }
    }
}

#[test]
fn rotate_long_ascii_roundtrip() {
    let pangram = "The quick brown fox jumps over the lazy dog. ";
    let long = pangram.repeat(200);
    let shifted = rot::rotate(&long, 13);
    assert_eq!(rot::rotate(&shifted, 13), long);
    assert_eq!(shifted, rotate_ref(&long, 13));
    for shift in [1u8, 3, 7, 13, 25] {
        assert_eq!(rot::rotate(&long, shift), rotate_ref(&long, shift));
    }
}
