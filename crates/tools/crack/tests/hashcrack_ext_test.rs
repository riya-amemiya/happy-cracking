use hc_crack::hashcrack::{
    HashAlgo, MAX_BRUTE_LEN, MAX_RULE_CANDIDATE_LEN, MAX_RULE_LEN, MAX_RULES, apply_rule,
    builtin_rules, check_rule_len, check_rules_len, compute_hash, expand_mask, hybrid_attack,
    mask_attack, rule_attack,
};

#[test]
fn apply_rule_identity_lower_append() {
    assert_eq!(apply_rule("Password", ":"), "Password");
    assert_eq!(apply_rule("Password", "l"), "password");
    assert_eq!(apply_rule("Password", "u"), "PASSWORD");
    assert_eq!(apply_rule("password", "c"), "Password");
    assert_eq!(apply_rule("ab", "r"), "ba");
    assert_eq!(apply_rule("ab", "d"), "abab");
    assert_eq!(apply_rule("pass", "$1"), "pass1");
    assert_eq!(apply_rule("pass", "^!"), "!pass");
    assert_eq!(apply_rule("admin", "c$!"), "Admin!");
}

#[test]
fn apply_rule_toggle_duplicate_and_unicode() {
    assert_eq!(apply_rule("AbC", "t"), "aBc");
    assert_eq!(apply_rule("", "lurd"), "");
    assert_eq!(apply_rule("a猫b", "r"), "b猫a");
    assert_eq!(apply_rule("Straße", "t"), "sTRAßE");
    assert_eq!(apply_rule("ab", "dd"), "abababab");
}

#[test]
fn apply_rule_duplicate_caps_candidate_length() {
    let out = apply_rule("x", &"d".repeat(20));
    assert!(out.len() <= MAX_RULE_CANDIDATE_LEN);
    assert_eq!(out.len(), MAX_RULE_CANDIDATE_LEN);
}

#[test]
fn apply_rule_duplicate_accepts_candidate_at_cap() {
    let word = "a".repeat(MAX_RULE_CANDIDATE_LEN / 2);
    let out = apply_rule(&word, "d");
    assert_eq!(out.len(), MAX_RULE_CANDIDATE_LEN);
}

#[test]
fn apply_rule_append_and_prepend_cap_candidate_length() {
    let word = "a".repeat(MAX_RULE_CANDIDATE_LEN);
    assert_eq!(apply_rule(&word, "$b$c").len(), MAX_RULE_CANDIDATE_LEN);
    assert_eq!(apply_rule(&word, "^x^y").len(), MAX_RULE_CANDIDATE_LEN);
}

#[test]
fn rule_attack_finds_capitalized_word() {
    let plain = "Admin";
    let target = compute_hash(HashAlgo::Md5, plain);
    let words = ["admin"];
    let rules = ["c"];
    let found = rule_attack(&target, HashAlgo::Md5, &words, &rules);
    assert_eq!(found.as_deref(), Some("Admin"));
}

#[test]
fn builtin_rules_include_identity() {
    assert!(builtin_rules().contains(&":"));
}

#[test]
fn check_rules_len_rejects_above_cap() {
    let err = check_rules_len(MAX_RULES + 1).unwrap_err().to_string();
    assert!(err.contains("Denial of Service"), "unexpected error: {err}");
}

#[test]
fn check_rules_len_accepts_at_cap() {
    check_rules_len(MAX_RULES).unwrap();
    check_rules_len(0).unwrap();
}

#[test]
fn library_rule_attack_stays_unbounded() {
    let target = compute_hash(HashAlgo::Md5, "hello");
    let words = ["hello"];
    let rules = vec![":"; MAX_RULES + 1];
    let found = rule_attack(&target, HashAlgo::Md5, &words, &rules);
    assert_eq!(found.as_deref(), Some("hello"));
}

#[test]
fn check_rule_len_rejects_above_cap() {
    let err = check_rule_len(&"d".repeat(MAX_RULE_LEN + 1))
        .unwrap_err()
        .to_string();
    assert!(err.contains("Denial of Service"), "unexpected error: {err}");
}

