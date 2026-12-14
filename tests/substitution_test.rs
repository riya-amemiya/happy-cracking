use happy_cracking::crypto::substitution;
use std::process::Command;

const CTRL_PLAIN: &str = "123\r\u{1b}[31;456";

fn run_substitution(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_happy-cracking"))
        .args(args)
        .output()
        .unwrap()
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
