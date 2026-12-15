mod common;

use common::unhex;
use hc_tls_provider::digest::HashAlg;
use hc_tls_provider::ecdsa::verify;
use hc_tls_provider::nist::{p256, p384};

const P256_KEY: &str = "04a42e3352f27701a2d06dd22963c6989352edb8fb295a62d14f4761a6682830541255a53ac474570cd2cad15d33adc8676dcb6b7cd5583561330252bc1ab72557";
const P256_SIG: &str = "3045022100e24f677ffe858cdc185d7607315e994dd5899b9be39ab96fbbbac18e0b8d9291022011c0ab6308eee088104efb84bc17995dc6929b4ef574c43bdb91513ae8970842";
const P256_MSG: &[u8] = b"flag{ecdsa_p256_sha256}";
const P384_KEY: &str = "04cfb488cf5b727172b7d841b757dd5ab543ac4e36573c05a2c1abb497338aab28edcb33cecaeb6c54654fb39ed152fe746d45c8dead1ae66cb323760babcad6155f6fc06f6f92764bf36a2c889c10a4a6aaaf1c243ebbc6ef84f296a31bd61e62";
const P384_SIG: &str = "30640230293a59a4d958afe0cf0c60b3491524f15bdcfdf19aec5394e6b278220578271be7fa4914cb4fb432f4addfe416b976f802306a13c0a6351fd6ba4eed120569ae94b5315b11f80c35b7907d7c546f73874cc144d718ff4a79538b20fb8cd18dcf56f3";

fn der_signature(r: &[u8], s: &[u8]) -> Vec<u8> {
    let int = |v: &[u8]| [&[0x02, v.len() as u8][..], v].concat();
    let body = [int(r), int(s)].concat();
    [&[0x30, body.len() as u8][..], &body].concat()
}

#[test]
fn p256_sha256_verifies() {
    assert!(verify(
        p256(),
        HashAlg::Sha256,
        &unhex(P256_KEY),
        P256_MSG,
        &unhex(P256_SIG)
    ));
}

#[test]
fn p384_sha384_verifies() {
    assert!(verify(
        p384(),
        HashAlg::Sha384,
        &unhex(P384_KEY),
        b"flag{ecdsa_p384_sha384}",
        &unhex(P384_SIG)
    ));
}

#[test]
fn wrong_hash_fails() {
    assert!(!verify(
        p256(),
        HashAlg::Sha384,
        &unhex(P256_KEY),
        P256_MSG,
        &unhex(P256_SIG)
    ));
}

#[test]
fn wrong_curve_key_fails() {
    assert!(!verify(
        p384(),
        HashAlg::Sha256,
        &unhex(P256_KEY),
        P256_MSG,
        &unhex(P256_SIG)
    ));
}

#[test]
fn zero_components_fail() {
    assert!(!verify(
        p256(),
        HashAlg::Sha256,
        &unhex(P256_KEY),
        P256_MSG,
        &der_signature(&[0], &[1])
    ));
    assert!(!verify(
        p256(),
        HashAlg::Sha256,
        &unhex(P256_KEY),
        P256_MSG,
        &der_signature(&[1], &[0])
    ));
}

#[test]
fn components_at_order_fail() {
    let order = p256().order_be();
    let padded = [&[0u8][..], &order].concat();
    assert!(!verify(
        p256(),
        HashAlg::Sha256,
        &unhex(P256_KEY),
        P256_MSG,
        &der_signature(&padded, &[1])
    ));
    assert!(!verify(
        p256(),
        HashAlg::Sha256,
        &unhex(P256_KEY),
        P256_MSG,
        &der_signature(&[1], &padded)
    ));
}

#[test]
fn trailing_data_in_sequence_fails() {
    let sig = unhex(P256_SIG);
    let mut extended = sig.clone();
    extended[1] += 2;
    extended.extend([0x05, 0x00]);
    assert!(!verify(
        p256(),
        HashAlg::Sha256,
        &unhex(P256_KEY),
        P256_MSG,
        &extended
    ));
    let mut appended = sig;
    appended.push(0);
    assert!(!verify(
        p256(),
        HashAlg::Sha256,
        &unhex(P256_KEY),
        P256_MSG,
        &appended
    ));
}

#[test]
fn missing_component_fails() {
    assert!(!verify(
        p256(),
        HashAlg::Sha256,
        &unhex(P256_KEY),
        P256_MSG,
        &[0x30, 0x03, 0x02, 0x01, 0x01]
    ));
}

#[test]
fn invalid_public_key_fails() {
    let mut key = unhex(P256_KEY);
    key[64] ^= 1;
    assert!(!verify(
        p256(),
        HashAlg::Sha256,
        &key,
        P256_MSG,
        &unhex(P256_SIG)
    ));
}
