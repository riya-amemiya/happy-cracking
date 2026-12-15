use std::process::Command;

const CTRL_PLAIN: &str = "123\r\u{1b}[31;456";

fn run_railfence(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_happy-cracking"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn railfence_bruteforce_cli_escapes_control_characters() {
    let output = run_railfence(&["railfence", "bruteforce", CTRL_PLAIN, "--max-rails", "12"]);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(!stdout.contains('\r'), "{stdout:?}");
    assert!(!stdout.contains('\u{1b}'), "{stdout:?}");
    assert!(stdout.contains("123\\rU+001B[31;456"), "{stdout:?}");
}

#[test]
fn railfence_bruteforce_cli_prints_plain_ascii() {
    let output = run_railfence(&["railfence", "bruteforce", "HOREL OLLWD"]);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("Rails 3: HELLO WORLD"), "{stdout:?}");
}