#[test]
fn check_rule_len_accepts_at_cap() {
    check_rule_len(&":".repeat(MAX_RULE_LEN)).unwrap();
    check_rule_len("").unwrap();
}

#[test]
fn library_rule_attack_stays_unbounded_for_long_rule() {
    let target = compute_hash(HashAlgo::Md5, "hello");
    let words = ["hello"];
    let rules = [":".repeat(MAX_RULE_LEN + 1)];
    let found = rule_attack(&target, HashAlgo::Md5, &words, &rules);
    assert_eq!(found.as_deref(), Some("hello"));
}

#[test]
fn expand_mask_literals_and_classes() {
    let positions = expand_mask("a?d").unwrap();
    assert_eq!(positions.len(), 2);
    assert_eq!(positions[0], vec!['a']);
    assert_eq!(positions[1].len(), 10);
}

#[test]
fn mask_attack_recovers_short_password() {
    let plain = "ab1";
    let target = compute_hash(HashAlgo::Md5, plain);
    let found = mask_attack(&target, HashAlgo::Md5, "?l?l?d").unwrap();
    assert_eq!(found.as_deref(), Some("ab1"));
}

#[test]
fn mask_attack_literal_prefix() {
    let plain = "ab1";
    let target = compute_hash(HashAlgo::Md5, plain);
    let found = mask_attack(&target, HashAlgo::Md5, "ab?d").unwrap();
    assert_eq!(found.as_deref(), Some("ab1"));
}

#[test]
fn mask_attack_unicode_literal() {
    let plain = "café";
    let target = compute_hash(HashAlgo::Sha256, plain);
    let found = mask_attack(&target, HashAlgo::Sha256, "café").unwrap();
    assert_eq!(found.as_deref(), Some("café"));
}

#[test]
fn mask_attack_miss_returns_none() {
    let target = "0".repeat(32);
    let found = mask_attack(&target, HashAlgo::Md5, "?l?d").unwrap();
    assert!(found.is_none());
}

#[test]
fn hybrid_attack_numeric_suffix() {
    let plain = "pass12";
    let target = compute_hash(HashAlgo::Md5, plain);
    let words = ["pass", "admin"];
    let found = hybrid_attack(&target, HashAlgo::Md5, &words, 2, 2, false).unwrap();
    assert_eq!(found.as_deref(), Some("pass12"));
}

#[test]
fn hybrid_attack_zero_padded_suffix() {
    let plain = "pass007";
    let target = compute_hash(HashAlgo::Sha256, plain);
    let words = vec!["pass".to_string()];
    let found = hybrid_attack(&target, HashAlgo::Sha256, &words, 3, 3, false).unwrap();
    assert_eq!(found.as_deref(), Some("pass007"));
}

#[test]
fn hybrid_attack_numeric_prefix() {
    let plain = "12admin";
    let target = compute_hash(HashAlgo::Md5, plain);
    let words = vec!["admin".to_string()];
    let found = hybrid_attack(&target, HashAlgo::Md5, &words, 2, 2, true).unwrap();
    assert_eq!(found.as_deref(), Some("12admin"));
}

#[test]
fn hybrid_attack_bare_word_when_min_digits_zero() {
    let plain = "admin";
    let target = compute_hash(HashAlgo::Md5, plain);
    let words = vec!["admin".to_string()];
    let found = hybrid_attack(&target, HashAlgo::Md5, &words, 0, 0, false).unwrap();
    assert_eq!(found.as_deref(), Some("admin"));
}

#[test]
fn mask_rejects_unknown_class() {
    assert!(expand_mask("?z").is_err());
}

#[test]
fn mask_attack_invalid_hex_still_validates_mask() {
    let err = mask_attack("not-hex!!!", HashAlgo::Md5, "?z").unwrap_err();
    assert!(err.to_string().contains("Unknown mask class"));
}

#[test]
fn expand_mask_rejects_length_above_cap() {
    let err = expand_mask(&"a".repeat(MAX_BRUTE_LEN + 1)).unwrap_err();
    assert!(err.to_string().contains(&MAX_BRUTE_LEN.to_string()));
}

