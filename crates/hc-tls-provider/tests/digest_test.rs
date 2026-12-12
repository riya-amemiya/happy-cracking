mod common;

use common::unhex;
use hc_tls_provider::digest::HashAlg;

const ALL: [HashAlg; 3] = [HashAlg::Sha256, HashAlg::Sha384, HashAlg::Sha512];

#[test]
fn sha256_abc() {
    assert_eq!(
        HashAlg::Sha256.digest(&[b"abc"]),
        unhex("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    );
}

#[test]
fn sha384_abc() {
    assert_eq!(
        HashAlg::Sha384.digest(&[b"abc"]),
        unhex(
            "cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed8086072ba1e7cc2358baeca134c825a7"
        )
    );
}

#[test]
fn sha512_abc() {
    assert_eq!(
        HashAlg::Sha512.digest(&[b"abc"]),
        unhex(
            "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
        )
    );
}

#[test]
fn sha512_empty() {
    assert_eq!(
        HashAlg::Sha512.digest(&[]),
        unhex(
            "cf83e1357eefb8bdf1542850d66d8007d620e4050b5715dc83f4a921d36ce9ce47d0d13c5d85f2b0ff8318d2877eec2f63b931bd47417a81a538327af927da3e"
        )
    );
}

#[test]
fn parts_are_concatenated() {
    for alg in ALL {
        assert_eq!(alg.digest(&[b"fl", b"ag{", b"}"]), alg.digest(&[b"flag{}"]));
    }
}

#[test]
fn output_len_matches_digest() {
    for alg in ALL {
        assert_eq!(alg.digest(&[b"x"]).len(), alg.output_len());
    }
}

#[test]
fn digest_info_prefix_shape() {
    for alg in ALL {
        let prefix = alg.digest_info_prefix();
        assert_eq!(prefix.len(), 19);
        assert_eq!(prefix[0], 0x30);
        assert_eq!(usize::from(prefix[1]), 17 + alg.output_len());
        assert_eq!(usize::from(prefix[18]), alg.output_len());
    }
}
