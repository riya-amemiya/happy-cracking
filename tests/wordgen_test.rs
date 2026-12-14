use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

#[test]
fn wordgen_enumerate_cli_streams_lines() {
    let output = Command::new(env!("CARGO_BIN_EXE_happy-cracking"))
        .args([
            "wordgen",
            "enumerate",
            "--charset",
            "ab",
            "--min-len",
            "1",
            "--max-len",
            "1",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output.stderr);
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "a\nb\n");
}

#[test]
fn wordgen_mask_cli_streams_fixed_pattern() {
    let output = Command::new(env!("CARGO_BIN_EXE_happy-cracking"))
        .args(["wordgen", "mask", "A?c", "--charset", "01"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output.stderr);
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "A0\nA1\n");
}

#[test]
fn wordgen_random_cli_streams_requested_count() {
    let output = Command::new(env!("CARGO_BIN_EXE_happy-cracking"))
        .args([
            "wordgen",
            "random",
            "--length",
            "4",
            "--count",
            "3",
            "--charset",
            "x",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output.stderr);
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "xxxx\nxxxx\nxxxx\n"
    );
}

#[test]
fn wordgen_exits_successfully_when_downstream_pipe_closes() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_happy-cracking"))
        .args([
            "wordgen",
            "enumerate",
            "--charset",
            "ab",
            "--min-len",
            "1",
            "--max-len",
            "25",
            "--force",
        ])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();

    let mut first_line = String::new();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    output.read_line(&mut first_line).unwrap();
    assert_eq!(first_line, "a\n");
    drop(output);

    assert!(child.wait().unwrap().success());
}
