use std::process::Command;

fn run_auto(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_happy-cracking"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn auto_decode_cli_escapes_control_characters() {
    let output = run_auto(&["auto", "decode", "a%0D%1B[31mb"]);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(!stdout.contains('\r'), "{stdout:?}");
    assert!(!stdout.contains('\u{1b}'), "{stdout:?}");
    assert!(stdout.contains("a\\rU+001B[31mb"), "{stdout:?}");
}

#[test]
fn auto_decode_cli_keeps_newlines_and_tabs() {
    let output = run_auto(&["auto", "decode", "a%0Ab%09c"]);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("a\nb\tc"), "{stdout:?}");
}
