use happy_cracking::crypto::atbash;

fn atbash_ref(input: &str) -> String {
    let mut bytes = input.as_bytes().to_vec();
    for b in &mut bytes {
        if b.is_ascii_uppercase() {
            *b = b'Z' - (*b - b'A');
        } else if b.is_ascii_lowercase() {
            *b = b'z' - (*b - b'a');
        }
    }
    String::from_utf8(bytes).expect("ref atbash preserves UTF-8")
}

#[test]
fn test_transform_uppercase() {
    assert_eq!(atbash::transform("ABC"), "ZYX");
    assert_eq!(atbash::transform("XYZ"), "CBA");
}

#[test]
fn test_transform_lowercase() {
    assert_eq!(atbash::transform("abc"), "zyx");
}

#[test]
fn test_transform_mixed() {
    assert_eq!(atbash::transform("Hello"), "Svool");
}

#[test]
fn test_preserve_non_alpha() {
    assert_eq!(atbash::transform("Hello, World!"), "Svool, Dliow!");
}

#[test]
fn test_self_inverse() {
    let original = "Hello World";
    let transformed = atbash::transform(original);
    let back = atbash::transform(&transformed);
    assert_eq!(back, original);
}

#[test]
fn transform_empty() {
    assert_eq!(atbash::transform(""), "");
}

#[test]
fn transform_preserves_unicode() {
    let input = "café Hello こんにちは";
    assert_eq!(atbash::transform(input), atbash_ref(input));
    assert_eq!(atbash::transform(input), "xzué Svool こんにちは");
}

#[test]
fn transform_samples_match_ref() {
    let samples = [
        "",
        "Hello",
        "XYZ",
        "abcxyzABCXYZ",
        "Hello, World! 123",
        "flag{atbash_is_a_classic_cipher_for_ctf}",
        "café",
        "The quick brown fox jumps over the lazy dog.",
        "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
        "abcdefghijklmnopqrstuvwxyz",
    ];
    for sample in samples {
        assert_eq!(
            atbash::transform(sample),
            atbash_ref(sample),
            "sample={sample:?}"
        );
    }
}

#[test]
fn transform_simd_tails_match_ref() {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz 0123!";
    for len in 0..=40usize {
        let raw = &alphabet[..len.min(alphabet.len())];
        let s = std::str::from_utf8(raw).unwrap();
        assert_eq!(atbash::transform(s), atbash_ref(s), "len={len}");
    }
}

#[test]
fn transform_long_ascii_roundtrip() {
    let pangram = "The quick brown fox jumps over the lazy dog. ";
    let long = pangram.repeat(200);
    let shifted = atbash::transform(&long);
    assert_eq!(atbash::transform(&shifted), long);
    assert_eq!(shifted, atbash_ref(&long));
}
