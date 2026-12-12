mod common;

use common::unhex;
use hc_tls_provider::poly1305::{Poly1305, mac};

fn key() -> [u8; 32] {
    unhex("85d6be7857556d337f4452fe42d506a80103808afb0db2fd4abff6af4149f51b")
        .try_into()
        .unwrap()
}

#[test]
fn rfc8439_tag() {
    assert_eq!(
        mac(&key(), b"Cryptographic Forum Research Group").to_vec(),
        unhex("a8061dc1305136c6c22b8baf0c0127a9")
    );
}

#[test]
fn empty_message() {
    assert_eq!(
        mac(&key(), b"").to_vec(),
        unhex("0103808afb0db2fd4abff6af4149f51b")
    );
}

#[test]
fn multi_block_partial_tail() {
    let message: Vec<u8> = (0..33).collect();
    assert_eq!(
        mac(&key(), &message).to_vec(),
        unhex("4b43c889c067c2fa13a0f416f5b91d74")
    );
}

#[test]
fn incremental_matches_mac() {
    let message: Vec<u8> = (0..33).collect();
    let mut poly = Poly1305::new(&key());
    poly.update_padded(&message[..32]);
    poly.update_final_partial(&message[32..]);
    assert_eq!(poly.finalize(), mac(&key(), &message));
}

#[test]
fn update_padded_pads_with_zeros() {
    let mut padded = Poly1305::new(&key());
    padded.update_padded(b"flag{p}");
    let mut explicit = Poly1305::new(&key());
    explicit.update_padded(&[b"flag{p}".as_slice(), &[0u8; 9]].concat());
    assert_eq!(padded.finalize(), explicit.finalize());
}
