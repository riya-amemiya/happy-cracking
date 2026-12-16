use hc_crack::hashcrack::{
    HashAlgo, HashcrackAction, MAX_BRUTE_LEN, MAX_RULE_LEN, MAX_RULES, MAX_SALT_LEN,
    MAX_TARGET_HASH_HEX_LEN, MAX_WORD_LEN, SaltPosition, brute_force, check_word_len,
    check_wordlist_entry_lens, compute_hash, find_in_candidates, lookup_in_pairs,
    lookup_in_table_file, lookup_in_table_file_with_limit, parse_table_line,
    read_wordlist_buf_with_limit, run,
};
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

fn candidates() -> Vec<String> {
    ["apple", "banana", "hello", "secret", "password"]
        .iter()
        .map(|s| s.to_string())
        .collect()
}

#[test]
fn test_compute_hash_md5() {
    assert_eq!(
        compute_hash(HashAlgo::Md5, "hello"),
        "5d41402abc4b2a76b9719d911017c592"
    );
}

#[test]
fn test_compute_hash_ntlm() {
    assert_eq!(
        compute_hash(HashAlgo::Ntlm, "password"),
        "8846f7eaee8fb117ad06bdd830b7586c"
    );
}

#[test]
fn test_compute_hash_md4_matches_rfc1320_vectors() {
    let vectors = [
        ("", "31d6cfe0d16ae931b73c59d7e0c089c0"),
        ("a", "bde52cb31de33e46245e05fbdbd6fb24"),
        ("abc", "a448017aaf21d8525fc10ae87aa6729d"),
        ("message digest", "d9130a8164549fe818874806e1c7014b"),
        (
            "abcdefghijklmnopqrstuvwxyz",
            "d79e1c308aa5bbcdeea8ed63df412da9",
        ),
        (
            "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789",
            "043f8582f241db351ce627e153e7f0e4",
        ),
        (
            "12345678901234567890123456789012345678901234567890123456789012345678901234567890",
            "e33b4ddc9c38f2199c3e7b164fcc0536",
        ),
    ];
    for (input, expected) in vectors {
        assert_eq!(compute_hash(HashAlgo::Md4, input), expected, "{input:?}");
    }
}

#[test]
fn test_compute_hash_ntlm_is_md4_of_utf16le() {
    for length in [0, 1, 27, 28, 31, 32, 33, 64, 100] {
        let word = "flag{"
            .repeat(length)
            .chars()
            .take(length)
            .collect::<String>();
        let utf16le = word.chars().flat_map(|c| [c, '\u{0}']).collect::<String>();
        assert_eq!(
            compute_hash(HashAlgo::Ntlm, &word),
            compute_hash(HashAlgo::Md4, &utf16le),
            "{length}"
        );
    }
}

#[test]
fn test_dict_recovers_md5() {
    let target = "5d41402abc4b2a76b9719d911017c592";
    let found = find_in_candidates(
        target,
        HashAlgo::Md5,
        None,
        SaltPosition::Suffix,
        &candidates(),
    );
    assert_eq!(found, Some("hello".to_string()));
}

#[test]
fn test_dict_recovers_ntlm() {
    let target = compute_hash(HashAlgo::Ntlm, "password");
    let found = find_in_candidates(
        &target,
        HashAlgo::Ntlm,
        None,
        SaltPosition::Suffix,
        &candidates(),
    );
    assert_eq!(found, Some("password".to_string()));
}

#[test]
fn test_dict_case_insensitive_target() {
    let target = "5D41402ABC4B2A76B9719D911017C592";
    let found = find_in_candidates(
        target,
        HashAlgo::Md5,
        None,
        SaltPosition::Suffix,
        &candidates(),
    );
    assert_eq!(found, Some("hello".to_string()));
}

#[test]
fn test_dict_with_salt_prefix() {
    let target = compute_hash(HashAlgo::Sha256, "s4ltyhello");
    let found = find_in_candidates(
        &target,
        HashAlgo::Sha256,
        Some("s4lty"),
        SaltPosition::Prefix,
        &candidates(),
    );
    assert_eq!(found, Some("hello".to_string()));
}

