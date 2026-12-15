mod common;

use common::unhex;
use hc_tls_provider::digest::HashAlg;
use hc_tls_provider::rsa::{Padding, verify};

const KEY: &str = "3082010a0282010100a689624965fadcb818530799774cc528fa6fd831a820646c9318cf00d98dffc67493d1aaa9543e51f518202f3bc979ac1aebd3c2204e28f703666da0656356538ffa5a72897a9c0576d8699c7e4cd5394e2ba4d3fe177a892a35ae9f46b66b3ed7533437edd25cb20e29dad4159cc4611fd687af52abac606efcb734434dc344c0b2e03d5953a1e5893b0e3336c29fabf0540dfcdcbc00adf1e43abb99967946f33a806849d4a3ae28b36b3db099b1e19b5ae468d0527f6950186d478ed50b7eab25a497f93769b60e9bdf8e4039536c7dc3144f6035c60050cc476fcf5a732ff505181232954e9465c4c6c87694ea065b7e9ac6116ea3be9f479fc0729dd6c10203010001";
const MSG: &[u8] = b"flag{rsa_sha256}";
const PKCS1_SIG: &str = "a49c87f3d8bd942b7f6f99e9ef16b8bc559fdb7a4e5a5a4e0fd387638608328f87ecdb75f4d94d3e5f44da3269150900814b4c4d73e93444df1c87777305d3c9d9d93a93e8cfaa09ce09617f48136f5dcca731ace0c8510b19e02a2f0b5d80f8d1ec92ad324eca0b625da90a2bd540b9567fe00d6bbc1296b9ddc9d81131877ed0a0bcbd34befb6930d31c7f5a9621941d74ec5a2d5b327b3d5f8f25becd64dd3f33192f09334fd92852203d2ce57f1f637d12e64a44fd8112629b9689e92148aed85d20cb66ae5565f51c1010bb8fb83a888fdaaba08983d67581ce0907c625dd9249f8bbe178b2a8702775202ec8a6c860358efb1a1d3f0627d1b15be8baa1";
const PSS_SIG: &str = "8681c7e65a1a96bdc015e0087f0b884acb9397547c3b68e80449dcf0e4fbf2f09183bb5dac655d4fd1af92d17a912f2aec8dbc0311acb484d553a42829bb50e632160b5badd0cdc84271aae6953e75d9e1b65e84cc194c48eea97f42eb1bdfe2ff1ce87e261fb97a6d9d40c1fce531622ca6845ac2e334fed563c19e808f9aa70fc275d0de4f9f60934e90f9fd302daac94b749248cc90b3d1cc1985caf8b6c4b92c84b04b6cdec9f3ecde43fcc0da0e3cff6b296847859661b96bf6e630f5679d61a57de28667ec8acdb387743bf671aab4e6bd7e96a2674a72c23a2541a58cf891d9ee60b0084d8bf47281b9f1bc4227dfd0ca58305b1ba01a80225dfadfdb";

fn modulus() -> Vec<u8> {
    unhex(KEY)[9..9 + 256].to_vec()
}

fn key_with(n: &[u8], e: &[u8]) -> Vec<u8> {
    let int = |v: &[u8]| {
        let body = if v[0] >= 0x80 {
            [&[0u8][..], v].concat()
        } else {
            v.to_vec()
        };
        let len = body.len();
        let header = if len < 0x80 {
            vec![0x02, len as u8]
        } else {
            vec![0x02, 0x82, (len >> 8) as u8, len as u8]
        };
        [header, body].concat()
    };
    let body = [int(n), int(e)].concat();
    let len = body.len();
    [vec![0x30, 0x82, (len >> 8) as u8, len as u8], body].concat()
}

#[test]
fn pkcs1_verifies() {
    assert!(verify(
        Padding::Pkcs1,
        HashAlg::Sha256,
        &unhex(KEY),
        MSG,
        &unhex(PKCS1_SIG)
    ));
}

#[test]
fn pss_verifies() {
    assert!(verify(
        Padding::Pss,
        HashAlg::Sha256,
        &unhex(KEY),
        MSG,
        &unhex(PSS_SIG)
    ));
}

