mod chain;
mod common;
mod edit;
mod encode;

use chain::{NOW, anchor};
use common::fixture;
use edit::rebuild;
use encode::tlv;
use hc_x509::{Anchor, Certificate, Error};

fn verify(leaf: &[u8], intermediates: &[&[u8]], anchors: &[Anchor]) -> Result<(), Error> {
    Certificate::parse(leaf)
        .unwrap()
        .verify_for_server(intermediates, anchors, NOW)
}

fn under_root(leaf: &str, intermediates: &[&str]) -> Result<(), Error> {
    let intermediates: Vec<&[u8]> = intermediates.iter().map(|name| fixture(name)).collect();
    verify(fixture(leaf), &intermediates, &[anchor("root.der")])
}

fn deep(count: usize) -> Vec<String> {
    (1..=count)
        .rev()
        .map(|level| format!("deep-{level}.der"))
        .collect()
}

#[test]
fn a_leaf_signed_by_an_anchor_verifies() {
    assert_eq!(under_root("leaf-root.der", &[]), Ok(()));
}

#[test]
fn a_chain_through_two_intermediates_verifies() {
    assert_eq!(
        under_root("leaf-two.der", &["int-b.der", "int-a.der"]),
        Ok(())
    );
}

#[test]
fn intermediates_are_found_in_any_order() {
    assert_eq!(
        under_root("leaf-two.der", &["int-a.der", "int-b.der"]),
        Ok(())
    );
}

#[test]
fn unrelated_intermediates_are_passed_over() {
    assert_eq!(
        under_root(
            "leaf-two.der",
            &["int-p384.der", "int-a.der", "leaf-root.der", "int-b.der"]
        ),
        Ok(())
    );
}

#[test]
fn an_intermediate_that_does_not_parse_is_passed_over() {
    let leaf = fixture("leaf-two.der");
    let intermediates: [&[u8]; 3] = [b"flag{x509}", fixture("int-b.der"), fixture("int-a.der")];
    assert_eq!(verify(leaf, &intermediates, &[anchor("root.der")]), Ok(()));
}

#[test]
fn a_chain_missing_an_intermediate_has_an_unknown_issuer() {
    assert_eq!(
        under_root("leaf-two.der", &["int-b.der"]),
        Err(Error::UnknownIssuer)
    );
}

#[test]
fn a_leaf_of_another_root_has_an_unknown_issuer() {
    assert_eq!(under_root("leaf-other.der", &[]), Err(Error::UnknownIssuer));
}

#[test]
fn an_anchor_can_be_an_intermediate_certificate() {
    assert_eq!(
        verify(fixture("leaf-two.der"), &[], &[anchor("int-b.der")]),
        Ok(())
    );
}

#[test]
fn a_ca_certificate_is_rejected_as_the_leaf() {
    assert_eq!(
        under_root("leaf-ca.der", &[]),
        Err(Error::CaUsedAsEndEntity)
    );
}

#[test]
fn an_intermediate_without_basic_constraints_is_an_end_entity() {
    assert_eq!(
        under_root("leaf-no-bc.der", &["int-no-bc.der"]),
        Err(Error::EndEntityUsedAsCa)
    );
}

#[test]
fn an_intermediate_without_key_cert_sign_is_accepted() {
    assert_eq!(
        under_root("leaf-no-keycertsign.der", &["int-no-keycertsign.der"]),
        Ok(())
    );
}

#[test]
fn a_path_length_of_zero_allows_a_leaf_below() {
    assert_eq!(
        under_root("leaf-pathlen0.der", &["int-pathlen0.der"]),
        Ok(())
    );
}

#[test]
fn a_path_length_of_zero_rejects_an_intermediate_below() {
    assert_eq!(
        under_root(
            "leaf-under-pathlen0.der",
            &["int-under-pathlen0.der", "int-pathlen0.der"]
        ),
        Err(Error::PathLenConstraintViolated)
    );
}

