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

#[test]
fn dict_attack_recovers_password() {
    let bytes = make_encrypted_zip("s3cr3t", "flag{zip_cracked}");
    let words = ["wrong", "nope", "s3cr3t", "other"];
    let found = zipcrack::dict_attack(&bytes, &words);
    assert_eq!(found, Some("s3cr3t".to_string()));
}

#[test]
fn verify_password_accepts_correct() {
    let bytes = make_encrypted_zip("hunter2", "flag{zip_cracked}");
    assert!(zipcrack::verify_password(&bytes, "hunter2"));
}

#[test]
fn verify_password_rejects_wrong() {
    let bytes = make_encrypted_zip("hunter2", "flag{zip_cracked}");
    assert!(!zipcrack::verify_password(&bytes, "wrongpass"));
}

#[test]
fn brute_attack_recovers_short_numeric_password() {
    let bytes = make_encrypted_zip("042", "flag{zip_cracked}");
    let found = zipcrack::brute_attack(&bytes, "0123456789", 1, 3, false).unwrap();
    assert_eq!(found, Some("042".to_string()));
}

#[test]
fn brute_attack_not_found_returns_none() {
    let bytes = make_encrypted_zip("99", "flag{zip_cracked}");
    let found = zipcrack::brute_attack(&bytes, "abc", 1, 2, false).unwrap();
    assert_eq!(found, None);
}

#[test]
fn brute_attack_rejects_max_len_above_cap() {
    let bytes = make_encrypted_zip("xx", "flag{zip_cracked}");
    let err =
        zipcrack::brute_attack(&bytes, "a", 1, zipcrack::MAX_BRUTE_LEN + 1, false).unwrap_err();
    assert!(
        err.to_string()
            .contains(&zipcrack::MAX_BRUTE_LEN.to_string())
    );
}

#[cfg(target_pointer_width = "64")]
#[test]
fn brute_attack_rejects_len_beyond_u32() {
    let bytes = make_encrypted_zip("xx", "flag{zip_cracked}");
    let len = 1usize << 32;
    let err = zipcrack::brute_attack(&bytes, "ab", len, len, false).unwrap_err();
    assert!(
        err.to_string()
            .contains(&zipcrack::MAX_BRUTE_LEN.to_string())
    );
}

#[test]
fn brute_attack_rejects_charset_line_break() {
    let bytes = make_encrypted_zip("a", "flag{zip_cracked}");
    let err = zipcrack::brute_attack(&bytes, "a\n", 1, 1, false).unwrap_err();
    assert!(err.to_string().contains("line break"));
}

#[test]
fn brute_attack_deduplicates_charset_like_wordgen() {
    let bytes = make_encrypted_zip("a", "flag{zip_cracked}");
    let found = zipcrack::brute_attack(&bytes, &"a".repeat(100), 1, 5, false).unwrap();
    assert_eq!(found, Some("a".to_string()));
}

#[test]
fn mask_attack_recovers_pattern_password() {
    let bytes = make_encrypted_zip("AB01Z", "flag{zip_cracked}");
    let found = zipcrack::mask_attack(&bytes, "AB?c?cZ", "01").unwrap();
    assert_eq!(found, Some("AB01Z".to_string()));
}

#[test]
fn mask_attack_supports_literal_question_mark() {
    let bytes = make_encrypted_zip("A?Bx", "flag{zip_cracked}");
    let found = zipcrack::mask_attack(&bytes, "A??B?c", "x").unwrap();
    assert_eq!(found, Some("A?Bx".to_string()));
}

#[test]
fn mask_attack_literal_mask_has_one_candidate() {
    let bytes = make_encrypted_zip("fixed", "flag{zip_cracked}");
    let found = zipcrack::mask_attack(&bytes, "fixed", "ab").unwrap();
    assert_eq!(found, Some("fixed".to_string()));
}

#[test]
fn mask_attack_not_found_returns_none() {
    let bytes = make_encrypted_zip("nope", "flag{zip_cracked}");
    let found = zipcrack::mask_attack(&bytes, "AB?c", "01").unwrap();
    assert_eq!(found, None);
}

#[test]
fn brute_attack_expands_charset_tokens() {
    let bytes = make_encrypted_zip("07", "flag{zip_cracked}");
    let found = zipcrack::brute_attack(&bytes, "?d", 2, 2, false).unwrap();
    assert_eq!(found, Some("07".to_string()));
}

#[test]
fn mask_attack_supports_class_tokens_without_charset() {
    let bytes = make_encrypted_zip("a5", "flag{zip_cracked}");
    let found = zipcrack::mask_attack(&bytes, "?l?d", "").unwrap();
    assert_eq!(found, Some("a5".to_string()));
}

#[test]
fn mask_attack_rejects_unknown_token() {
    let bytes = make_encrypted_zip("ab", "flag{zip_cracked}");
    let err = zipcrack::mask_attack(&bytes, "?x", "ab").unwrap_err();
    assert!(err.to_string().contains("Unknown mask token"));
}

