use happy_cracking::crypto::autodecode;
use std::process::Command;

#[test]
fn test_detect_base64() {
    let results = autodecode::detect_and_decode("SGVsbG8gV29ybGQ=");
    assert!(
        results
            .iter()
            .any(|(enc, dec)| *enc == "Base64" && dec == "Hello World")
    );
}

#[test]
fn test_detect_hex() {
    let results = autodecode::detect_and_decode("48656c6c6f");
    assert!(
        results
            .iter()
            .any(|(enc, dec)| *enc == "Hex" && dec == "Hello")
    );
}

#[test]
fn test_detect_url() {
    let results = autodecode::detect_and_decode("Hello%20World");
    assert!(
        results
            .iter()
            .any(|(enc, dec)| *enc == "URL" && dec == "Hello World")
    );
}

#[test]
fn test_detect_binary() {
    let results = autodecode::detect_and_decode("01001000 01101001");
    assert!(
        results
            .iter()
            .any(|(enc, dec)| *enc == "Binary" && dec == "Hi")
    );
}

#[test]
fn test_detect_morse() {
    let results = autodecode::detect_and_decode(".... ..");
    assert!(
        results
            .iter()
            .any(|(enc, dec)| *enc == "Morse" && dec == "HI")
    );
}

#[test]
fn test_detect_base91() {
    let results = autodecode::detect_and_decode(">OwJh>A");
    assert!(
        results
            .iter()
            .any(|(enc, dec)| *enc == "Base91" && dec == "Hello")
    );
}

#[test]
fn test_detect_base91_flag() {
    let encoded = happy_cracking::crypto::base91::encode("flag{base91_test}").unwrap();
    let results = autodecode::detect_and_decode(&encoded);
    assert!(
        results
            .iter()
            .any(|(enc, dec)| *enc == "Base91" && dec == "flag{base91_test}")
    );
}

#[test]
fn test_detect_base85() {
    let results = autodecode::detect_and_decode("87cURDZ");
    assert!(
        results
            .iter()
            .any(|(enc, dec)| *enc == "Base85" && dec == "Hello")
    );
}

#[test]
fn test_detect_base62() {
    let encoded = happy_cracking::crypto::base62::encode("flag{b62}");
    let results = autodecode::detect_and_decode(&encoded);
    assert!(
        results
            .iter()
            .any(|(enc, dec)| *enc == "Base62" && dec == "flag{b62}")
    );
}

#[test]
fn test_detect_base45() {
    let results = autodecode::detect_and_decode("BB8");
    assert!(
        results
            .iter()
            .any(|(enc, dec)| *enc == "Base45" && dec == "AB")
    );
}

#[test]
fn test_detect_uuencode() {
    let results = autodecode::detect_and_decode("begin 644 data\n(9FQA9WMU=7T \n`\nend\n");
    assert!(
        results
            .iter()
            .any(|(enc, dec)| *enc == "UUencode" && dec == "flag{uu}")
    );
}

#[test]
fn test_detect_tapcode() {
    let results = autodecode::detect_and_decode(".. ...   . .....   ... .   ... .   ... ....");
    assert!(
        results
            .iter()
            .any(|(enc, dec)| *enc == "Tap code" && dec == "HELLO")
    );
}

#[test]
fn test_detect_semaphore() {
    let results = autodecode::detect_and_decode("2-3 1-6 3-2 3-2 3-6");
    assert!(
        results
            .iter()
            .any(|(enc, dec)| *enc == "Semaphore" && dec == "HELLO")
    );
}

#[test]
fn test_detect_baudot() {
    let results = autodecode::detect_and_decode("10100 00001 10010 10010 11000");
    assert!(
        results
            .iter()
            .any(|(enc, dec)| *enc == "Baudot" && dec == "HELLO")
    );
}

#[test]
fn test_detect_phone() {
    let results = autodecode::detect_and_decode("44 33 555-555 666");
    assert!(
        results
            .iter()
            .any(|(enc, dec)| *enc == "Phone keypad" && dec == "HELLO")
    );
}

#[test]
fn test_detect_baconian() {
    let results = autodecode::detect_and_decode("AABBB AABAA ABABA ABABA ABBAB");
    assert!(
        results
            .iter()
            .any(|(enc, dec)| *enc == "Baconian" && dec == "HELLO")
    );
}

#[test]
fn test_detect_a1z26() {
    let results = autodecode::detect_and_decode("8-5-12-12-15");
    assert!(
        results
            .iter()
            .any(|(enc, dec)| *enc == "A1Z26" && dec == "HELLO")
    );
}

#[test]
fn test_detect_quoted_printable() {
    let results = autodecode::detect_and_decode("caf=C3=A9=3D");
    assert!(
        results
            .iter()
            .any(|(enc, dec)| *enc == "Quoted-Printable" && dec == "caf\u{e9}=")
    );
}

#[test]
fn test_detect_nato() {
    let results = autodecode::detect_and_decode("HOTEL ECHO LIMA LIMA OSCAR");
    assert!(
        results
            .iter()
            .any(|(enc, dec)| *enc == "NATO" && dec == "HELLO")
    );
}

