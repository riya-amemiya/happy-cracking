mod common;

use common::unhex;
use hc_tls_provider::digest::HashAlg;
use hc_tls_provider::hash::Hash;

fn hash(alg: HashAlg, data: &[u8]) -> Vec<u8> {
    let mut hash = Hash::new(alg).unwrap();
    hash.update(data);
    hash.current()
}

#[test]
fn sha256_of_abc_matches_the_known_digest() {
    assert_eq!(
        hash(HashAlg::Sha256, b"abc"),
        unhex("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    );
}

#[test]
fn sha256_of_nothing_matches_the_known_digest() {
    assert_eq!(
        hash(HashAlg::Sha256, b""),
        unhex("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
    );
}

#[test]
fn sha384_of_abc_matches_the_known_digest() {
    assert_eq!(
        hash(HashAlg::Sha384, b"abc"),
        unhex(
            "cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed8086072ba1e7cc2358baeca134c825a7"
        )
    );
}

#[test]
fn sha384_of_nothing_matches_the_known_digest() {
    assert_eq!(
        hash(HashAlg::Sha384, b""),
        unhex(
            "38b060a751ac96384cd9327eb1b1e36a21fdb71114be07434c0cc7bf63f6e1da274edebfe76f65fbd51ad2f14898b95b"
        )
    );
}

#[test]
fn new_refuses_sha512() {
    assert!(Hash::new(HashAlg::Sha512).is_none());
}

#[test]
fn alg_names_the_algorithm_it_was_made_with() {
    assert_eq!(Hash::new(HashAlg::Sha256).unwrap().alg(), HashAlg::Sha256);
    assert_eq!(Hash::new(HashAlg::Sha384).unwrap().alg(), HashAlg::Sha384);
}

#[test]
fn updates_in_parts_match_one_update() {
    let mut parts = Hash::new(HashAlg::Sha256).unwrap();
    parts.update(b"a");
    parts.update(b"bc");
    assert_eq!(parts.current(), hash(HashAlg::Sha256, b"abc"));
}

#[test]
fn current_keeps_the_state_for_later_updates() {
    let mut hash_state = Hash::new(HashAlg::Sha384).unwrap();
    hash_state.update(b"ab");
    assert_eq!(hash_state.current(), hash(HashAlg::Sha384, b"ab"));
    hash_state.update(b"c");
    assert_eq!(hash_state.current(), hash(HashAlg::Sha384, b"abc"));
}

#[test]
fn a_clone_hashes_independently_of_its_source() {
    let mut source = Hash::new(HashAlg::Sha256).unwrap();
    source.update(b"flag{");
    let mut forked = source.clone();
    forked.update(b"x}");
    source.update(b"y}");
    assert_eq!(forked.current(), hash(HashAlg::Sha256, b"flag{x}"));
    assert_eq!(source.current(), hash(HashAlg::Sha256, b"flag{y}"));
}