#[test]
fn mask_attack_rejects_length_above_cap() {
    let bytes = make_encrypted_zip("a", "flag{zip_cracked}");
    let mask = "a".repeat(zipcrack::MAX_BRUTE_LEN + 1);
    let err = zipcrack::mask_attack(&bytes, &mask, "a").unwrap_err();
    assert!(
        err.to_string()
            .contains(&zipcrack::MAX_BRUTE_LEN.to_string())
    );
}

#[test]
fn mask_attack_rejects_oversized_space() {
    let bytes = make_encrypted_zip("0123456789", "flag{zip_cracked}");
    let err = zipcrack::mask_attack(&bytes, &"?c".repeat(10), "0123456789").unwrap_err();
    assert!(err.to_string().contains("exceeds the limit"));
}

#[test]
fn random_attack_recovers_single_charset_password() {
    let bytes = make_encrypted_zip("zzzz", "flag{zip_cracked}");
    let found = zipcrack::random_attack(&bytes, "z", 4, 8).unwrap();
    assert_eq!(found, Some("zzzz".to_string()));
}

#[test]
fn random_attack_misses_when_charset_cannot_produce_password() {
    let bytes = make_encrypted_zip("b", "flag{zip_cracked}");
    let found = zipcrack::random_attack(&bytes, "a", 1, 5).unwrap();
    assert_eq!(found, None);
}

#[test]
fn random_attack_rejects_zero_count_and_oversized_count() {
    let bytes = make_encrypted_zip("a", "flag{zip_cracked}");
    let zero = zipcrack::random_attack(&bytes, "a", 1, 0).unwrap_err();
    assert!(zero.to_string().contains("count"));
    let oversized = zipcrack::random_attack(&bytes, "ab", 4, 1_000_000_001).unwrap_err();
    assert!(oversized.to_string().contains("exceeds the limit"));
}

#[test]
fn brute_attack_oversized_space_errors() {
    let bytes = make_encrypted_zip("xx", "flag{zip_cracked}");

    let charset: String = (0x20u8..0x7f).map(|b| b as char).collect();
    let result = zipcrack::brute_attack(&bytes, &charset, 1, 6, false);
    assert!(result.is_err());
}

#[test]
fn brute_attack_force_runs_over_keyspace_limit() {
    let bytes = make_encrypted_zip("a", "flag{zip_cracked}");
    let charset = "abcdefghijklmnopqrstuvwxyzABCDEF";
    let found = zipcrack::brute_attack(&bytes, charset, 1, 6, true).unwrap();
    assert_eq!(found, Some("a".to_string()));
}

#[test]
fn list_entries_reports_encrypted() {
    let bytes = make_encrypted_zip("pw", "flag{zip_cracked}");
    let entries = zipcrack::list_entries(&bytes).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "flag.txt");
    assert!(entries[0].encrypted);
}

