use std::process::Command;

const CTRL_PLAIN: &str = "123\r\u{1b}[31;456";

fn run_affine(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_happy-cracking"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn affine_bruteforce_cli_escapes_control_characters() {
    let input = format!("RCLLA{CTRL_PLAIN}");
    let output = run_affine(&["affine", "bruteforce", &input]);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(!stdout.contains('\r'), "{stdout:?}");
    assert!(!stdout.contains('\u{1b}'), "{stdout:?}");
    assert!(stdout.contains("123\\rU+001B[31;456"), "{stdout:?}");
}

#[test]
fn affine_bruteforce_cli_prints_plain_ascii() {
    let output = run_affine(&["affine", "bruteforce", "RCLLA"]);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("a= 5, b= 8: HELLO"), "{stdout:?}");
}
