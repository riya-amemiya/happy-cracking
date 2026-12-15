use happy_cracking::crypto::hashcrack::MAX_SALT_LEN;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn scratch_wordlist(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("hashcrack_wl_{tag}_{}_{nanos}", std::process::id()))
}

#[test]
fn test_dict_cli_wordlist_skips_blank_and_strips_crlf() {
    use std::io::Write;
    use std::process::Command;

    let mut path = std::env::temp_dir();
    path.push(format!("hashcrack_wl_{}.txt", std::process::id()));
    {
        let mut file = std::fs::File::create(&path).unwrap();
        write!(file, "nope\r\n\nhello\r\n").unwrap();
    }
    let out = Command::new(env!("CARGO_BIN_EXE_happy-cracking"))
        .args([
            "hashcrack",
            "dict",
            "5d41402abc4b2a76b9719d911017c592",
            "-w",
        ])
        .arg(&path)
        .args(["--algo", "md5"])
        .output()
        .unwrap();
    let _ = std::fs::remove_file(&path);
    assert!(out.status.success(), "stderr {:?}", out.stderr);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("Found: hello"),
        "unexpected stdout: {stdout}"
    );
}

#[test]
fn test_dict_cli_rejects_salt_above_cap() {
    use std::process::Command;

    let path = scratch_wordlist("salt_cap");
    fs::write(&path, "hello\n").unwrap();
    let salt = "x".repeat(MAX_SALT_LEN + 1);
    let out = Command::new(env!("CARGO_BIN_EXE_happy-cracking"))
        .args([
            "hashcrack",
            "dict",
            "5d41402abc4b2a76b9719d911017c592",
            "-w",
        ])
        .arg(&path)
        .args(["--algo", "md5", "--salt", &salt])
        .output()
        .unwrap();
    let _ = fs::remove_file(&path);
    assert!(!out.status.success(), "stderr {:?}", out.stderr);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains(&MAX_SALT_LEN.to_string()),
        "unexpected stderr: {stderr}"
    );
}