#[test]
fn display_entry_name_escapes_control_characters() {
    assert_eq!(zipcrack::display_entry_name("flag.txt"), "flag.txt");
    assert_eq!(zipcrack::display_entry_name("a\nb"), "a\\nb");
    assert_eq!(zipcrack::display_entry_name("a\tb"), "a\\tb");
    assert_eq!(zipcrack::display_entry_name("a\rb"), "a\\rb");
    assert_eq!(zipcrack::display_entry_name("a\0b"), "aU+0000b");
    assert_eq!(
        zipcrack::display_entry_name("a\u{1b}[31mb.txt"),
        "aU+001B[31mb.txt"
    );
    assert_eq!(zipcrack::display_entry_name("a\u{7f}b"), "aU+007Fb");
    assert!(!zipcrack::display_entry_name("a\rb").contains('\r'));
    assert!(!zipcrack::display_entry_name("a\u{1b}b").contains('\u{1b}'));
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

#[test]
fn list_entries_with_limit_rejects_too_many_members() {
    let bytes = make_encrypted_zip_files("pw", &[("a.txt", "aa"), ("b.txt", "bb")]);
    assert_eq!(
        zipcrack::list_entries_with_limit(&bytes, 2).unwrap().len(),
        2
    );
    let err = zipcrack::list_entries_with_limit(&bytes, 1).err().unwrap();
    assert!(err.to_string().contains(&1.to_string()));
    assert!(zipcrack::list_entries(&bytes).is_ok());
}

#[test]
fn verify_password_streams_larger_member_without_failing() {
    // ~64 KiB is well under the 16 MiB cap; this exercises the sink path
    // (no in-memory decompressed buffer) on a bigger payload than the other tests.
    let content = "flag{zip_streamed_verify}\n".repeat(2048);
    let bytes = make_encrypted_zip("hunter2", &content);
    assert!(zipcrack::verify_password(&bytes, "hunter2"));
    assert!(!zipcrack::verify_password(&bytes, "wrongpass"));
}

#[test]
fn read_zipcrack_bytes_with_limit_rejects_oversized_file() {
    let path = scratch_file("oversize");
    fs::write(&path, vec![b'a'; 32]).unwrap();
    let err = zipcrack::read_zipcrack_bytes_with_limit(&path, 16).unwrap_err();
    let _ = fs::remove_file(&path);
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn read_zipcrack_bytes_with_limit_accepts_file_at_limit() {
    let path = scratch_file("at_limit");
    let data = b"PK\x03\x04tiny";
    fs::write(&path, data).unwrap();
    let got = zipcrack::read_zipcrack_bytes_with_limit(&path, data.len()).unwrap();
    let _ = fs::remove_file(&path);
    assert_eq!(got, data);
}

#[test]
fn dict_run_reads_zip_and_wordlist_under_limit() {
    let zip_path = scratch_file("dict_zip");
    let wl_path = scratch_file("dict_wl");
    let bytes = make_encrypted_zip("s3cr3t", "flag{zip_cracked}");
    fs::write(&zip_path, &bytes).unwrap();
    fs::write(&wl_path, "wrong\ns3cr3t\n").unwrap();
    zipcrack::run(zipcrack::ZipcrackAction::Dict {
        file: zip_path.clone(),
        wordlist: wl_path.clone(),
    })
    .unwrap();
    let _ = fs::remove_file(&zip_path);
    let _ = fs::remove_file(&wl_path);
}

#[test]
fn check_word_len_rejects_excessive() {
    let word = "A".repeat(zipcrack::MAX_WORD_LEN + 1);
    let err = zipcrack::check_word_len(&word).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn check_word_len_accepts_limit() {
    let word = "A".repeat(zipcrack::MAX_WORD_LEN);
    zipcrack::check_word_len(&word).unwrap();
}

#[test]
fn check_wordlist_entry_lens_skips_blank_and_strips_crlf() {
    zipcrack::check_wordlist_entry_lens("ok\r\n\nhello\r\n").unwrap();
}

#[test]
fn check_wordlist_entry_lens_rejects_oversized_crlf_line() {
    let word = "A".repeat(zipcrack::MAX_WORD_LEN + 1);
    let err = zipcrack::check_wordlist_entry_lens(&format!("{word}\r\n")).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn dict_run_rejects_oversized_wordlist_entry() {
    let zip_path = scratch_file("dict_oversize_zip");
    let wl_path = scratch_file("dict_oversize_wl");
    fs::write(&zip_path, make_encrypted_zip("s3cr3t", "flag{zip_cracked}")).unwrap();
    fs::write(
        &wl_path,
        format!("{}\ns3cr3t\n", "A".repeat(zipcrack::MAX_WORD_LEN + 1)),
    )
    .unwrap();
    let start = std::time::Instant::now();
    let err = zipcrack::run(zipcrack::ZipcrackAction::Dict {
        file: zip_path.clone(),
        wordlist: wl_path.clone(),
    })
    .unwrap_err()
    .to_string();
    let _ = fs::remove_file(&zip_path);
    let _ = fs::remove_file(&wl_path);
    assert!(
        err.contains(&zipcrack::MAX_WORD_LEN.to_string()) && err.contains("Denial of Service"),
        "unexpected error: {err}"
    );
    assert!(
        start.elapsed().as_millis() < 100,
        "oversized wordlist entry must be rejected before zip key derivation"
    );
}

#[test]
fn dict_run_accepts_word_at_len_cap() {
    let zip_path = scratch_file("dict_word_at_cap_zip");
    let wl_path = scratch_file("dict_word_at_cap_wl");
    fs::write(&zip_path, make_encrypted_zip("s3cr3t", "flag{zip_cracked}")).unwrap();
    fs::write(
        &wl_path,
        format!("s3cr3t\n{}\n", "A".repeat(zipcrack::MAX_WORD_LEN)),
    )
    .unwrap();
    zipcrack::run(zipcrack::ZipcrackAction::Dict {
        file: zip_path.clone(),
        wordlist: wl_path.clone(),
    })
    .unwrap();
    let _ = fs::remove_file(&zip_path);
    let _ = fs::remove_file(&wl_path);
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
fn list_entries_keeps_raw_control_characters_in_names() {
    let name = "a\r\u{1b}[31mb.txt";
    let bytes = make_encrypted_zip_files("pw", &[(name, "x")]);
    let entries = zipcrack::list_entries(&bytes).unwrap();
    assert_eq!(entries[0].name, name);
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

#[cfg(unix)]
#[test]
fn read_zipcrack_bytes_with_limit_bounds_device_without_eof() {
    let err = zipcrack::read_zipcrack_bytes_with_limit(std::path::Path::new("/dev/zero"), 64)
        .unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}