#[test]
fn test_dict_accepts_str_slices() {
    let target = "5d41402abc4b2a76b9719d911017c592";
    let pool = ["apple", "hello", "secret"];
    let found = find_in_candidates(target, HashAlgo::Md5, None, SaltPosition::Suffix, &pool);
    assert_eq!(found, Some("hello".to_string()));
}

#[test]
fn test_dict_not_found_returns_none() {
    let target = compute_hash(HashAlgo::Sha256, "not-in-the-list");
    let found = find_in_candidates(
        &target,
        HashAlgo::Sha256,
        None,
        SaltPosition::Suffix,
        &candidates(),
    );
    assert_eq!(found, None);
}

#[test]
fn test_dict_invalid_hex_target_returns_none() {
    // Byte-compare path hex-decodes the target once; garbage hex cannot match.
    let found = find_in_candidates(
        "not-a-hex-digest!!!!",
        HashAlgo::Md5,
        None,
        SaltPosition::Suffix,
        &candidates(),
    );
    assert_eq!(found, None);
}

#[test]
fn test_ctf_flag_sha256() {
    let flag = "flag{cr4ck3d}";
    let target = compute_hash(HashAlgo::Sha256, flag);
    let pool = vec![
        "wrong".to_string(),
        "flag{cr4ck3d}".to_string(),
        "another".to_string(),
    ];
    let found = find_in_candidates(&target, HashAlgo::Sha256, None, SaltPosition::Suffix, &pool);
    assert_eq!(found, Some(flag.to_string()));
}

#[test]
fn test_brute_force_recovers_short_word() {
    let target = compute_hash(HashAlgo::Md5, "cat");
    let found = brute_force(
        &target,
        HashAlgo::Md5,
        "abcdefghijklmnopqrstuvwxyz",
        1,
        3,
        None,
        SaltPosition::Suffix,
    )
    .unwrap();
    assert_eq!(found, Some("cat".to_string()));
}

#[test]
fn test_brute_force_with_salt() {
    let target = compute_hash(HashAlgo::Sha1, "abXX");
    let found = brute_force(
        &target,
        HashAlgo::Sha1,
        "ab",
        2,
        2,
        Some("XX"),
        SaltPosition::Suffix,
    )
    .unwrap();
    assert_eq!(found, Some("ab".to_string()));
}

#[test]
fn test_brute_force_rejects_salt_above_cap() {
    let err = brute_force(
        "5d41402abc4b2a76b9719d911017c592",
        HashAlgo::Md5,
        "a",
        1,
        1,
        Some(&"x".repeat(MAX_SALT_LEN + 1)),
        SaltPosition::Suffix,
    )
    .unwrap_err();
    assert!(err.to_string().contains(&MAX_SALT_LEN.to_string()));
}

#[test]
fn test_brute_force_accepts_salt_at_cap() {
    let salt = "x".repeat(MAX_SALT_LEN);
    let target = compute_hash(HashAlgo::Md5, &format!("a{salt}"));
    let found = brute_force(
        &target,
        HashAlgo::Md5,
        "a",
        1,
        1,
        Some(&salt),
        SaltPosition::Suffix,
    )
    .unwrap();
    assert_eq!(found, Some("a".to_string()));
}

#[test]
fn test_brute_force_not_found() {
    let target = compute_hash(HashAlgo::Md5, "zzzzz");
    let found = brute_force(
        &target,
        HashAlgo::Md5,
        "ab",
        1,
        2,
        None,
        SaltPosition::Suffix,
    )
    .unwrap();
    assert_eq!(found, None);
}

#[test]
fn test_brute_force_first_and_last_index() {
    // Stack path must emit MSD-first like the old Vec<char> collect (index 0 = "aaa").
    let target = compute_hash(HashAlgo::Md5, "aaa");
    let found = brute_force(
        &target,
        HashAlgo::Md5,
        "abc",
        3,
        3,
        None,
        SaltPosition::Suffix,
    )
    .unwrap();
    assert_eq!(found, Some("aaa".to_string()));

    let target = compute_hash(HashAlgo::Md5, "ccc");
    let found = brute_force(
        &target,
        HashAlgo::Md5,
        "abc",
        3,
        3,
        None,
        SaltPosition::Suffix,
    )
    .unwrap();
    assert_eq!(found, Some("ccc".to_string()));
}