#[test]
fn padding_mismatch_fails() {
    assert!(!verify(
        Padding::Pss,
        HashAlg::Sha256,
        &unhex(KEY),
        MSG,
        &unhex(PKCS1_SIG)
    ));
    assert!(!verify(
        Padding::Pkcs1,
        HashAlg::Sha256,
        &unhex(KEY),
        MSG,
        &unhex(PSS_SIG)
    ));
}

#[test]
fn hash_mismatch_fails() {
    assert!(!verify(
        Padding::Pkcs1,
        HashAlg::Sha384,
        &unhex(KEY),
        MSG,
        &unhex(PKCS1_SIG)
    ));
    assert!(!verify(
        Padding::Pss,
        HashAlg::Sha512,
        &unhex(KEY),
        MSG,
        &unhex(PSS_SIG)
    ));
}

#[test]
fn signature_length_must_match_modulus() {
    let sig = unhex(PKCS1_SIG);
    assert!(!verify(
        Padding::Pkcs1,
        HashAlg::Sha256,
        &unhex(KEY),
        MSG,
        &sig[1..]
    ));
    let longer = [&[0u8][..], &sig].concat();
    assert!(!verify(
        Padding::Pkcs1,
        HashAlg::Sha256,
        &unhex(KEY),
        MSG,
        &longer
    ));
}

#[test]
fn signature_not_below_modulus_fails() {
    assert!(!verify(
        Padding::Pkcs1,
        HashAlg::Sha256,
        &unhex(KEY),
        MSG,
        &modulus()
    ));
    assert!(!verify(
        Padding::Pss,
        HashAlg::Sha256,
        &unhex(KEY),
        MSG,
        &[0xff; 256]
    ));
}

#[test]
fn rejects_small_and_even_exponents() {
    let n = modulus();
    let sig = unhex(PKCS1_SIG);
    assert!(!verify(
        Padding::Pkcs1,
        HashAlg::Sha256,
        &key_with(&n, &[1]),
        MSG,
        &sig
    ));
    assert!(!verify(
        Padding::Pkcs1,
        HashAlg::Sha256,
        &key_with(&n, &[0x01, 0x00, 0x02]),
        MSG,
        &sig
    ));
}

#[test]
fn rejects_oversized_exponent() {
    let sig = unhex(PKCS1_SIG);
    let e = [0x03, 0x00, 0x00, 0x00, 0x01];
    assert!(!verify(
        Padding::Pkcs1,
        HashAlg::Sha256,
        &key_with(&modulus(), &e),
        MSG,
        &sig
    ));
}

#[test]
fn rejects_even_modulus() {
    let mut n = modulus();
    let last = n.len() - 1;
    n[last] &= 0xfe;
    let sig = unhex(PKCS1_SIG);
    assert!(!verify(
        Padding::Pkcs1,
        HashAlg::Sha256,
        &key_with(&n, &[1, 0, 1]),
        MSG,
        &sig
    ));
}

#[test]
fn rejects_short_modulus() {
    let short = unhex(
        "30818902818100c5a0f355af5c097427df3cf4cceb33117bdc8d62e587affb77651c4650fa3dcd8abdb406df75f4b69d179dc6c1470ab4e0191be04d1fb3e8db4164afb0d26ec14574a6d550894ae94261f417a45c8a136f7777e9719b5bfd7d6ac138e034e75d4d1e07efe25fa6cd1e32459537c0f32050e669bfcfbc367ab934e37e8ff9435f0203010001",
    );
    let sig = unhex(
        "5c8b74d9354615252c17ee6f201b4e6daf845d124e6f4b0dfdfcafcc603d646c8c75663f8ff0e4bb119b7a8c47c19850d133f77366004efe608ca1373557b6d21e15edea0d699069052f5fd9bf423f80fdd7e7d42d9b05d55f6a952e4029bd2fbae3bb9eaa98787dbd2eec5d29a218478d67fdf09b9fdffb6fba3ab1b110ff86",
    );
    assert!(!verify(
        Padding::Pkcs1,
        HashAlg::Sha256,
        &short,
        b"flag{short}",
        &sig
    ));
}

#[test]
fn rejects_trailing_data_in_key() {
    let mut key = unhex(KEY);
    key[3] += 2;
    key.extend([0x05, 0x00]);
    assert!(!verify(
        Padding::Pkcs1,
        HashAlg::Sha256,
        &key,
        MSG,
        &unhex(PKCS1_SIG)
    ));
}
