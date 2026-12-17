use hc_hash::jwt::{
    MAX_JWT_LEN, crack_hmac_secret, crack_hmac_secret_list, decode, forge_alg_confusion,
    forge_none, read_jwt_bytes_with_limit, verify_hs,
};
use std::fs;
use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

fn scratch_file(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("jwt_{tag}_{}_{nanos}", std::process::id()))
}

// HS256 token for header/payload from the classic jwt.io example, signed with secret "secret"
// (the historical jwt.io signature bytes do not match HMAC-SHA256("secret"); this one does)
const TEST_TOKEN: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.XbPfbIHMI6arZ3Y922BhjWgQzWXcXNrz0ogtVhfEd2o";

#[test]
fn verify_hs_accepts_correct_secret() {
    assert!(verify_hs(TEST_TOKEN, b"secret").unwrap());
    assert!(!verify_hs(TEST_TOKEN, b"wrong").unwrap());
}

#[test]
fn crack_finds_secret_in_list() {
    let found =
        crack_hmac_secret_list(TEST_TOKEN, &["password", "admin", "secret", "test"]).unwrap();
    assert_eq!(found.as_deref(), Some("secret"));
}

#[test]
fn crack_misses_absent_secret() {
    let found = crack_hmac_secret_list(TEST_TOKEN, &["nope", "nada"]).unwrap();
    assert!(found.is_none());
}

#[test]
fn crack_finds_secret_after_the_first_chunk_of_the_list() {
    let mut secrets = vec!["wrong"; 1500];
    secrets[1100] = "secret";
    let found = crack_hmac_secret_list(TEST_TOKEN, &secrets).unwrap();
    assert_eq!(found.as_deref(), Some("secret"));
}

#[test]
fn crack_skips_empty_secrets_and_strips_carriage_returns() {
    let found = crack_hmac_secret_list(TEST_TOKEN, &["", "\r", "nope\r", "secret\r"]).unwrap();
    assert_eq!(found.as_deref(), Some("secret"));
}

#[test]
fn crack_finds_hs256_secret_longer_than_the_block() {
    let key = "k".repeat(100);
    let token = forge_alg_confusion(TEST_TOKEN, key.as_bytes(), "HS256").unwrap();
    let shorter = "k".repeat(64);
    let found = crack_hmac_secret_list(&token, &[shorter.as_str(), key.as_str()]).unwrap();
    assert_eq!(found.as_deref(), Some(key.as_str()));
}

#[test]
fn crack_finds_hs384_secret() {
    let token = forge_alg_confusion(TEST_TOKEN, b"hs384-secret", "HS384").unwrap();
    let found = crack_hmac_secret_list(&token, &["secret", "hs384-secret"]).unwrap();
    assert_eq!(found.as_deref(), Some("hs384-secret"));
}

#[test]
fn crack_finds_hs512_secret_longer_than_the_block() {
    let key = "q".repeat(200);
    let token = forge_alg_confusion(TEST_TOKEN, key.as_bytes(), "HS512").unwrap();
    let shorter = "q".repeat(128);
    let found = crack_hmac_secret_list(&token, &[shorter.as_str(), key.as_str()]).unwrap();
    assert_eq!(found.as_deref(), Some(key.as_str()));
}

#[test]
fn crack_misses_hs512_secret_of_exactly_one_block() {
    let key = "q".repeat(200);
    let token = forge_alg_confusion(TEST_TOKEN, key.as_bytes(), "HS512").unwrap();
    let block = "q".repeat(128);
    let found = crack_hmac_secret_list(&token, &[block.as_str()]).unwrap();
    assert!(found.is_none());
}