#[test]
fn test_brute_force_unicode_charset() {
    // Non-ASCII charset skips the stack buffer and still enumerates correctly.
    let target = compute_hash(HashAlgo::Sha256, "βα");
    let found = brute_force(
        &target,
        HashAlgo::Sha256,
        "αβ",
        2,
        2,
        None,
        SaltPosition::Suffix,
    )
    .unwrap();
    assert_eq!(found, Some("βα".to_string()));
}

#[test]
fn test_brute_force_oversized_space_errors() {
    let charset =
        "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!@#$%^&*()-_=+[]{};:,.<>?";
    let result = brute_force(
        "0000000000000000000000000000000000000000",
        HashAlgo::Sha1,
        charset,
        1,
        6,
        None,
        SaltPosition::Suffix,
    );
    assert!(result.is_err());
}

#[test]
fn test_brute_force_rejects_max_len_above_cap() {
    let err = brute_force(
        "5d41402abc4b2a76b9719d911017c592",
        HashAlgo::Md5,
        "a",
        1,
        MAX_BRUTE_LEN + 1,
        None,
        SaltPosition::Suffix,
    )
    .unwrap_err();
    assert!(err.to_string().contains(&MAX_BRUTE_LEN.to_string()));
}

#[test]
fn test_brute_force_accepts_max_len_at_cap() {
    let target = compute_hash(HashAlgo::Md5, "a");
    let found = brute_force(
        &target,
        HashAlgo::Md5,
        "a",
        1,
        MAX_BRUTE_LEN,
        None,
        SaltPosition::Suffix,
    )
    .unwrap();
    assert_eq!(found, Some("a".to_string()));
}

#[cfg(target_pointer_width = "64")]
#[test]
fn test_brute_force_rejects_len_beyond_u32() {
    let len = 1usize << 32;
    let err = brute_force(
        "5d41402abc4b2a76b9719d911017c592",
        HashAlgo::Md5,
        "ab",
        len,
        len,
        None,
        SaltPosition::Suffix,
    )
    .unwrap_err();
    assert!(err.to_string().contains(&MAX_BRUTE_LEN.to_string()));
}

#[test]
fn test_brute_force_deduplicates_charset() {
    let target = compute_hash(HashAlgo::Md5, "a");
    let found = brute_force(
        &target,
        HashAlgo::Md5,
        &"a".repeat(80),
        1,
        5,
        None,
        SaltPosition::Suffix,
    )
    .unwrap();
    assert_eq!(found, Some("a".to_string()));
}

#[test]
fn test_brute_force_rejects_charset_line_break() {
    let err = brute_force(
        "5d41402abc4b2a76b9719d911017c592",
        HashAlgo::Md5,
        "a\n",
        1,
        1,
        None,
        SaltPosition::Suffix,
    )
    .unwrap_err();
    assert!(err.to_string().contains("line break"));
}

#[test]
fn test_brute_force_empty_charset_errors() {
    let result = brute_force(
        "5d41402abc4b2a76b9719d911017c592",
        HashAlgo::Md5,
        "",
        1,
        2,
        None,
        SaltPosition::Suffix,
    );
    assert!(result.is_err());
}

#[test]
fn test_brute_force_invalid_hex_still_validates_charset() {
    let result = brute_force(
        "not-hex!!!",
        HashAlgo::Md5,
        "",
        1,
        3,
        None,
        SaltPosition::Suffix,
    );
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("must not be empty")
    );
}

#[test]
fn test_brute_force_invalid_hex_still_validates_search_space() {
    let charset =
        "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!@#$%^&*()-_=+[]{};:,.<>?";
    let result = brute_force(
        "not-hex!!!",
        HashAlgo::Sha1,
        charset,
        1,
        6,
        None,
        SaltPosition::Suffix,
    );
    assert!(result.is_err());
}

#[test]
fn test_lookup_in_pairs_found() {
    let pairs = vec![
        ("5d41402abc4b2a76b9719d911017c592", "hello"),
        ("e10adc3949ba59abbe56e057f20f883e", "123456"),
    ];
    let found = lookup_in_pairs("5d41402abc4b2a76b9719d911017c592", pairs);
    assert_eq!(found, Some("hello".to_string()));
}

