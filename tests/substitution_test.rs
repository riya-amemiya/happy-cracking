use happy_cracking::crypto::substitution::{self, MAX_SOLVE_BYTES, SubstitutionAction};
use std::process::Command;

const CTRL_PLAIN: &str = "123\r\u{1b}[31;456";

fn run_substitution(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_happy-cracking"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn test_encode_atbash_alphabet() {
    let alphabet = "ZYXWVUTSRQPONMLKJIHGFEDCBA";
    assert_eq!(substitution::encode("HELLO", alphabet).unwrap(), "SVOOL");
}

#[test]
fn test_decode_atbash_alphabet() {
    let alphabet = "ZYXWVUTSRQPONMLKJIHGFEDCBA";
    assert_eq!(substitution::decode("SVOOL", alphabet).unwrap(), "HELLO");
}

#[test]
fn test_roundtrip() {
    let alphabet = "QWERTYUIOPASDFGHJKLZXCVBNM";
    let original = "The quick brown fox";
    let encoded = substitution::encode(original, alphabet).unwrap();
    let decoded = substitution::decode(&encoded, alphabet).unwrap();
    assert_eq!(decoded, original);
}

#[test]
fn test_preserve_non_alpha() {
    let alphabet = "ZYXWVUTSRQPONMLKJIHGFEDCBA";
    assert_eq!(
        substitution::encode("Hello, World!", alphabet).unwrap(),
        "Svool, Dliow!"
    );
}

#[test]
fn test_invalid_alphabet_too_short() {
    assert!(substitution::encode("HELLO", "ABC").is_err());
}

#[test]
fn test_invalid_alphabet_duplicate() {
    assert!(substitution::encode("HELLO", "AAXWVUTSRQPONMLKJIHGFEDCBA").is_err());
}

#[test]
fn test_empty_input() {
    let alphabet = "ZYXWVUTSRQPONMLKJIHGFEDCBA";
    assert_eq!(substitution::encode("", alphabet).unwrap(), "");
}

#[test]
fn test_lowercase_preserved() {
    let alphabet = "ZYXWVUTSRQPONMLKJIHGFEDCBA";
    assert_eq!(substitution::encode("hello", alphabet).unwrap(), "svool");
}

#[test]
fn test_solve_returns_result() {
    // Use enough English text so frequency analysis has data to work with
    let alphabet = "ZYXWVUTSRQPONMLKJIHGFEDCBA";
    let plaintext = "THE QUICK BROWN FOX JUMPS OVER THE LAZY DOG THIS IS A LONGER TEXT TO HELP WITH FREQUENCY ANALYSIS";
    let ciphertext = substitution::encode(plaintext, alphabet).unwrap();
    let (key, result, score) = substitution::solve(&ciphertext, 10000).unwrap();
    assert_eq!(key, "UCYLVMTNSDAGFKRJXIHPWEBQZO");
    assert!(!result.is_empty());
    assert!(score > 0.0);
    assert_eq!(key.len(), 26);
}

#[test]
fn test_solve_empty_and_single_letter() {
    let (key, text, score) = substitution::solve("", 100).unwrap();
    assert_eq!(key.len(), 26);
    assert!(text.is_empty());
    assert_eq!(score, 0.0);

    let (key, text, score) = substitution::solve("A", 100).unwrap();
    assert_eq!(key.len(), 26);
    assert_eq!(text, "E");
    assert_eq!(score, 0.0);
}

#[test]
fn test_solve_rejects_excessive_iterations() {
    use std::time::Instant;

    let start = Instant::now();
    let res = substitution::solve("HELLOWORLD", substitution::MAX_SOLVE_ITERATIONS + 1);
    assert!(res.is_err(), "Expected error for excessive iterations");
    let err = res.unwrap_err().to_string();
    assert!(
        err.contains("exceeds the maximum allowed limit"),
        "unexpected error: {err}"
    );
    assert!(
        start.elapsed().as_millis() < 100,
        "Rejection took too long: {:?}",
        start.elapsed()
    );
}

#[test]
fn test_flag_format() {
    let alphabet = "QWERTYUIOPASDFGHJKLZXCVBNM";
    let encoded = substitution::encode("flag{substitution_cipher}", alphabet).unwrap();
    let decoded = substitution::decode(&encoded, alphabet).unwrap();
    assert_eq!(decoded, "flag{substitution_cipher}");
}

