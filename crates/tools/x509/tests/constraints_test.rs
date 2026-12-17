mod chain;
mod common;
mod encode;

use chain::{NOW, anchor};
use common::fixture;
use encode::tlv;
use hc_x509::{Anchor, Certificate, Error};

fn verify(leaf: &str, intermediates: &[&str], anchors: &[Anchor]) -> Result<(), Error> {
    let intermediates: Vec<&[u8]> = intermediates.iter().map(|name| fixture(name)).collect();
    Certificate::parse(fixture(leaf))
        .unwrap()
        .verify_for_server(&intermediates, anchors, NOW)
}

fn under_root(leaf: &str, intermediate: &str) -> Result<(), Error> {
    verify(leaf, &[intermediate], &[anchor("root.der")])
}

fn subtrees(tag: u8, names: &[Vec<u8>]) -> Vec<u8> {
    let subtrees: Vec<u8> = names.iter().flat_map(|name| tlv(0x30, name)).collect();
    tlv(tag, &subtrees)
}

fn constrained_root(name_constraints: Vec<u8>) -> [Anchor; 1] {
    [Anchor {
        name_constraints: Some(name_constraints.leak()),
        ..anchor("root.der")
    }]
}

fn permitting(names: &[Vec<u8>]) -> [Anchor; 1] {
    constrained_root(subtrees(0xa0, names))
}

fn excluding(names: &[Vec<u8>]) -> [Anchor; 1] {
    constrained_root(subtrees(0xa1, names))
}

fn dns(name: &str) -> Vec<u8> {
    tlv(0x82, name.as_bytes())
}

fn address(address_and_mask: &[u8]) -> Vec<u8> {
    tlv(0x87, address_and_mask)
}

#[test]
fn a_permitted_dns_name_and_address_are_accepted() {
    assert_eq!(
        under_root("leaf-nc-permit-ok.der", "int-nc-permit.der"),
        Ok(())
    );
}

#[test]
fn a_dns_name_outside_the_permitted_subtree_is_rejected() {
    assert_eq!(
        under_root("leaf-nc-permit-dns.der", "int-nc-permit.der"),
        Err(Error::NameConstraintViolation)
    );
}

#[test]
fn an_address_outside_the_permitted_subnet_is_rejected() {
    assert_eq!(
        under_root("leaf-nc-permit-ip.der", "int-nc-permit.der"),
        Err(Error::NameConstraintViolation)
    );
}

#[test]
fn a_wildcard_inside_the_permitted_subtree_is_accepted() {
    assert_eq!(
        under_root("leaf-nc-permit-wildcard.der", "int-nc-permit.der"),
        Ok(())
    );
}

#[test]
fn names_outside_the_excluded_subtrees_are_accepted() {
    assert_eq!(
        under_root("leaf-nc-exclude-ok.der", "int-nc-exclude.der"),
        Ok(())
    );
}

#[test]
fn a_name_below_an_excluded_dns_name_is_rejected() {
    assert_eq!(
        under_root("leaf-nc-exclude-dns.der", "int-nc-exclude.der"),
        Err(Error::NameConstraintViolation)
    );
}

#[test]
fn an_address_inside_an_excluded_subnet_is_rejected() {
    assert_eq!(
        under_root("leaf-nc-exclude-ip.der", "int-nc-exclude.der"),
        Err(Error::NameConstraintViolation)
    );
}

#[test]
fn a_wildcard_that_covers_an_excluded_name_is_rejected() {
    assert_eq!(
        under_root("leaf-nc-exclude-wildcard.der", "int-nc-exclude.der"),
        Err(Error::NameConstraintViolation)
    );
}

#[test]
fn a_leading_dot_permits_names_below_the_domain() {
    assert_eq!(under_root("leaf-nc-dot-ok.der", "int-nc-dot.der"), Ok(()));
}

#[test]
fn a_leading_dot_does_not_permit_the_domain_itself() {
    assert_eq!(
        under_root("leaf-nc-dot-apex.der", "int-nc-dot.der"),
        Err(Error::NameConstraintViolation)
    );
}

#[test]
fn a_leading_dot_does_not_permit_another_domain() {
    assert_eq!(
        under_root("leaf-nc-dot-sub.der", "int-nc-dot.der"),
        Err(Error::NameConstraintViolation)
    );
}

#[test]
fn a_directory_name_constraint_rejects_every_subject() {
    assert_eq!(
        under_root("leaf-nc-dirname.der", "int-nc-dirname.der"),
        Err(Error::NameConstraintViolation)
    );
}

#[test]
fn an_email_constraint_rejects_an_email_name() {
    assert_eq!(
        under_root("leaf-nc-email.der", "int-nc-email.der"),
        Err(Error::NameConstraintViolation)
    );
}

#[test]
fn an_ipv6_address_inside_the_permitted_subnet_is_accepted() {
    assert_eq!(under_root("leaf-nc-ipv6.der", "int-nc-ipv6.der"), Ok(()));
}

