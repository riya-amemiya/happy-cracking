mod common;
mod edit;
mod encode;

use common::fixture;
use edit::rebuild;
use encode::tlv;
use hc_x509::{Certificate, Error, ServerName};

fn presented(name: &[u8], reference: &str) -> Result<(), Error> {
    let extension = tlv(
        0x30,
        &[
            tlv(0x06, &[0x55, 0x1d, 0x11]),
            tlv(0x04, &tlv(0x30, &tlv(0x82, name))),
        ]
        .concat(),
    );
    let leaf = rebuild(fixture("leaf-root.der"), |fields| {
        fields[7] = tlv(0xa3, &tlv(0x30, &extension));
    });
    Certificate::parse(&leaf)
        .unwrap()
        .verify_name(&ServerName::parse(reference).unwrap())
}

fn is_dns(name: &str) -> bool {
    matches!(ServerName::parse(name), Some(ServerName::Dns(_)))
}

#[test]
fn a_wildcard_matches_one_leftmost_label() {
    assert_eq!(presented(b"*.example.com", "www.example.com"), Ok(()));
}

#[test]
fn a_wildcard_does_not_match_two_labels() {
    assert_eq!(
        presented(b"*.example.com", "a.www.example.com"),
        Err(Error::CertNotValidForName)
    );
}

#[test]
fn a_wildcard_does_not_match_the_domain_itself() {
    assert_eq!(
        presented(b"*.example.com", "example.com"),
        Err(Error::CertNotValidForName)
    );
}

#[test]
fn a_wildcard_matches_without_case() {
    assert_eq!(presented(b"*.EXAMPLE.com", "www.example.COM"), Ok(()));
}

#[test]
fn a_wildcard_over_fewer_than_three_labels_matches_nothing() {
    assert_eq!(
        presented(b"*.com", "example.com"),
        Err(Error::CertNotValidForName)
    );
}

#[test]
fn a_partial_label_wildcard_matches_nothing() {
    assert_eq!(
        presented(b"w*.example.com", "www.example.com"),
        Err(Error::CertNotValidForName)
    );
}

#[test]
fn a_wildcard_below_the_leftmost_label_matches_nothing() {
    assert_eq!(
        presented(b"www.*.com", "www.example.com"),
        Err(Error::CertNotValidForName)
    );
}

#[test]
fn a_presented_name_with_an_underscore_matches() {
    assert_eq!(presented(b"_flag.example.com", "_flag.example.com"), Ok(()));
}

#[test]
fn a_label_of_63_bytes_matches() {
    let name = format!("{}.com", "a".repeat(63));
    assert_eq!(presented(name.as_bytes(), &name), Ok(()));
}

#[test]
fn a_reference_name_of_253_bytes_is_a_dns_name() {
    let name = format!("{}com", "a.".repeat(125));
    assert_eq!(name.len(), 253);
    assert!(is_dns(&name));
}

#[test]
fn a_reference_name_of_254_bytes_is_rejected() {
    let name = format!("ab.{}com", "a.".repeat(124));
    assert_eq!(name.len(), 254);
    assert_eq!(ServerName::parse(&name), None);
}

#[test]
fn a_label_of_64_bytes_is_rejected() {
    assert_eq!(ServerName::parse(&format!("{}.com", "a".repeat(64))), None);
}

#[test]
fn an_all_numeric_last_label_is_rejected() {
    assert_eq!(ServerName::parse("example.123"), None);
}

#[test]
fn a_hexadecimal_last_label_is_rejected() {
    assert_eq!(ServerName::parse("example.0x1f"), None);
}

#[test]
fn a_last_label_that_is_not_hexadecimal_after_0x_is_a_dns_name() {
    assert!(is_dns("example.0xg"));
}

#[test]
fn a_numeric_label_before_the_last_is_a_dns_name() {
    assert!(is_dns("123.example.com"));
}

#[test]
fn a_label_ending_in_a_hyphen_is_rejected() {
    assert_eq!(ServerName::parse("example-.com"), None);
}

#[test]
fn a_label_starting_with_a_hyphen_is_rejected() {
    assert_eq!(ServerName::parse("-example.com"), None);
}

#[test]
fn an_empty_label_is_rejected() {
    assert_eq!(ServerName::parse("example..com"), None);
}

#[test]
fn two_trailing_dots_are_rejected() {
    assert_eq!(ServerName::parse("example.com.."), None);
}