#[test]
fn check_solve_input_len_rejects_oversized() {
    let start = std::time::Instant::now();
    let err = substitution::check_solve_input_len("abcd", 2).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
    assert!(
        start.elapsed().as_millis() < 100,
        "oversized substitution solve input must be rejected before hill-climbing"
    );
}

#[test]
fn check_solve_input_len_accepts_len_at_limit() {
    substitution::check_solve_input_len("ab", 2).unwrap();
}

#[test]
fn check_solve_input_len_accepts_empty() {
    substitution::check_solve_input_len("", 16).unwrap();
}

#[test]
fn run_rejects_oversized_solve_input() {
    let start = std::time::Instant::now();
    let err = substitution::run(SubstitutionAction::Solve {
        input: "A".repeat(MAX_SOLVE_BYTES + 1),
        iterations: 1,
    })
    .unwrap_err()
    .to_string();
    assert!(err.contains("Denial of Service"), "unexpected error: {err}");
    assert!(
        start.elapsed().as_millis() < 100,
        "oversized substitution solve CLI input must be rejected before hill-climbing"
    );
}

#[test]
fn run_solves_under_limit() {
    substitution::run(SubstitutionAction::Solve {
        input: "KHOOR".into(),
        iterations: 10,
    })
    .unwrap();
}

#[test]
fn library_solve_stays_unbounded() {
    let input = "A".repeat(MAX_SOLVE_BYTES + 1);
    let (key, text, _) = substitution::solve(&input, 1).unwrap();
    assert_eq!(key.len(), 26);
    assert_eq!(text.len(), MAX_SOLVE_BYTES + 1);
}

#[test]
fn display_substitution_text_escapes_control_characters() {
    assert_eq!(
        substitution::display_substitution_text("flag{substitution}"),
        "flag{substitution}"
    );
    assert_eq!(substitution::display_substitution_text("a\nb"), "a\\nb");
    assert_eq!(substitution::display_substitution_text("a\tb"), "a\\tb");
    assert_eq!(substitution::display_substitution_text("a\rb"), "a\\rb");
    assert_eq!(substitution::display_substitution_text("a\0b"), "aU+0000b");
    assert_eq!(
        substitution::display_substitution_text("a\u{1b}[31mb"),
        "aU+001B[31mb"
    );
    assert_eq!(
        substitution::display_substitution_text("a\u{7f}b"),
        "aU+007Fb"
    );
    assert!(!substitution::display_substitution_text("a\rb").contains('\r'));
    assert!(!substitution::display_substitution_text("a\u{1b}b").contains('\u{1b}'));
}

#[test]
fn solve_keeps_raw_control_characters() {
    let (_, text, _) = substitution::solve(&format!("HELLO{CTRL_PLAIN}"), 1).unwrap();
    assert!(text.contains('\r'));
    assert!(text.contains('\u{1b}'));
    assert!(text.contains("123"));
    assert!(text.contains("456"));
}

#[test]
fn substitution_solve_cli_escapes_control_characters() {
    let input = format!(
        "THE QUICK BROWN FOX JUMPS OVER THE LAZY DOG THIS IS A LONGER TEXT TO HELP WITH FREQUENCY ANALYSIS{CTRL_PLAIN}"
    );
    let output = run_substitution(&["substitution", "solve", &input, "--iterations", "10"]);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(!stdout.contains('\r'), "{stdout:?}");
    assert!(!stdout.contains('\u{1b}'), "{stdout:?}");
    assert!(stdout.contains("123\\rU+001B[31;456"), "{stdout:?}");
}

#[test]
fn substitution_solve_cli_prints_plain_ascii() {
    let plaintext = "THE QUICK BROWN FOX JUMPS OVER THE LAZY DOG THIS IS A LONGER TEXT TO HELP WITH FREQUENCY ANALYSIS";
    let alphabet = "ZYXWVUTSRQPONMLKJIHGFEDCBA";
    let ciphertext = substitution::encode(plaintext, alphabet).unwrap();
    let output = run_substitution(&["substitution", "solve", &ciphertext, "--iterations", "10"]);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("Best key: "), "{stdout:?}");
    assert!(stdout.contains("Plaintext: "), "{stdout:?}");
}