#[test]
fn forge_none_produces_decodable_token() {
    let forged = forge_none(r#"{"sub":"admin","role":"root"}"#).unwrap();
    assert!(forged.ends_with('.'));
    let parts = decode(&forged).unwrap();
    assert!(parts.header.to_ascii_lowercase().contains("none"));
    assert!(parts.payload.contains("admin"));
    assert!(parts.signature_hex.is_empty() || parts.signature_hex == "");
}

#[test]
fn forge_none_rejects_oversized_payload() {
    let start = Instant::now();
    let payload = "x".repeat(MAX_JWT_LEN + 1);
    let err = forge_none(&payload)
        .err()
        .expect("oversized payload should fail")
        .to_string();
    assert!(
        err.contains("maximum length"),
        "expected length rejection, got: {err}"
    );
    assert!(
        start.elapsed().as_millis() < 100,
        "oversized payload must be rejected before JSON parse"
    );
}

#[test]
fn forge_none_accepts_payload_at_size_limit() {
    let pad = MAX_JWT_LEN - 8;
    let payload = format!(r#"{{"a":"{}"}}"#, "x".repeat(pad));
    assert_eq!(payload.len(), MAX_JWT_LEN);
    let forged = forge_none(&payload).unwrap();
    assert!(forged.ends_with('.'));
}

#[test]
fn forge_alg_confusion_hs256() {
    let forged = forge_alg_confusion(TEST_TOKEN, b"public-key-material", "HS256").unwrap();
    assert!(verify_hs(&forged, b"public-key-material").unwrap());
    let parts = decode(&forged).unwrap();
    assert!(parts.header.contains("HS256"));
    assert!(parts.payload.contains("John Doe"));
}

#[test]
fn forge_alg_confusion_writes_the_header_with_the_new_algorithm() {
    let forged = forge_alg_confusion(TEST_TOKEN, b"public-key-material", "hs384").unwrap();
    assert_eq!(
        decode(&forged).unwrap().header,
        r#"{"alg":"HS384","typ":"JWT"}"#
    );
}

#[test]
fn forge_alg_confusion_gives_a_null_header_the_algorithm() {
    let forged = forge_alg_confusion("bnVsbA.e30.", b"public-key-material", "HS256").unwrap();
    assert_eq!(decode(&forged).unwrap().header, r#"{"alg":"HS256"}"#);
}

#[test]
fn forge_alg_confusion_refuses_a_header_that_is_not_an_object() {
    let err = forge_alg_confusion("WzFd.e30.", b"public-key-material", "HS256").unwrap_err();
    assert!(err.to_string().contains("JWT header is not a JSON object"));
}

#[test]
fn forge_alg_confusion_refuses_a_header_that_is_not_json() {
    let err = forge_alg_confusion("e2FsZw.e30.", b"public-key-material", "HS256").unwrap_err();
    assert!(err.to_string().contains("Invalid header JSON"));
}

#[test]
fn read_jwt_bytes_with_limit_rejects_oversized_file() {
    let path = scratch_file("oversize");
    fs::write(&path, vec![b'a'; 32]).unwrap();
    let err = read_jwt_bytes_with_limit(&path, 16).unwrap_err();
    let _ = fs::remove_file(&path);
    assert!(err.to_string().contains("Denial of Service"));
}

#[test]
fn read_jwt_bytes_with_limit_accepts_file_at_limit() {
    let path = scratch_file("at_limit");
    let data = b"password\nsecret\n";
    fs::write(&path, data).unwrap();
    let got = read_jwt_bytes_with_limit(&path, data.len()).unwrap();
    let _ = fs::remove_file(&path);
    assert_eq!(got, data);
}

#[test]
fn crack_hmac_secret_reads_wordlist_under_limit() {
    let path = scratch_file("crack");
    fs::write(&path, "password\nsecret\nadmin\n").unwrap();
    let found = crack_hmac_secret(TEST_TOKEN, &path).unwrap();
    let _ = fs::remove_file(&path);
    assert_eq!(found.as_deref(), Some("secret"));
}

const WORDLIST_CHUNK: usize = 64 * 1024;

fn crack_wordlist(tag: &str, wordlist: &[u8]) -> Option<String> {
    let path = scratch_file(tag);
    fs::write(&path, wordlist).unwrap();
    let found = crack_hmac_secret(TEST_TOKEN, &path).unwrap();
    let _ = fs::remove_file(&path);
    found
}

fn filler(length: usize) -> Vec<u8> {
    (0..length)
        .map(|index| if index % 100 == 99 { b'\n' } else { b'x' })
        .collect()
}

#[test]
fn crack_hmac_secret_finds_secret_on_a_line_across_a_chunk_boundary() {
    let mut wordlist = filler(WORDLIST_CHUNK - 3);
    wordlist.extend_from_slice(b"\nsecret\nadmin\n");
    assert_eq!(wordlist[WORDLIST_CHUNK - 2..WORDLIST_CHUNK], *b"se");
    assert_eq!(
        crack_wordlist("across", &wordlist).as_deref(),
        Some("secret")
    );
}

#[test]
fn crack_hmac_secret_finds_secret_on_a_line_starting_at_a_chunk_boundary() {
    let mut wordlist = filler(WORDLIST_CHUNK - 1);
    wordlist.extend_from_slice(b"\nsecret\nadmin\n");
    assert_eq!(wordlist[WORDLIST_CHUNK..WORDLIST_CHUNK + 6], *b"secret");
    assert_eq!(
        crack_wordlist("starting", &wordlist).as_deref(),
        Some("secret")
    );
}

#[test]
fn crack_hmac_secret_finds_secret_on_a_last_line_without_newline() {
    let mut wordlist = filler(3 * WORDLIST_CHUNK);
    wordlist.extend_from_slice(b"\nsecret");
    assert_eq!(crack_wordlist("last", &wordlist).as_deref(), Some("secret"));
}

#[test]
fn crack_hmac_secret_misses_secret_absent_from_a_long_wordlist() {
    let wordlist = filler(3 * WORDLIST_CHUNK + 17);
    assert!(crack_wordlist("absent", &wordlist).is_none());
}

#[test]
fn crack_hmac_secret_reads_an_empty_wordlist() {
    assert!(crack_wordlist("empty", b"").is_none());
}

#[cfg(unix)]
#[test]
fn read_jwt_bytes_with_limit_bounds_device_without_eof() {
    let err = read_jwt_bytes_with_limit(std::path::Path::new("/dev/zero"), 64).unwrap_err();
    assert!(err.to_string().contains("Denial of Service"));
}
