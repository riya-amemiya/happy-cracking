mod common;

use common::unhex;
use hc_tls_provider::hash::{SHA256, SHA384};
use rustls::crypto::hash::{Hash, HashAlgorithm};

#[test]
fn sha256_abc() {
    assert_eq!(
        SHA256.hash(b"abc").as_ref(),
        unhex("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    );
}

#[test]
fn sha256_empty() {
    assert_eq!(
        SHA256.hash(b"").as_ref(),
        unhex("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
    );
}

#[test]
fn sha384_abc() {
    assert_eq!(
        SHA384.hash(b"abc").as_ref(),
        unhex(
            "cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed8086072ba1e7cc2358baeca134c825a7"
        )
    );
}

#[test]
fn sha384_empty() {
    assert_eq!(
        SHA384.hash(b"").as_ref(),
        unhex(
            "38b060a751ac96384cd9327eb1b1e36a21fdb71114be07434c0cc7bf63f6e1da274edebfe76f65fbd51ad2f14898b95b"
        )
    );
}

#[test]
fn metadata() {
    assert_eq!(SHA256.algorithm(), HashAlgorithm::SHA256);
    assert_eq!(SHA256.output_len(), 32);
    assert_eq!(SHA384.algorithm(), HashAlgorithm::SHA384);
    assert_eq!(SHA384.output_len(), 48);
}

#[test]
fn context_finish_matches_one_shot() {
    let mut ctx = SHA256.start();
    ctx.update(b"a");
    ctx.update(b"bc");
    assert_eq!(ctx.finish().as_ref(), SHA256.hash(b"abc").as_ref());
}

#[test]
fn context_fork_finish_keeps_state() {
    let mut ctx = SHA384.start();
    ctx.update(b"ab");
    assert_eq!(ctx.fork_finish().as_ref(), SHA384.hash(b"ab").as_ref());
    ctx.update(b"c");
    assert_eq!(ctx.finish().as_ref(), SHA384.hash(b"abc").as_ref());
}

#[test]
fn context_fork_is_independent() {
    let mut ctx = SHA256.start();
    ctx.update(b"flag{");
    let mut forked = ctx.fork();
    forked.update(b"x}");
    ctx.update(b"y}");
    assert_eq!(forked.finish().as_ref(), SHA256.hash(b"flag{x}").as_ref());
    assert_eq!(ctx.finish().as_ref(), SHA256.hash(b"flag{y}").as_ref());
}
