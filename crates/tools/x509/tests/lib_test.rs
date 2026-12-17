mod chain;
mod common;

use chain::{NOW, anchor};
use common::fixture;
use hc_roots::TLS_SERVER_ROOTS;
use hc_x509::{Anchor, Certificate, Error, ServerName};

#[test]
fn the_mozilla_roots_are_anchors_of_this_crate() {
    let anchors: &[Anchor] = &TLS_SERVER_ROOTS;
    assert_eq!(anchors.len(), 112);
}

#[test]
fn a_chain_verifies_against_the_mozilla_roots_with_the_test_root_added() {
    let mut anchors = TLS_SERVER_ROOTS.to_vec();
    anchors.push(anchor("root.der"));
    let certificate = Certificate::parse(fixture("leaf-root.der")).unwrap();
    assert_eq!(certificate.verify_for_server(&[], &anchors, NOW), Ok(()));
}

#[test]
fn a_test_chain_is_unknown_to_the_mozilla_roots_alone() {
    let certificate = Certificate::parse(fixture("leaf-root.der")).unwrap();
    assert_eq!(
        certificate.verify_for_server(&[], &TLS_SERVER_ROOTS, NOW),
        Err(Error::UnknownIssuer)
    );
}

#[test]
fn a_server_is_accepted_when_its_chain_and_its_name_verify() {
    let certificate = Certificate::parse(fixture("leaf-p256.der")).unwrap();
    let name = ServerName::parse("www.example.com").unwrap();
    let chain =
        certificate.verify_for_server(&[fixture("int-p384.der")], &[anchor("root.der")], NOW);
    assert_eq!(chain.and(certificate.verify_name(&name)), Ok(()));
}
