use happy_cracking::crypto::zipcrack;
use std::fs;
use std::io::{Cursor, Write};
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};
use zip::AesMode;
use zip::write::{FileOptions, ZipWriter};

fn scratch_file(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("zipcrack_{tag}_{}_{nanos}", std::process::id()))
}

fn make_encrypted_zip(raw: &str, content: &str) -> Vec<u8> {
    let secret = String::new() + raw;
    let mut buf = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut buf);
        let options: FileOptions<'_, '_, ()> = FileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .with_aes_encryption(AesMode::Aes256, &secret);
        writer.start_file("flag.txt", options).unwrap();
        writer.write_all(content.as_bytes()).unwrap();
        writer.finish().unwrap();
    }
    buf.into_inner()
}

fn make_encrypted_zip_files(raw: &str, files: &[(&str, &str)]) -> Vec<u8> {
    let secret = String::new() + raw;
    let mut buf = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut buf);
        for (name, content) in files {
            let options: FileOptions<'_, '_, ()> = FileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated)
                .with_aes_encryption(AesMode::Aes256, &secret);
            writer.start_file(*name, options).unwrap();
            writer.write_all(content.as_bytes()).unwrap();
        }
        writer.finish().unwrap();
    }
    buf.into_inner()
}

fn run_zipcrack(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_happy-cracking"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn zipcrack_dict_cli_recovers_wordlist_password() {
    let zip_path = scratch_file("cli_dict_zip");
    let wl_path = scratch_file("cli_dict_wl");
    fs::write(&zip_path, make_encrypted_zip("s3cr3t", "flag{zip_cracked}")).unwrap();
    fs::write(&wl_path, "wrong\ns3cr3t\n").unwrap();
    let output = run_zipcrack(&[
        "zipcrack",
        "dict",
        "--file",
        zip_path.to_str().unwrap(),
        "--wordlist",
        wl_path.to_str().unwrap(),
    ]);
    let _ = fs::remove_file(&zip_path);
    let _ = fs::remove_file(&wl_path);
    assert!(output.status.success(), "{:?}", output.stderr);
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "Found password: s3cr3t\n"
    );
}

#[test]
fn zipcrack_dict_cli_rejects_oversized_wordlist_entry() {
    let zip_path = scratch_file("cli_dict_oversize_zip");
    let wl_path = scratch_file("cli_dict_oversize_wl");
    fs::write(&zip_path, make_encrypted_zip("s3cr3t", "flag{zip_cracked}")).unwrap();
    fs::write(
        &wl_path,
        format!("{}\ns3cr3t\n", "A".repeat(zipcrack::MAX_WORD_LEN + 1)),
    )
    .unwrap();
    let output = run_zipcrack(&[
        "zipcrack",
        "dict",
        "--file",
        zip_path.to_str().unwrap(),
        "--wordlist",
        wl_path.to_str().unwrap(),
    ]);
    let _ = fs::remove_file(&zip_path);
    let _ = fs::remove_file(&wl_path);
    assert!(!output.status.success());
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(
        err.contains(&zipcrack::MAX_WORD_LEN.to_string()) && err.contains("Denial of Service"),
        "unexpected stderr: {err}"
    );
}

#[test]
fn zipcrack_mask_cli_recovers_wordgen_pattern() {
    let path = scratch_file("cli_mask");
    fs::write(&path, make_encrypted_zip("AB01Z", "flag{zip_cracked}")).unwrap();
    let output = run_zipcrack(&[
        "zipcrack",
        "mask",
        "--file",
        path.to_str().unwrap(),
        "--mask",
        "AB?c?cZ",
        "--charset",
        "01",
    ]);
    let _ = fs::remove_file(&path);
    assert!(output.status.success(), "{:?}", output.stderr);
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "Found password: AB01Z\n"
    );
}

#[test]
fn zipcrack_brute_cli_recovers_enumerated_password() {
    let path = scratch_file("cli_brute");
    fs::write(&path, make_encrypted_zip("042", "flag{zip_cracked}")).unwrap();
    let output = run_zipcrack(&[
        "zipcrack",
        "brute",
        "--file",
        path.to_str().unwrap(),
        "--charset",
        "0123456789",
        "--min-len",
        "3",
        "--max-len",
        "3",
    ]);
    let _ = fs::remove_file(&path);
    assert!(output.status.success(), "{:?}", output.stderr);
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "Found password: 042\n"
    );
}

#[test]
fn zipcrack_info_cli_escapes_control_characters_in_names() {
    let path = scratch_file("cli_info_ctrl");
    let name = "a\r\u{1b}[31mb.txt";
    fs::write(&path, make_encrypted_zip_files("pw", &[(name, "x")])).unwrap();
    let output = run_zipcrack(&["zipcrack", "info", "--file", path.to_str().unwrap()]);
    let _ = fs::remove_file(&path);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(!stdout.contains('\r'), "{stdout:?}");
    assert!(!stdout.contains('\u{1b}'), "{stdout:?}");
    assert!(stdout.contains("a\\rU+001B[31mb.txt"), "{stdout:?}");
    assert!(stdout.contains("encrypted=true"), "{stdout:?}");
}

#[test]
fn zipcrack_info_cli_prints_plain_entry_name() {
    let path = scratch_file("cli_info_plain");
    fs::write(&path, make_encrypted_zip("pw", "flag{zip_cracked}")).unwrap();
    let output = run_zipcrack(&["zipcrack", "info", "--file", path.to_str().unwrap()]);
    let _ = fs::remove_file(&path);
    assert!(output.status.success(), "{:?}", output.stderr);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("flag.txt"), "{stdout:?}");
    assert!(stdout.contains("encrypted=true"), "{stdout:?}");
}

#[test]
fn zipcrack_random_cli_recovers_single_charset_password() {
    let path = scratch_file("cli_random");
    fs::write(&path, make_encrypted_zip("zzzz", "flag{zip_cracked}")).unwrap();
    let output = run_zipcrack(&[
        "zipcrack",
        "random",
        "--file",
        path.to_str().unwrap(),
        "--length",
        "4",
        "--count",
        "2",
        "--charset",
        "z",
    ]);
    let _ = fs::remove_file(&path);
    assert!(output.status.success(), "{:?}", output.stderr);
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "Found password: zzzz\n"
    );
}
