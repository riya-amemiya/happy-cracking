use std::process::Command;

const CTRL_PLAIN: &str = "123\r\u{1b}[31;456";

fn run_caesar(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_happy-cracking"))
        .args(args)
        .output()
        .unwrap()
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
