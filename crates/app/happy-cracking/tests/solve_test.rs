use std::process::Command;

fn run_solve(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_happy-cracking"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn solve_cli_escapes_control_characters() {
    let output = run_solve(&[
        "solve",
        "run",
        "a%0D%1B[31mb",
        "--top",
        "32",
        "--max-rails",
        "2",
        "--substitution-iters",
        "0",
    ]);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(!stdout.contains('\r'), "{stdout:?}");
    assert!(!stdout.contains('\u{1b}'), "{stdout:?}");
    assert!(stdout.contains("\\rU+001B"), "{stdout:?}");
}
