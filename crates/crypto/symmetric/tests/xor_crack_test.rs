use hc_symmetric::xor::{
    self, XorAction, best_single_byte_key, crack_repeating_key, crib_drag, crib_drag_with_limit,
    english_score, xor_bytes,
};

fn legacy_english_score(data: &[u8]) -> f64 {
    if data.is_empty() {
        return f64::NEG_INFINITY;
    }
    let mut score = 0.0f64;
    let mut letters = 0usize;
    let mut spaces = 0usize;
    for &b in data {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' => {
                letters += 1;
                score += 1.0;
                match b.to_ascii_lowercase() {
                    b'e' | b't' | b'a' | b'o' | b'i' | b'n' => score += 0.5,
                    b's' | b'h' | b'r' | b'd' | b'l' | b'u' => score += 0.25,
                    _ => {}
                }
            }
            b' ' => {
                spaces += 1;
                score += 1.2;
            }
            b'0'..=b'9'
            | b'.'
            | b','
            | b'\''
            | b'!'
            | b'?'
            | b'-'
            | b'_'
            | b'{'
            | b'}'
            | b':'
            | b'/'
            | b'\\'
            | b'@'
            | b'#' => score += 0.3,
            0x21..=0x7e => score += 0.1,
            b'\n' | b'\r' | b'\t' => score += 0.05,
            _ => score -= 2.0,
        }
    }
    score += (letters as f64 / data.len() as f64) * 10.0;
    score += (spaces as f64 / data.len() as f64) * 8.0;
    score
}

#[test]
fn english_score_prefers_plaintext() {
    let good = english_score(b"The quick brown fox jumps over the lazy dog");
    let bad = english_score(b"\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0a");
    assert!(good > bad);
}

#[test]
fn english_score_matches_legacy_rules() {
    let pangram = b"The quick brown fox jumps over the lazy dog";
    let mixed: Vec<u8> = (0u8..=255).collect();
    for sample in [
        &b""[..],
        b"A",
        b" ",
        b"\n\t\r",
        b"ETAOIN",
        b"flag{test}",
        pangram,
        mixed.as_slice(),
    ] {
        let got = english_score(sample);
        let want = legacy_english_score(sample);
        assert_eq!(
            got, want,
            "score mismatch on {sample:?}: got {got} want {want}"
        );
    }
}

#[test]
fn best_single_byte_empty_matches_legacy() {
    let (key, score, plain) = best_single_byte_key(b"");
    assert_eq!(key, 0);
    assert!(score.is_infinite() && score.is_sign_negative());
    assert!(plain.is_empty());
}

#[test]
fn best_single_byte_recovers_key() {
    let plain = b"Cooking MC's like a pound of bacon";
    let key = 0x58u8;
    let ct: Vec<u8> = plain.iter().map(|&b| b ^ key).collect();
    let (recovered, _, out) = best_single_byte_key(&ct);
    assert_eq!(recovered, key);
    assert_eq!(out, plain);
}

#[test]
fn crack_repeating_key_recovers_ice() {
    // Classic cryptopals-style repeating key "ICE"
    let plain = b"Burning 'em, if you ain't quick and nimble\nI go crazy when I hear a cymbal";
    let key = b"ICE";
    let ct = xor_bytes(plain, key);
    let cands = crack_repeating_key(&ct, 10, 5, Some(3));
    assert!(!cands.is_empty());
    assert_eq!(cands[0].key, key);
    assert_eq!(cands[0].plaintext, plain);
}

#[test]
fn crack_auto_length_finds_key() {
    let plain = b"This is a reasonably long english sentence used for xor key recovery testing purposes today.";
    let key = b"KEY!";
    let ct = xor_bytes(plain, key);
    let cands = crack_repeating_key(&ct, 12, 5, None);
    assert!(
        cands.iter().any(|c| c.key == key || c.plaintext == plain),
        "expected key recovery, top keys: {:?}",
        cands
            .iter()
            .take(3)
            .map(|c| String::from_utf8_lossy(&c.key).into_owned())
            .collect::<Vec<_>>()
    );
}

