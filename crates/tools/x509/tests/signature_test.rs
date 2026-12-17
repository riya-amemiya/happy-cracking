mod chain;
mod common;
mod edit;
mod encode;

use chain::{NOW, anchor};
use common::fixture;
use edit::rebuild;
use encode::tlv;
use hc_tls_provider::verify::{
    Algorithm, ECDSA_P256_SHA256, ECDSA_P384_SHA256, ECDSA_P384_SHA384, ED25519,
    RSA_PKCS1_2048_8192_SHA256, RSA_PSS_2048_8192_SHA256_LEGACY_KEY,
};
use hc_x509::{Anchor, Certificate, Error};

fn signed(name: &str, algorithm: &Algorithm, message: &[u8]) -> Result<(), Error> {
    let certificate = Certificate::parse(fixture(&format!("{name}.der"))).unwrap();
    certificate.verify_signature(algorithm, message, fixture(&format!("{name}.sig")))
}

fn chain(leaf: &[u8], intermediates: &[&str], anchors: &[Anchor]) -> Result<(), Error> {
    let intermediates: Vec<&[u8]> = intermediates.iter().map(|name| fixture(name)).collect();
    Certificate::parse(leaf)
        .unwrap()
        .verify_for_server(&intermediates, anchors, NOW)
}

fn under_root(leaf: &str, intermediates: &[&str]) -> Result<(), Error> {
    chain(fixture(leaf), intermediates, &[anchor("root.der")])
}

fn after_wrong_keys(count: usize) -> Result<(), Error> {
    let wrong = Anchor {
        subject_public_key_info: anchor("other-root.der").subject_public_key_info,
        ..anchor("root.der")
    };
    let mut anchors = vec![wrong; count];
    anchors.push(anchor("root.der"));
    chain(fixture("leaf-root.der"), &[], &anchors)
}

#[test]
fn an_ecdsa_p256_sha256_signature_verifies() {
    assert_eq!(
        signed("leaf-root", &ECDSA_P256_SHA256, fixture("message.bin")),
        Ok(())
    );
}

#[test]
fn an_ecdsa_p384_sha384_signature_verifies() {
    assert_eq!(
        signed("leaf-p384", &ECDSA_P384_SHA384, fixture("message.bin")),
        Ok(())
    );
}

#[test]
fn an_rsa_pkcs1_sha256_signature_verifies() {
    assert_eq!(
        signed(
            "leaf-rsa-pkcs1-sha256",
            &RSA_PKCS1_2048_8192_SHA256,
            fixture("message.bin")
        ),
        Ok(())
    );
}

#[test]
fn an_rsa_pss_sha256_signature_verifies() {
    assert_eq!(
        signed(
            "leaf-rsa-pss-sha256",
            &RSA_PSS_2048_8192_SHA256_LEGACY_KEY,
            fixture("message.bin")
        ),
        Ok(())
    );
}

#[test]
fn an_ed25519_signature_verifies() {
    assert_eq!(
        signed("leaf-ed25519", &ED25519, fixture("message.bin")),
        Ok(())
    );
}

#[test]
fn a_signature_over_another_message_is_invalid() {
    assert_eq!(
        signed("leaf-root", &ECDSA_P256_SHA256, b"flag{x510}"),
        Err(Error::InvalidSignatureForPublicKey)
    );
}

#[test]
fn an_algorithm_for_another_key_type_is_unsupported_for_the_key() {
    assert_eq!(
        signed("leaf-root", &ED25519, fixture("message.bin")),
        Err(Error::UnsupportedSignatureAlgorithmForPublicKey)
    );
}

#[test]
fn an_algorithm_for_another_curve_is_unsupported_for_the_key() {
    assert_eq!(
        signed("leaf-root", &ECDSA_P384_SHA256, fixture("message.bin")),
        Err(Error::UnsupportedSignatureAlgorithmForPublicKey)
    );
}

#[test]
fn a_p384_issuer_signing_with_sha384_verifies() {
    assert_eq!(under_root("leaf-p256.der", &["int-p384.der"]), Ok(()));
}

#[test]
fn a_p384_issuer_signing_with_sha256_verifies() {
    assert_eq!(under_root("leaf-p384.der", &["int-p384.der"]), Ok(()));
}

#[test]
fn an_rsa_pkcs1_sha256_chain_verifies() {
    assert_eq!(
        under_root("leaf-rsa-pkcs1-sha256.der", &["int-rsa.der"]),
        Ok(())
    );
}

#[test]
fn an_rsa_pkcs1_sha384_chain_verifies() {
    assert_eq!(
        under_root("leaf-rsa-pkcs1-sha384.der", &["int-rsa.der"]),
        Ok(())
    );
}

#[test]
fn an_rsa_pkcs1_sha512_chain_verifies() {
    assert_eq!(
        under_root("leaf-rsa-pkcs1-sha512.der", &["int-rsa.der"]),
        Ok(())
    );
}

#[test]
fn an_rsa_pss_sha256_chain_verifies() {
    assert_eq!(
        under_root("leaf-rsa-pss-sha256.der", &["int-rsa.der"]),
        Ok(())
    );
}

#[test]
fn an_rsa_pss_sha384_chain_verifies() {
    assert_eq!(
        under_root("leaf-rsa-pss-sha384.der", &["int-rsa.der"]),
        Ok(())
    );
}

#[test]
fn an_rsa_pss_sha512_chain_verifies() {
    assert_eq!(
        under_root("leaf-rsa-pss-sha512.der", &["int-rsa.der"]),
        Ok(())
    );
}

#[test]
fn an_ed25519_chain_verifies() {
    assert_eq!(under_root("leaf-ed25519.der", &["int-ed25519.der"]), Ok(()));
}

#[test]
fn an_ecdsa_sha512_signature_is_an_unsupported_algorithm() {
    assert_eq!(
        under_root("leaf-ecdsa-sha512.der", &[]),
        Err(Error::UnsupportedSignatureAlgorithm)
    );
}

#[test]
fn a_changed_certificate_fails_its_signature() {
    let leaf = rebuild(fixture("leaf-root.der"), |fields| {
        fields[1] = tlv(0x02, &[0x01]);
    });
    assert_eq!(
        chain(&leaf, &[], &[anchor("root.der")]),
        Err(Error::InvalidSignatureForPublicKey)
    );
}

#[test]
fn an_issuer_key_of_another_type_is_unsupported_for_the_signature() {
    let anchors = [Anchor {
        subject: anchor("int-rsa.der").subject,
        ..anchor("root.der")
    }];
    assert_eq!(
        chain(fixture("leaf-rsa-pkcs1-sha256.der"), &[], &anchors),
        Err(Error::UnsupportedSignatureAlgorithmForPublicKey)
    );
}

#[test]
fn an_issuer_key_without_a_bit_string_is_trailing_data() {
    let anchors = [Anchor {
        subject_public_key_info: &[0x30, 0x00],
        ..anchor("root.der")
    }];
    assert_eq!(
        chain(fixture("leaf-root.der"), &[], &anchors),
        Err(Error::TrailingData)
    );
}

#[test]
fn a_right_key_after_99_wrong_keys_verifies() {
    assert_eq!(after_wrong_keys(99), Ok(()));
}

#[test]
fn a_right_key_after_100_wrong_keys_exceeds_the_signature_budget() {
    assert_eq!(
        after_wrong_keys(100),
        Err(Error::MaximumSignatureChecksExceeded)
    );
}