#[test]
fn expand_mask_rejects_class_tokens_above_cap() {
    let err = expand_mask(&"?d".repeat(MAX_BRUTE_LEN + 1)).unwrap_err();
    assert!(err.to_string().contains(&MAX_BRUTE_LEN.to_string()));
}

#[test]
fn expand_mask_accepts_length_at_cap() {
    let positions = expand_mask(&"a".repeat(MAX_BRUTE_LEN)).unwrap();
    assert_eq!(positions.len(), MAX_BRUTE_LEN);
}

#[test]
fn mask_attack_rejects_length_above_cap() {
    let mask = "a".repeat(MAX_BRUTE_LEN + 1);
    let err = mask_attack("5d41402abc4b2a76b9719d911017c592", HashAlgo::Md5, &mask).unwrap_err();
    assert!(err.to_string().contains(&MAX_BRUTE_LEN.to_string()));
}

#[test]
fn mask_attack_accepts_length_at_cap() {
    let plain = "a".repeat(MAX_BRUTE_LEN);
    let target = compute_hash(HashAlgo::Md5, &plain);
    let found = mask_attack(&target, HashAlgo::Md5, &plain).unwrap();
    assert_eq!(found.as_deref(), Some(plain.as_str()));
}

#[test]
fn mask_attack_invalid_hex_still_validates_length() {
    let mask = "a".repeat(MAX_BRUTE_LEN + 1);
    let err = mask_attack("not-hex!!!", HashAlgo::Md5, &mask).unwrap_err();
    assert!(err.to_string().contains(&MAX_BRUTE_LEN.to_string()));
}

#[test]
fn hybrid_attack_invalid_hex_still_validates_digit_range() {
    let words = vec!["pass".to_string()];
    let err = hybrid_attack("not-hex!!!", HashAlgo::Md5, &words, 0, 7, false).unwrap_err();
    assert!(err.to_string().contains("--max-digits must be <= 6"));
}

#[test]
fn mask_attack_finds_a_word_in_the_second_index_chunk() {
    let target = compute_hash(HashAlgo::Sha256, "5000");
    let found = mask_attack(&target, HashAlgo::Sha256, "?d?d?d?d").unwrap();
    assert_eq!(found.as_deref(), Some("5000"));
}

#[test]
fn mask_attack_finds_a_word_reached_by_a_carry_through_a_literal() {
    let target = compute_hash(HashAlgo::Md5, "1-00");
    let found = mask_attack(&target, HashAlgo::Md5, "?d-?d?d").unwrap();
    assert_eq!(found.as_deref(), Some("1-00"));
}

#[test]
fn rule_attack_finds_a_candidate_in_a_partial_last_batch() {
    let target = compute_hash(HashAlgo::Md5, "admin1");
    let words = ["admin"];
    let rules = [":", "u", "$1"];
    let found = rule_attack(&target, HashAlgo::Md5, &words, &rules);
    assert_eq!(found.as_deref(), Some("admin1"));
}

#[test]
fn rule_attack_finds_a_word_after_the_first_chunk() {
    let target = compute_hash(HashAlgo::Md4, "WORD18");
    let words: Vec<String> = (0..20).map(|n| format!("word{n}")).collect();
    let rules = [":", "u"];
    let found = rule_attack(&target, HashAlgo::Md4, &words, &rules);
    assert_eq!(found.as_deref(), Some("WORD18"));
}

#[test]
fn hybrid_attack_finds_a_prefixed_number_in_the_last_lane_of_a_full_batch() {
    let target = compute_hash(HashAlgo::Ntlm, "3pass");
    let words = vec!["pass".to_string()];
    let found = hybrid_attack(&target, HashAlgo::Ntlm, &words, 1, 1, true).unwrap();
    assert_eq!(found.as_deref(), Some("3pass"));
}

#[test]
fn hybrid_attack_finds_a_word_after_the_first_chunk() {
    let target = compute_hash(HashAlgo::Sha512, "w57");
    let words: Vec<String> = (0..6).map(|n| format!("w{n}")).collect();
    let found = hybrid_attack(&target, HashAlgo::Sha512, &words, 1, 1, false).unwrap();
    assert_eq!(found.as_deref(), Some("w57"));
}