#[test]
fn crack_run_rejects_excessive_key_length() {
    let input = hc_encoding::hex::encode_bytes(b"HELLO WORLD HELLO WORLD HELLO WORLD HELLO WORLD");
    let err = xor::run(XorAction::Crack {
        input,
        max_len: 40,
        top: 3,
        key_length: Some(xor::MAX_KEY_LENGTH + 1),
    })
    .unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn check_crack_top_rejects_oversized() {
    let start = std::time::Instant::now();
    let err = xor::check_crack_top(xor::MAX_CRACK_TOP + 1).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
    assert!(
        start.elapsed().as_millis() < 100,
        "oversized --top must be rejected before key recovery"
    );
}

#[test]
fn check_crack_top_accepts_at_limit() {
    xor::check_crack_top(xor::MAX_CRACK_TOP).unwrap();
    xor::check_crack_top(0).unwrap();
}

#[test]
fn crack_run_rejects_excessive_top() {
    let start = std::time::Instant::now();
    let err = xor::run(XorAction::Crack {
        input: hc_encoding::hex::encode_bytes(b"HELLO WORLD HELLO WORLD HELLO WORLD HELLO WORLD"),
        max_len: 40,
        top: xor::MAX_CRACK_TOP + 1,
        key_length: None,
    })
    .unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
    assert!(
        start.elapsed().as_millis() < 100,
        "oversized --top must be rejected before key recovery"
    );
}

#[test]
fn crack_run_recovers_ice() {
    let plain = b"Burning 'em, if you ain't quick and nimble\nI go crazy when I hear a cymbal";
    let ct = xor_bytes(plain, b"ICE");
    xor::run(XorAction::Crack {
        input: hc_encoding::hex::encode_bytes(&ct),
        max_len: 10,
        top: 3,
        key_length: Some(3),
    })
    .unwrap();
}

#[test]
fn crack_repeating_key_caps_excessive_max_len() {
    let plain = b"Burning 'em, if you ain't quick and nimble\nI go crazy when I hear a cymbal";
    let key = b"ICE";
    let ct = xor_bytes(plain, key);
    let cands = crack_repeating_key(&ct, usize::MAX, 5, Some(3));
    assert!(!cands.is_empty());
    assert_eq!(cands[0].key, key);
}

#[test]
fn crib_drag_finds_flag_offset() {
    let plain = b"prefix_flag{secret}_suffix";
    let key = b"AB";
    let ct = xor_bytes(plain, key);
    let hits = crib_drag(&ct, b"flag{");
    assert!(
        hits.iter().any(|h| h.offset == 7),
        "expected crib at offset 7, hits: {:?}",
        hits.iter().map(|h| h.offset).collect::<Vec<_>>()
    );
}

#[test]
fn crib_drag_with_limit_stops_after_max_hits() {
    let ct = vec![0x20u8; 16];
    let hits = crib_drag_with_limit(&ct, b" ", 3);
    assert_eq!(hits.len(), 3);
    assert_eq!(
        hits.iter().map(|h| h.offset).collect::<Vec<_>>(),
        vec![0, 1, 2]
    );
}

#[test]
fn check_crib_len_rejects_oversized() {
    let start = std::time::Instant::now();
    let err = xor::check_crib_len(&"a".repeat(xor::MAX_CRIB_LEN + 1)).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
    assert!(
        start.elapsed().as_millis() < 100,
        "oversized crib must be rejected before crib-drag"
    );
}

#[test]
fn check_crib_len_accepts_len_at_limit() {
    xor::check_crib_len(&"a".repeat(xor::MAX_CRIB_LEN)).unwrap();
}

#[test]
fn check_crib_len_accepts_empty() {
    xor::check_crib_len("").unwrap();
}

#[test]
fn check_crib_hit_limit_rejects_oversized() {
    let err = xor::check_crib_hit_limit(xor::MAX_CRIB_HITS + 1).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn check_crib_hit_limit_accepts_at_limit() {
    xor::check_crib_hit_limit(xor::MAX_CRIB_HITS).unwrap();
    xor::check_crib_hit_limit(0).unwrap();
}

#[test]
fn crib_run_rejects_oversized_crib() {
    let start = std::time::Instant::now();
    let err = xor::run(XorAction::Crib {
        input: "00".into(),
        crib: "a".repeat(xor::MAX_CRIB_LEN + 1),
        limit: 20,
    })
    .unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
    assert!(
        start.elapsed().as_millis() < 100,
        "oversized crib must be rejected before crib-drag"
    );
}

#[test]
fn crib_run_rejects_oversized_limit() {
    let err = xor::run(XorAction::Crib {
        input: hc_encoding::hex::encode_bytes(b"HELLO WORLD"),
        crib: "HE".into(),
        limit: xor::MAX_CRIB_HITS + 1,
    })
    .unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn crib_run_accepts_crib_at_length_cap() {
    let crib = "a".repeat(xor::MAX_CRIB_LEN);
    let ct = xor_bytes(crib.as_bytes(), b"K");
    xor::run(XorAction::Crib {
        input: hc_encoding::hex::encode_bytes(&ct),
        crib,
        limit: 5,
    })
    .unwrap();
}

#[test]
fn crib_run_recovers_flag_offset() {
    let plain = b"prefix_flag{secret}_suffix";
    let key = b"AB";
    let ct = xor_bytes(plain, key);
    xor::run(XorAction::Crib {
        input: hc_encoding::hex::encode_bytes(&ct),
        crib: "flag{".into(),
        limit: 20,
    })
    .unwrap();
}
