use happy_cracking::crypto::vigenere;
use std::process::Command;

const CTRL_PLAIN: &str = "a\r\u{1b}[31mb";

fn run_vigenere(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_happy-cracking"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn vigenere_crack_cli_escapes_control_characters() {
    let plaintext = format!(
        "THEQUICKBROWNFOXJUMPSOVERTHELAZYDOG\
         THEQUICKBROWNFOXJUMPSOVERTHELAZYDOG\
         THEQUICKBROWNFOXJUMPSOVERTHELAZYDOG{CTRL_PLAIN}"
    );
    let ciphertext = vigenere::encrypt(&plaintext, "KEY").unwrap();
    let output = run_vigenere(&["vigenere", "crack", &ciphertext, "--key-length", "3"]);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(!stdout.contains('\r'), "{stdout:?}");
    assert!(!stdout.contains('\u{1b}'), "{stdout:?}");
    assert!(stdout.contains("a\\rU+001B[31mb"), "{stdout:?}");
}

#[test]
fn vigenere_crack_cli_prints_plain_ascii() {
    let plaintext = "THEQUICKBROWNFOXJUMPSOVERTHELAZYDOG\
                     THEQUICKBROWNFOXJUMPSOVERTHELAZYDOG\
                     THEQUICKBROWNFOXJUMPSOVERTHELAZYDOG";
    let ciphertext = vigenere::encrypt(plaintext, "KEY").unwrap();
    let output = run_vigenere(&["vigenere", "crack", &ciphertext, "--key-length", "3"]);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("Key: KEY"), "{stdout:?}");
    assert!(stdout.contains("Plaintext: THEQUICKBROWNFOX"), "{stdout:?}");
}
