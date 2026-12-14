use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn scratch_file(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("portscan_{tag}_{}_{nanos}", std::process::id()))
}

fn run_portscan(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_happy-cracking"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn portscan_parse_cli_escapes_control_characters_in_service() {
    let path = scratch_file("cli_parse_ctrl");
    fs::write(
        &path,
        "Host: 127.0.0.1 ()  Ports: 12345/open/tcp//http\r\u{1b}[31m///\n",
    )
    .unwrap();
    let output = run_portscan(&["portscan", "parse", path.to_str().unwrap(), "--all"]);
    let _ = fs::remove_file(&path);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(!stdout.contains('\r'), "{stdout:?}");
    assert!(!stdout.contains('\u{1b}'), "{stdout:?}");
    assert!(stdout.contains("http\\rU+001B[31m"), "{stdout:?}");
}

#[test]
fn portscan_parse_cli_prints_plain_service_name() {
    let path = scratch_file("cli_parse_plain");
    fs::write(&path, "22/tcp   open  ssh\n").unwrap();
    let output = run_portscan(&["portscan", "parse", path.to_str().unwrap(), "--all"]);
    let _ = fs::remove_file(&path);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("ssh"), "{stdout:?}");
    assert!(stdout.contains("22"), "{stdout:?}");
}