#[test]
fn test_lookup_in_pairs_case_insensitive() {
    let pairs = vec![("5D41402ABC4B2A76B9719D911017C592", "hello")];
    let found = lookup_in_pairs("5d41402abc4b2a76b9719d911017c592", pairs);
    assert_eq!(found, Some("hello".to_string()));
}

#[test]
fn test_lookup_in_pairs_not_found() {
    let pairs = vec![("aaaa", "x"), ("bbbb", "y")];
    let found = lookup_in_pairs("cccc", pairs);
    assert_eq!(found, None);
}

#[test]
fn test_parse_table_line_colon_and_whitespace() {
    assert_eq!(
        parse_table_line("5d41402abc4b2a76b9719d911017c592:hello"),
        Some((
            "5d41402abc4b2a76b9719d911017c592".to_string(),
            "hello".to_string()
        ))
    );
    assert_eq!(
        parse_table_line("5d41402abc4b2a76b9719d911017c592   hello"),
        Some((
            "5d41402abc4b2a76b9719d911017c592".to_string(),
            "hello".to_string()
        ))
    );
    assert_eq!(parse_table_line("   "), None);
}

#[test]
fn test_lookup_table_file_roundtrip() {
    use std::io::Write;
    let mut path = std::env::temp_dir();
    path.push(format!("hashcrack_table_{}.txt", std::process::id()));
    {
        let mut file = std::fs::File::create(&path).unwrap();
        writeln!(file, "aaaa:nope").unwrap();
        writeln!(file, "5d41402abc4b2a76b9719d911017c592 hello").unwrap();
    }
    let target = "5d41402abc4b2a76b9719d911017c592";
    let found = lookup_in_table_file(target, &path).unwrap();
    let miss = lookup_in_table_file("ffffffffffffffffffffffffffffffff", &path).unwrap();
    let mixed_case = lookup_in_table_file("5D41402ABC4B2A76B9719D911017C592", &path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(found, Some("hello".to_string()));
    assert_eq!(miss, None);
    assert_eq!(mixed_case, Some("hello".to_string()));
}

#[test]
fn lookup_in_table_file_with_limit_rejects_oversized_file() {
    let path = scratch_wordlist("table_oversize");
    fs::write(&path, vec![b'a'; 32]).unwrap();
    let err = lookup_in_table_file_with_limit("deadbeef", &path, 16).unwrap_err();
    let _ = fs::remove_file(&path);
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn lookup_in_table_file_with_limit_accepts_file_at_limit() {
    let path = scratch_wordlist("table_at_limit");
    let data = "5d41402abc4b2a76b9719d911017c592 hello";
    fs::write(&path, data).unwrap();
    let found =
        lookup_in_table_file_with_limit("5d41402abc4b2a76b9719d911017c592", &path, data.len())
            .unwrap();
    let _ = fs::remove_file(&path);
    assert_eq!(found, Some("hello".to_string()));
}

#[cfg(unix)]
#[test]
fn lookup_in_table_file_with_limit_bounds_device_without_eof() {
    let err = lookup_in_table_file_with_limit("deadbeef", std::path::Path::new("/dev/zero"), 64)
        .unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn lookup_in_table_file_rejects_oversized_line() {
    let path = scratch_wordlist("table_long_line");
    fs::write(
        &path,
        format!("deadbeef:{}\nhello\n", "A".repeat(MAX_WORD_LEN + 1)),
    )
    .unwrap();
    let start = std::time::Instant::now();
    let err = lookup_in_table_file("deadbeef", &path)
        .unwrap_err()
        .to_string();
    let _ = fs::remove_file(&path);
    assert!(
        err.contains(&MAX_WORD_LEN.to_string()) && err.contains("Denial of Service"),
        "unexpected error: {err}"
    );
    assert!(
        start.elapsed().as_millis() < 100,
        "oversized table line must be rejected before scanning the rest of the file"
    );
}

#[test]
fn lookup_in_table_file_accepts_line_at_len_cap() {
    let path = scratch_wordlist("table_line_at_cap");
    let hash = "5d41402abc4b2a76b9719d911017c592";
    let plain = "A".repeat(MAX_WORD_LEN - hash.len() - 1);
    fs::write(&path, format!("{hash}:{plain}\nhello\n")).unwrap();
    let found = lookup_in_table_file(hash, &path).unwrap();
    let _ = fs::remove_file(&path);
    assert_eq!(found, Some(plain));
}

#[test]
fn read_wordlist_buf_with_limit_rejects_oversized_file() {
    let path = scratch_wordlist("oversize");
    fs::write(&path, vec![b'a'; 32]).unwrap();
    let err = read_wordlist_buf_with_limit(&path, 16).unwrap_err();
    let _ = fs::remove_file(&path);
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn read_wordlist_buf_with_limit_accepts_file_at_limit() {
    let path = scratch_wordlist("at_limit");
    fs::write(&path, "hello\nsecret\n").unwrap();
    let got = read_wordlist_buf_with_limit(&path, 13).unwrap();
    let _ = fs::remove_file(&path);
    assert_eq!(got, "hello\nsecret\n");
}

#[cfg(unix)]
#[test]
fn read_wordlist_buf_with_limit_bounds_device_without_eof() {
    let err = read_wordlist_buf_with_limit(std::path::Path::new("/dev/zero"), 64).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn check_word_len_rejects_excessive() {
    let word = "A".repeat(MAX_WORD_LEN + 1);
    let err = check_word_len(&word).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn check_word_len_accepts_limit() {
    let word = "A".repeat(MAX_WORD_LEN);
    check_word_len(&word).unwrap();
}

#[test]
fn check_wordlist_entry_lens_skips_blank_and_strips_crlf() {
    check_wordlist_entry_lens("ok\r\n\nhello\r\n").unwrap();
}

#[test]
fn check_wordlist_entry_lens_rejects_oversized_crlf_line() {
    let word = "A".repeat(MAX_WORD_LEN + 1);
    let err = check_wordlist_entry_lens(&format!("{word}\r\n")).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn dict_run_rejects_oversized_wordlist_entry() {
    let path = scratch_wordlist("oversize_word");
    fs::write(&path, format!("{}\nhello\n", "A".repeat(MAX_WORD_LEN + 1))).unwrap();
    let start = std::time::Instant::now();
    let err = run(HashcrackAction::Dict {
        hash: "5d41402abc4b2a76b9719d911017c592".into(),
        wordlist: path.clone(),
        algo: Some(HashAlgo::Md5),
        salt: None,
        salt_position: SaltPosition::Suffix,
    })
    .unwrap_err()
    .to_string();
    let _ = fs::remove_file(&path);
    assert!(
        err.contains(&MAX_WORD_LEN.to_string()) && err.contains("Denial of Service"),
        "unexpected error: {err}"
    );
    assert!(
        start.elapsed().as_millis() < 100,
        "oversized wordlist entry must be rejected before hashing"
    );
}

#[test]
fn dict_run_accepts_word_at_len_cap() {
    let path = scratch_wordlist("word_at_cap");
    fs::write(&path, format!("{}\nhello\n", "A".repeat(MAX_WORD_LEN))).unwrap();
    run(HashcrackAction::Dict {
        hash: "5d41402abc4b2a76b9719d911017c592".into(),
        wordlist: path.clone(),
        algo: Some(HashAlgo::Md5),
        salt: None,
        salt_position: SaltPosition::Suffix,
    })
    .unwrap();
    let _ = fs::remove_file(&path);
}

#[test]
fn rule_run_rejects_oversized_wordlist_entry() {
    let words = scratch_wordlist("rule_oversize_words");
    let rules = scratch_wordlist("rule_oversize_rules");
    fs::write(&words, format!("{}\nhello\n", "A".repeat(MAX_WORD_LEN + 1))).unwrap();
    fs::write(&rules, ":\n").unwrap();
    let err = run(HashcrackAction::Rule {
        hash: "5d41402abc4b2a76b9719d911017c592".into(),
        wordlist: words.clone(),
        rules: Some(rules.clone()),
        algo: Some(HashAlgo::Md5),
    })
    .unwrap_err()
    .to_string();
    let _ = fs::remove_file(&words);
    let _ = fs::remove_file(&rules);
    assert!(
        err.contains(&MAX_WORD_LEN.to_string()) && err.contains("Denial of Service"),
        "unexpected error: {err}"
    );
}

#[test]
fn hybrid_run_rejects_oversized_wordlist_entry() {
    let path = scratch_wordlist("hybrid_oversize_word");
    fs::write(&path, format!("{}\nhello\n", "A".repeat(MAX_WORD_LEN + 1))).unwrap();
    let err = run(HashcrackAction::Hybrid {
        hash: "5d41402abc4b2a76b9719d911017c592".into(),
        wordlist: path.clone(),
        algo: Some(HashAlgo::Md5),
        min_digits: 0,
        max_digits: 1,
        also_prefix: false,
    })
    .unwrap_err()
    .to_string();
    let _ = fs::remove_file(&path);
    assert!(
        err.contains(&MAX_WORD_LEN.to_string()) && err.contains("Denial of Service"),
        "unexpected error: {err}"
    );
}

#[test]
fn find_in_candidates_rejects_oversized_target_hash_hex() {
    let start = std::time::Instant::now();
    let too_long = "a".repeat(MAX_TARGET_HASH_HEX_LEN + 1);
    let found = find_in_candidates(
        &too_long,
        HashAlgo::Md5,
        None,
        SaltPosition::Suffix,
        &candidates(),
    );
    assert_eq!(found, None);
    assert!(
        start.elapsed().as_millis() < 100,
        "oversized target hash must be rejected before hex decode"
    );
}

#[test]
fn find_in_candidates_accepts_sha512_target_at_hex_cap() {
    let target = compute_hash(HashAlgo::Sha512, "hello");
    assert_eq!(target.len(), MAX_TARGET_HASH_HEX_LEN);
    let found = find_in_candidates(
        &format!("  {target}  "),
        HashAlgo::Sha512,
        None,
        SaltPosition::Suffix,
        &candidates(),
    );
    assert_eq!(found, Some("hello".to_string()));
}

#[test]
fn run_rejects_oversized_target_hash_hex() {
    let start = std::time::Instant::now();
    let err = run(HashcrackAction::Brute {
        hash: "a".repeat(MAX_TARGET_HASH_HEX_LEN + 1),
        algo: HashAlgo::Md5,
        charset: "a".to_string(),
        preset: None,
        min_len: 1,
        max_len: 1,
        salt: None,
        salt_position: SaltPosition::Suffix,
    })
    .unwrap_err()
    .to_string();
    assert!(
        err.contains(&MAX_TARGET_HASH_HEX_LEN.to_string()),
        "unexpected error: {err}"
    );
    assert!(
        start.elapsed().as_millis() < 100,
        "oversized target hash must be rejected before brute-force setup"
    );
}

#[test]
fn run_rule_recovers_with_identity_rule() {
    let words = scratch_wordlist("rule_words");
    let rules = scratch_wordlist("rule_ok");
    fs::write(&words, "hello\n").unwrap();
    fs::write(&rules, ":\n").unwrap();
    run(HashcrackAction::Rule {
        hash: "5d41402abc4b2a76b9719d911017c592".into(),
        wordlist: words.clone(),
        rules: Some(rules.clone()),
        algo: Some(HashAlgo::Md5),
    })
    .unwrap();
    let _ = fs::remove_file(&words);
    let _ = fs::remove_file(&rules);
}

#[test]
fn run_rule_rejects_too_many_rules_before_wordlist() {
    let path = scratch_wordlist("too_many_rules");
    let mut data = String::with_capacity((MAX_RULES + 1) * 2);
    for _ in 0..=MAX_RULES {
        data.push_str(":\n");
    }
    fs::write(&path, data).unwrap();
    let start = std::time::Instant::now();
    let err = run(HashcrackAction::Rule {
        hash: "5d41402abc4b2a76b9719d911017c592".into(),
        wordlist: PathBuf::from("/no/such/wordlist"),
        rules: Some(path.clone()),
        algo: Some(HashAlgo::Md5),
    })
    .unwrap_err()
    .to_string();
    let _ = fs::remove_file(&path);
    assert!(
        err.contains(&MAX_RULES.to_string()),
        "unexpected error: {err}"
    );
    assert!(
        start.elapsed().as_millis() < 2_000,
        "oversized rules count must be rejected before the wordlist is opened"
    );
}

#[test]
fn run_rule_rejects_oversized_rule_before_wordlist() {
    let path = scratch_wordlist("long_rule");
    let rule = "d".repeat(MAX_RULE_LEN + 1);
    fs::write(&path, format!("{rule}\n")).unwrap();
    let start = std::time::Instant::now();
    let err = run(HashcrackAction::Rule {
        hash: "5d41402abc4b2a76b9719d911017c592".into(),
        wordlist: PathBuf::from("/no/such/wordlist"),
        rules: Some(path.clone()),
        algo: Some(HashAlgo::Md5),
    })
    .unwrap_err()
    .to_string();
    let _ = fs::remove_file(&path);
    assert!(
        err.contains(&MAX_RULE_LEN.to_string()) && err.contains("Denial of Service"),
        "unexpected error: {err}"
    );
    assert!(
        start.elapsed().as_millis() < 2_000,
        "oversized rule must be rejected before the wordlist is opened"
    );
}

#[test]
fn run_rule_accepts_rule_at_len_cap() {
    let words = scratch_wordlist("rule_len_ok_words");
    let rules = scratch_wordlist("rule_len_ok");
    fs::write(&words, "hello\n").unwrap();
    fs::write(&rules, format!("{}\n", ":".repeat(MAX_RULE_LEN))).unwrap();
    run(HashcrackAction::Rule {
        hash: "5d41402abc4b2a76b9719d911017c592".into(),
        wordlist: words.clone(),
        rules: Some(rules.clone()),
        algo: Some(HashAlgo::Md5),
    })
    .unwrap();
    let _ = fs::remove_file(&words);
    let _ = fs::remove_file(&rules);
}

#[cfg(unix)]
#[test]
fn run_rule_rejects_oversized_rules_file_before_wordlist() {
    let start = std::time::Instant::now();
    let err = run(HashcrackAction::Rule {
        hash: "5d41402abc4b2a76b9719d911017c592".into(),
        wordlist: PathBuf::from("/no/such/wordlist"),
        rules: Some(PathBuf::from("/dev/zero")),
        algo: Some(HashAlgo::Md5),
    })
    .unwrap_err()
    .to_string();
    assert!(
        err.contains("Rules file") && err.contains("Denial of Service"),
        "unexpected error: {err}"
    );
    assert!(
        start.elapsed().as_millis() < 2_000,
        "oversized rules file must be rejected before the wordlist is opened"
    );
}

fn numbered_words(count: usize) -> Vec<String> {
    (0..count).map(|n| format!("word{n}")).collect()
}

#[test]
fn find_in_candidates_finds_the_last_word_of_a_full_batch() {
    let target = compute_hash(HashAlgo::Md5, "word7");
    let found = find_in_candidates(
        &target,
        HashAlgo::Md5,
        None,
        SaltPosition::Suffix,
        &numbered_words(8),
    );
    assert_eq!(found.as_deref(), Some("word7"));
}

#[test]
fn find_in_candidates_finds_a_word_in_a_partial_last_batch() {
    let target = compute_hash(HashAlgo::Md4, "word10");
    let found = find_in_candidates(
        &target,
        HashAlgo::Md4,
        None,
        SaltPosition::Suffix,
        &numbered_words(11),
    );
    assert_eq!(found.as_deref(), Some("word10"));
}

#[test]
fn find_in_candidates_finds_a_word_after_the_first_chunk() {
    let target = compute_hash(HashAlgo::Sha1, "word1030");
    let found = find_in_candidates(
        &target,
        HashAlgo::Sha1,
        None,
        SaltPosition::Suffix,
        &numbered_words(1500),
    );
    assert_eq!(found.as_deref(), Some("word1030"));
}

#[test]
fn find_in_candidates_finds_a_short_word_beside_a_word_of_two_blocks() {
    let mut words = numbered_words(7);
    words.insert(3, "x".repeat(100));
    let target = compute_hash(HashAlgo::Md5, "word5");
    let found = find_in_candidates(&target, HashAlgo::Md5, None, SaltPosition::Suffix, &words);
    assert_eq!(found.as_deref(), Some("word5"));
}

#[test]
fn find_in_candidates_finds_a_word_of_two_blocks_beside_short_words() {
    let mut words = numbered_words(7);
    words.insert(3, "x".repeat(100));
    let target = compute_hash(HashAlgo::Md4, &"x".repeat(100));
    let found = find_in_candidates(&target, HashAlgo::Md4, None, SaltPosition::Suffix, &words);
    assert_eq!(found, Some("x".repeat(100)));
}

#[test]
fn find_in_candidates_finds_ntlm_of_a_non_ascii_word_in_a_partial_batch() {
    let word = "p\u{e4}ss\u{1f600}";
    let mut words = numbered_words(4);
    words.push(word.to_string());
    let target = compute_hash(HashAlgo::Ntlm, word);
    let found = find_in_candidates(&target, HashAlgo::Ntlm, None, SaltPosition::Suffix, &words);
    assert_eq!(found.as_deref(), Some(word));
}

#[test]
fn find_in_candidates_finds_a_suffix_salted_word_in_the_last_lane() {
    let target = compute_hash(HashAlgo::Md5, "word7pepper");
    let found = find_in_candidates(
        &target,
        HashAlgo::Md5,
        Some("pepper"),
        SaltPosition::Suffix,
        &numbered_words(8),
    );
    assert_eq!(found.as_deref(), Some("word7"));
}

#[test]
fn find_in_candidates_finds_a_prefix_salted_word_in_the_last_lane() {
    let target = compute_hash(HashAlgo::Md4, "pepperword7");
    let found = find_in_candidates(
        &target,
        HashAlgo::Md4,
        Some("pepper"),
        SaltPosition::Prefix,
        &numbered_words(8),
    );
    assert_eq!(found.as_deref(), Some("word7"));
}

#[test]
fn find_in_candidates_finds_a_suffix_salted_sha512_word() {
    let target = compute_hash(HashAlgo::Sha512, "word7pepper");
    let found = find_in_candidates(
        &target,
        HashAlgo::Sha512,
        Some("pepper"),
        SaltPosition::Suffix,
        &numbered_words(8),
    );
    assert_eq!(found.as_deref(), Some("word7"));
}

#[test]
fn brute_force_finds_a_word_of_mixed_byte_widths() {
    let target = compute_hash(HashAlgo::Md5, "\u{3b2}a\u{3b2}");
    let found = brute_force(
        &target,
        HashAlgo::Md5,
        "a\u{3b2}",
        3,
        3,
        None,
        SaltPosition::Suffix,
    )
    .unwrap();
    assert_eq!(found.as_deref(), Some("\u{3b2}a\u{3b2}"));
}

#[test]
fn brute_force_finds_a_word_reached_by_a_carry_through_every_position() {
    let target = compute_hash(HashAlgo::Md5, "1000");
    let found = brute_force(
        &target,
        HashAlgo::Md5,
        "0123456789",
        4,
        4,
        None,
        SaltPosition::Suffix,
    )
    .unwrap();
    assert_eq!(found.as_deref(), Some("1000"));
}

#[test]
fn brute_force_finds_the_first_word_of_the_second_index_chunk() {
    let target = compute_hash(HashAlgo::Sha256, "4096");
    let found = brute_force(
        &target,
        HashAlgo::Sha256,
        "0123456789",
        4,
        4,
        None,
        SaltPosition::Suffix,
    )
    .unwrap();
    assert_eq!(found.as_deref(), Some("4096"));
}

#[test]
fn brute_force_finds_the_last_word_of_a_partial_last_index_chunk() {
    let target = compute_hash(HashAlgo::Md5, "9999");
    let found = brute_force(
        &target,
        HashAlgo::Md5,
        "0123456789",
        4,
        4,
        None,
        SaltPosition::Suffix,
    )
    .unwrap();
    assert_eq!(found.as_deref(), Some("9999"));
}

#[test]
fn brute_force_finds_a_prefix_salted_word() {
    let target = compute_hash(HashAlgo::Sha1, "XXba");
    let found = brute_force(
        &target,
        HashAlgo::Sha1,
        "ab",
        2,
        2,
        Some("XX"),
        SaltPosition::Prefix,
    )
    .unwrap();
    assert_eq!(found.as_deref(), Some("ba"));
}