#[test]
fn test_detect_braille() {
    let results = autodecode::detect_and_decode("\u{2813}\u{2811}\u{2807}\u{2807}\u{2815}");
    assert!(
        results
            .iter()
            .any(|(enc, dec)| *enc == "Braille" && dec == "HELLO")
    );
}

#[test]
fn test_semaphore_not_detected_as_a1z26() {
    let results = autodecode::detect_and_decode("2-3 1-6 3-2 3-2 3-6");
    assert!(results.iter().all(|(enc, _)| *enc != "A1Z26"));
}

#[test]
fn test_plain_text_not_detected() {
    for input in [
        "Hello",
        "Khoor",
        "flag{hello}",
        "hello world",
        "password123",
    ] {
        let results = autodecode::detect_and_decode(input);
        assert!(results.is_empty(), "{input} -> {results:?}");
    }
}

#[test]
fn test_check_decode_depth_rejects_excessive() {
    use std::time::Instant;

    let start = Instant::now();
    let res = autodecode::check_decode_depth(autodecode::MAX_DECODE_DEPTH + 1);
    assert!(res.is_err(), "Expected error for excessive decode depth");
    let err = res.unwrap_err().to_string();
    assert!(
        err.contains("exceeds the maximum allowed limit"),
        "unexpected error: {err}"
    );
    assert!(
        start.elapsed().as_millis() < 100,
        "depth check should fail immediately, not recurse"
    );
}

#[test]
fn test_recursive_run_rejects_excessive_max_depth() {
    let res = autodecode::run(autodecode::AutoDecodeAction::Decode {
        input: "SGVsbG8=".to_string(),
        recursive: true,
        max_depth: autodecode::MAX_DECODE_DEPTH + 1,
        aggressive: false,
        max_nodes: 32,
    });
    assert!(
        res.is_err(),
        "recursive --max-depth above the cap must fail closed"
    );
}

#[test]
fn test_check_decode_depth_accepts_limit() {
    autodecode::check_decode_depth(autodecode::MAX_DECODE_DEPTH).unwrap();
    autodecode::check_decode_depth(1).unwrap();
}

#[test]
fn test_recursive_run_accepts_capped_depth() {
    autodecode::run(autodecode::AutoDecodeAction::Decode {
        input: "SGVsbG8=".to_string(),
        recursive: true,
        max_depth: 5,
        aggressive: false,
        max_nodes: 32,
    })
    .unwrap();
}

#[test]
fn recursive_node_cap_stops_at_one() {
    let nodes = autodecode::decode_recursive_with_limit("SGVsbG8=", 5, 1);
    assert_eq!(nodes, 1);
}

#[test]
fn recursive_node_cap_clamps_to_max_tree_nodes() {
    use std::time::Instant;

    let start = Instant::now();
    let nodes = autodecode::decode_recursive_with_limit(
        "SGVsbG8=",
        autodecode::MAX_DECODE_DEPTH,
        usize::MAX,
    );
    assert!(nodes >= 1);
    assert!(nodes <= autodecode::MAX_TREE_NODES);
    assert!(
        start.elapsed().as_millis() < 1000,
        "recursive decode must honor the node cap instead of expanding without bound"
    );
}

fn run_auto(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_happy-cracking"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn display_autodecode_text_escapes_control_characters() {
    assert_eq!(
        autodecode::display_autodecode_text("flag{auto}"),
        "flag{auto}"
    );
    assert_eq!(autodecode::display_autodecode_text("a\nb"), "a\nb");
    assert_eq!(autodecode::display_autodecode_text("a\tb"), "a\tb");
    assert_eq!(autodecode::display_autodecode_text("a\rb"), "a\\rb");
    assert_eq!(autodecode::display_autodecode_text("a\0b"), "aU+0000b");
    assert_eq!(
        autodecode::display_autodecode_text("a\u{1b}[31mb"),
        "aU+001B[31mb"
    );
    assert!(!autodecode::display_autodecode_text("a\rb").contains('\r'));
    assert!(!autodecode::display_autodecode_text("a\u{1b}b").contains('\u{1b}'));
}

#[test]
fn detect_and_decode_keeps_raw_control_characters() {
    let results = autodecode::detect_and_decode("a%0D%1B[31mb");
    let url = results
        .iter()
        .find(|(enc, _)| *enc == "URL")
        .map(|(_, dec)| dec.as_str())
        .expect("URL decode candidate");
    assert_eq!(url, "a\r\u{1b}[31mb");
    assert!(url.contains('\r'));
    assert!(url.contains('\u{1b}'));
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

#[test]
fn recursive_run_completes_with_node_cap() {
    use std::time::Instant;

    let start = Instant::now();
    autodecode::run(autodecode::AutoDecodeAction::Decode {
        input: "SGVsbG8=".to_string(),
        recursive: true,
        max_depth: autodecode::MAX_DECODE_DEPTH,
        aggressive: false,
        max_nodes: 32,
    })
    .unwrap();
    assert!(
        start.elapsed().as_millis() < 1000,
        "recursive CLI path must finish under the node cap"
    );
}