#[test]
fn a_leaf_without_extended_key_usage_is_accepted() {
    assert_eq!(under_root("leaf-no-eku.der", &[]), Ok(()));
}

#[test]
fn a_leaf_for_client_authentication_only_is_rejected() {
    assert_eq!(
        under_root("leaf-client.der", &[]),
        Err(Error::RequiredEkuNotFound)
    );
}

#[test]
fn any_extended_key_usage_does_not_stand_for_server_authentication() {
    assert_eq!(
        under_root("leaf-any-eku.der", &[]),
        Err(Error::RequiredEkuNotFound)
    );
}

#[test]
fn a_leaf_for_client_and_server_authentication_is_accepted() {
    assert_eq!(under_root("leaf-server-client.der", &[]), Ok(()));
}

#[test]
fn an_intermediate_for_client_authentication_only_rejects_the_chain() {
    assert_eq!(
        under_root("leaf-client-eku-ca.der", &["int-client-eku.der"]),
        Err(Error::RequiredEkuNotFound)
    );
}

#[test]
fn an_empty_extended_key_usage_is_rejected() {
    let usage = tlv(
        0x30,
        &[tlv(0x06, &[0x55, 0x1d, 0x25]), tlv(0x04, &[0x30, 0x00])].concat(),
    );
    let leaf = rebuild(fixture("leaf-root.der"), |fields| {
        fields[7] = tlv(0xa3, &tlv(0x30, &usage));
    });
    assert_eq!(
        verify(&leaf, &[], &[anchor("root.der")]),
        Err(Error::EmptyEkuExtension)
    );
}

#[test]
fn a_leaf_with_a_distrusted_key_is_rejected() {
    assert_eq!(
        under_root("leaf-distrusted.der", &[]),
        Err(Error::CertDistrusted)
    );
}

#[test]
fn an_anchor_with_a_distrusted_key_is_rejected() {
    let anchors = [Anchor {
        subject_public_key_info: anchor("leaf-distrusted.der").subject_public_key_info,
        ..anchor("root.der")
    }];
    assert_eq!(
        verify(fixture("leaf-root.der"), &[], &anchors),
        Err(Error::CertDistrusted)
    );
}

#[test]
fn a_loop_of_intermediates_has_an_unknown_issuer() {
    assert_eq!(
        under_root("leaf-loop.der", &["loop-a.der", "loop-b.der"]),
        Err(Error::UnknownIssuer)
    );
}

#[test]
fn six_intermediates_are_accepted() {
    let names = deep(6);
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    assert_eq!(under_root("leaf-deep6.der", &names), Ok(()));
}

#[test]
fn seven_intermediates_exceed_the_path_depth() {
    let names = deep(7);
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    assert_eq!(
        under_root("leaf-deep7.der", &names),
        Err(Error::MaximumPathDepthExceeded)
    );
}

#[test]
fn a_wrong_anchor_key_outranks_an_unknown_issuer() {
    let anchors = [
        anchor("other-root.der"),
        Anchor {
            subject_public_key_info: anchor("other-root.der").subject_public_key_info,
            ..anchor("root.der")
        },
    ];
    assert_eq!(
        verify(fixture("leaf-root.der"), &[], &anchors),
        Err(Error::InvalidSignatureForPublicKey)
    );
}

#[test]
fn many_interchangeable_intermediates_exhaust_the_path_building_budget() {
    let copies: Vec<Vec<u8>> = (1..=10u8)
        .map(|index| {
            rebuild(fixture("root.der"), |fields| {
                let key = &mut fields[6];
                let last = key.len() - 1;
                key[last] ^= index;
            })
        })
        .collect();
    let intermediates: Vec<&[u8]> = copies.iter().map(Vec::as_slice).collect();
    assert_eq!(
        verify(
            fixture("leaf-root.der"),
            &intermediates,
            &[anchor("other-root.der")]
        ),
        Err(Error::MaximumPathBuildCallsExceeded)
    );
}
