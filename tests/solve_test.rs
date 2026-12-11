use happy_cracking::crypto::solve::{
    self, SolveAction, SolveOptions, looks_like_flag, score_plaintext,
};
use happy_cracking::crypto::substitution;
use std::process::Command;

#[test]
fn looks_like_flag_detects_flag_brace() {
    assert!(looks_like_flag("flag{hello_world}"));
    assert!(looks_like_flag("FLAG{hello}"));
    assert!(looks_like_flag("CTF{abc}"));
    assert!(looks_like_flag("picoctf{xyz}"));
    assert!(looks_like_flag("HK{x}"));
    assert!(looks_like_flag("hk{x}"));
    assert!(looks_like_flag("xxxx{yyyy}"));
    assert!(looks_like_flag("flag{"));
    assert!(!looks_like_flag("nope"));
    assert!(!looks_like_flag("{x}"));
}

#[test]
fn score_prefers_flag_and_english() {
    let flag = score_plaintext("flag{test}");
    let random = score_plaintext("xqzjw vbnmpl");
    assert!(flag > random);
}

#[test]
fn solve_caesar_recovers_hello() {
    // "Khoor" is "Hello" with shift 3
    let results = solve::solve(
        "Khoor",
        &SolveOptions {
            substitution_iters: 0,
            max_rails: 3,
            aggressive: false,
            max_depth: 2,
        },
    );
    assert!(
        results
            .iter()
            .any(|c| c.plaintext.to_ascii_lowercase().contains("hello")),
        "expected Hello in candidates, got {:?}",
        results
            .iter()
            .map(|c| c.plaintext.clone())
            .take(10)
            .collect::<Vec<_>>()
    );
}

#[test]
fn solve_base64_layer() {
    // "flag{b64}" base64
    let encoded = "ZmxhZ3tiNjR9";
    let results = solve::solve(
        encoded,
        &SolveOptions {
            substitution_iters: 0,
            max_rails: 2,
            aggressive: true,
            max_depth: 3,
        },
    );
    assert!(
        results.iter().any(|c| c.plaintext.contains("flag{")),
        "expected flag in candidates"
    );
}

#[test]
fn solve_empty_input() {
    let results = solve::solve("", &SolveOptions::default());
    assert!(results.is_empty());
}

#[test]
fn solve_run_rejects_excessive_substitution_iters() {
    let action = SolveAction::Run {
        input: "HELLOWORLD".to_string(),
        top: 5,
        max_rails: 3,
        substitution_iters: substitution::MAX_SOLVE_ITERATIONS + 1,
        aggressive: false,
        max_depth: 2,
    };
    let start = std::time::Instant::now();
    let res = solve::run(action);
    assert!(
        res.is_err(),
        "Expected error for excessive substitution_iters"
    );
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
fn check_solve_input_len_rejects_oversized() {
    let start = std::time::Instant::now();
    let err = solve::check_solve_input_len("abcd", 2).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
    assert!(
        start.elapsed().as_millis() < 100,
        "oversized solve input must be rejected before cipher trials"
    );
}

#[test]
fn check_solve_input_len_accepts_len_at_limit() {
    solve::check_solve_input_len("ab", 2).unwrap();
}

#[test]
fn check_solve_input_len_accepts_empty() {
    solve::check_solve_input_len("", 16).unwrap();
}

#[test]
fn run_rejects_oversized_solve_input() {
    let start = std::time::Instant::now();
    let err = solve::run(SolveAction::Run {
        input: "a".repeat(solve::MAX_SOLVE_BYTES + 1),
        top: 5,
        max_rails: 3,
        substitution_iters: 0,
        aggressive: false,
        max_depth: 2,
    })
    .unwrap_err()
    .to_string();
    assert!(err.contains("Denial of Service"), "unexpected error: {err}");
    assert!(
        start.elapsed().as_millis() < 100,
        "oversized solve CLI input must be rejected before cipher trials"
    );
}

#[test]
fn run_solves_under_limit() {
    solve::run(SolveAction::Run {
        input: "Khoor".into(),
        top: 5,
        max_rails: 3,
        substitution_iters: 0,
        aggressive: false,
        max_depth: 2,
    })
    .unwrap();
}

#[test]
fn check_solve_top_rejects_oversized() {
    let start = std::time::Instant::now();
    let err = solve::check_solve_top(solve::MAX_SOLVE_TOP + 1).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
    assert!(
        start.elapsed().as_millis() < 100,
        "oversized --top must be rejected before cipher trials"
    );
}

#[test]
fn check_solve_top_accepts_at_limit() {
    solve::check_solve_top(solve::MAX_SOLVE_TOP).unwrap();
    solve::check_solve_top(0).unwrap();
}

fn run_solve(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_happy-cracking"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn display_solve_text_escapes_control_characters() {
    assert_eq!(solve::display_solve_text("flag{solve}"), "flag{solve}");
    assert_eq!(solve::display_solve_text("a\nb"), "a\nb");
    assert_eq!(solve::display_solve_text("a\tb"), "a\tb");
    assert_eq!(solve::display_solve_text("a\rb"), "a\\rb");
    assert_eq!(solve::display_solve_text("a\0b"), "aU+0000b");
    assert_eq!(solve::display_solve_text("a\u{1b}[31mb"), "aU+001B[31mb");
    assert!(!solve::display_solve_text("a\rb").contains('\r'));
    assert!(!solve::display_solve_text("a\u{1b}b").contains('\u{1b}'));
}

#[test]
fn solve_keeps_raw_control_characters_in_candidates() {
    let results = solve::solve(
        "a%0D%1B[31mb",
        &SolveOptions {
            substitution_iters: 0,
            max_rails: 2,
            aggressive: false,
            max_depth: 2,
        },
    );
    assert!(
        results
            .iter()
            .any(|c| c.plaintext.contains('\r') && c.plaintext.contains('\u{1b}')),
        "expected raw C0 in library candidates, got {:?}",
        results
            .iter()
            .map(|c| c.plaintext.clone())
            .take(8)
            .collect::<Vec<_>>()
    );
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

#[test]
fn run_rejects_excessive_top() {
    let start = std::time::Instant::now();
    let err = solve::run(SolveAction::Run {
        input: "Khoor".into(),
        top: solve::MAX_SOLVE_TOP + 1,
        max_rails: 3,
        substitution_iters: 0,
        aggressive: false,
        max_depth: 2,
    })
    .unwrap_err()
    .to_string();
    assert!(err.contains("Denial of Service"), "unexpected error: {err}");
    assert!(
        start.elapsed().as_millis() < 100,
        "oversized --top must be rejected before cipher trials"
    );
}