#[test]
fn an_ipv6_address_outside_the_permitted_subnet_is_rejected() {
    assert_eq!(
        under_root("leaf-nc-ipv6-outside.der", "int-nc-ipv6.der"),
        Err(Error::NameConstraintViolation)
    );
}

#[test]
fn anchor_constraints_that_cover_the_names_are_accepted() {
    assert_eq!(
        verify("leaf-root.der", &[], &permitting(&[dns("example.com")])),
        Ok(())
    );
}

#[test]
fn anchor_constraints_apply_to_the_leaf() {
    assert_eq!(
        verify("leaf-root.der", &[], &permitting(&[dns("example.org")])),
        Err(Error::NameConstraintViolation)
    );
}

#[test]
fn anchor_constraints_apply_below_every_intermediate() {
    assert_eq!(
        verify(
            "leaf-two.der",
            &["int-b.der", "int-a.der"],
            &excluding(&[dns("www.example.com")])
        ),
        Err(Error::NameConstraintViolation)
    );
}

#[test]
fn an_empty_dns_constraint_permits_every_dns_name() {
    assert_eq!(
        verify("leaf-root.der", &[], &permitting(&[dns("")])),
        Ok(())
    );
}

#[test]
fn an_excluded_name_wins_over_a_permitted_one() {
    let mut name_constraints = subtrees(0xa0, &[dns("example.com")]);
    name_constraints.extend(subtrees(0xa1, &[dns("www.example.com")]));
    assert_eq!(
        verify("leaf-root.der", &[], &constrained_root(name_constraints)),
        Err(Error::NameConstraintViolation)
    );
}

#[test]
fn a_dns_constraint_with_an_empty_label_is_a_malformed_constraint() {
    assert_eq!(
        verify("leaf-root.der", &[], &permitting(&[dns("example..com")])),
        Err(Error::MalformedNameConstraint)
    );
}

#[test]
fn a_mask_with_a_gap_is_an_invalid_network_mask() {
    let gap = address(&[192, 0, 2, 0, 255, 255, 0, 255]);
    assert_eq!(
        verify("leaf-ip.der", &[], &permitting(&[gap])),
        Err(Error::InvalidNetworkMaskConstraint)
    );
}

#[test]
fn an_address_constraint_of_another_length_is_an_invalid_network_mask() {
    let short = address(&[192, 0, 2, 0, 255]);
    assert_eq!(
        verify("leaf-ip.der", &[], &permitting(&[short])),
        Err(Error::InvalidNetworkMaskConstraint)
    );
}

#[test]
fn an_ipv6_address_is_outside_an_ipv4_subnet() {
    let subnet = address(&[192, 0, 2, 0, 255, 255, 255, 0]);
    assert_eq!(
        verify("leaf-ip.der", &[], &permitting(&[subnet])),
        Err(Error::NameConstraintViolation)
    );
}

#[test]
fn constraints_on_other_name_types_leave_a_name_alone() {
    assert_eq!(
        verify("leaf-names.der", &[], &permitting(&[dns("example.com")])),
        Ok(())
    );
}

#[test]
fn a_uri_constraint_excludes_every_uri_name() {
    assert_eq!(
        verify(
            "leaf-names.der",
            &[],
            &excluding(&[tlv(0x86, b"example.org")])
        ),
        Err(Error::NameConstraintViolation)
    );
}

#[test]
fn a_registered_id_constraint_rejects_a_registered_id_name() {
    assert_eq!(
        verify(
            "leaf-names.der",
            &[],
            &permitting(&[tlv(0x88, &[0x2a, 0x03, 0x04])])
        ),
        Err(Error::NameConstraintViolation)
    );
}

#[test]
fn constraints_followed_by_other_bytes_are_bad_der() {
    let mut name_constraints = subtrees(0xa0, &[dns("example.com")]);
    name_constraints.push(0x00);
    assert_eq!(
        verify("leaf-root.der", &[], &constrained_root(name_constraints)),
        Err(Error::BadDer)
    );
}

#[test]
fn a_subtree_with_a_minimum_is_trailing_data() {
    let subtree = tlv(0x30, &[dns("example.com"), tlv(0x80, &[0x00])].concat());
    assert_eq!(
        verify("leaf-root.der", &[], &constrained_root(tlv(0xa0, &subtree))),
        Err(Error::TrailingData)
    );
}

#[test]
fn name_constraint_comparisons_are_limited() {
    let every_dns_name: Vec<u8> = (0..16_380).flat_map(|_| [0x30, 0x02, 0x82, 0x00]).collect();
    let no_uri: Vec<u8> = (0..16_380).flat_map(|_| [0x30, 0x02, 0x86, 0x00]).collect();
    let name_constraints = [tlv(0xa0, &every_dns_name), tlv(0xa1, &no_uri)].concat();
    let names: Vec<String> = (1..=6)
        .rev()
        .map(|level| format!("deep-{level}.der"))
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    assert_eq!(
        verify(
            "leaf-deep6.der",
            &names,
            &constrained_root(name_constraints)
        ),
        Err(Error::MaximumNameConstraintComparisonsExceeded)
    );
}
