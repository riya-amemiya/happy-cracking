mod common;
mod edit;
mod encode;

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use common::fixture;
use edit::rebuild;
use encode::tlv;
use hc_x509::{Certificate, Error, ServerName};

fn verify_name(certificate: &[u8], name: &str) -> Result<(), Error> {
    Certificate::parse(certificate)
        .unwrap()
        .verify_name(&ServerName::parse(name).unwrap())
}

fn with_names(names: &[Vec<u8>]) -> Vec<u8> {
    let extension = tlv(
        0x30,
        &[
            tlv(0x06, &[0x55, 0x1d, 0x11]),
            tlv(0x04, &tlv(0x30, &names.concat())),
        ]
        .concat(),
    );
    rebuild(fixture("leaf-root.der"), |fields| {
        fields[7] = tlv(0xa3, &tlv(0x30, &extension));
    })
}

#[test]
fn a_dns_name_parses_as_a_dns_server_name() {
    assert_eq!(
        ServerName::parse("example.com"),
        Some(ServerName::Dns("example.com".to_owned()))
    );
}

#[test]
fn a_trailing_dot_is_dropped_from_a_dns_server_name() {
    assert_eq!(
        ServerName::parse("example.com."),
        Some(ServerName::Dns("example.com".to_owned()))
    );
}

#[test]
fn an_ipv4_address_parses_as_an_address() {
    assert_eq!(
        ServerName::parse("192.0.2.1"),
        Some(ServerName::Ip(IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1))))
    );
}

#[test]
fn an_ipv6_address_parses_as_an_address() {
    assert_eq!(
        ServerName::parse("2001:db8::1"),
        Some(ServerName::Ip(IpAddr::V6(Ipv6Addr::new(
            0x2001, 0xdb8, 0, 0, 0, 0, 0, 1
        ))))
    );
}

#[test]
fn an_ipv6_address_with_an_ipv4_tail_parses_as_an_address() {
    assert_eq!(
        ServerName::parse("::ffff:192.0.2.1"),
        Some(ServerName::Ip(IpAddr::V6(Ipv6Addr::new(
            0, 0, 0, 0, 0, 0xffff, 0xc000, 0x0201
        ))))
    );
}

#[test]
fn an_ipv4_address_with_a_leading_zero_is_rejected() {
    assert_eq!(ServerName::parse("192.0.2.01"), None);
}

#[test]
fn an_empty_name_is_rejected() {
    assert_eq!(ServerName::parse(""), None);
}

#[test]
fn a_name_with_a_space_is_rejected() {
    assert_eq!(ServerName::parse("exa mple.com"), None);
}

#[test]
fn a_wildcard_is_rejected_as_a_server_name() {
    assert_eq!(ServerName::parse("*.example.com"), None);
}

#[test]
fn a_name_in_the_subject_alternative_names_is_valid() {
    assert_eq!(
        verify_name(fixture("leaf-root.der"), "www.example.com"),
        Ok(())
    );
}

#[test]
fn names_are_compared_without_case() {
    assert_eq!(
        verify_name(fixture("leaf-root.der"), "WWW.EXAMPLE.COM"),
        Ok(())
    );
}

#[test]
fn a_reference_with_a_trailing_dot_is_valid() {
    assert_eq!(
        verify_name(fixture("leaf-root.der"), "example.com."),
        Ok(())
    );
}

#[test]
fn another_name_is_not_valid() {
    assert_eq!(
        verify_name(fixture("leaf-root.der"), "example.org"),
        Err(Error::CertNotValidForName)
    );
}

#[test]
fn the_common_name_is_not_read() {
    assert_eq!(
        verify_name(fixture("leaf-cn-only.der"), "example.com"),
        Err(Error::CertNotValidForName)
    );
}

#[test]
fn an_ipv4_address_matches_an_address_entry() {
    assert_eq!(verify_name(fixture("leaf-ip.der"), "192.0.2.1"), Ok(()));
}

#[test]
fn an_ipv6_address_matches_an_address_entry() {
    assert_eq!(verify_name(fixture("leaf-ip.der"), "2001:db8::1"), Ok(()));
}

#[test]
fn an_address_does_not_match_a_dns_entry() {
    let leaf = with_names(&[tlv(0x82, b"192.0.2.1")]);
    assert_eq!(
        verify_name(&leaf, "192.0.2.1"),
        Err(Error::CertNotValidForName)
    );
}

#[test]
fn a_dns_name_does_not_match_an_address_entry() {
    assert_eq!(
        verify_name(fixture("leaf-ip.der"), "example.com"),
        Err(Error::CertNotValidForName)
    );
}

#[test]
fn other_name_types_are_passed_over() {
    assert_eq!(
        verify_name(fixture("leaf-names.der"), "example.com"),
        Ok(())
    );
}

#[test]
fn a_malformed_dns_entry_is_passed_over() {
    let leaf = with_names(&[tlv(0x82, b"exa mple.com"), tlv(0x82, b"example.com")]);
    assert_eq!(verify_name(&leaf, "example.com"), Ok(()));
}

#[test]
fn an_entry_of_an_unknown_type_is_bad_der() {
    let leaf = with_names(&[tlv(0x89, b"x"), tlv(0x82, b"example.com")]);
    assert_eq!(verify_name(&leaf, "example.com"), Err(Error::BadDer));
}

#[test]
fn a_match_before_an_entry_of_an_unknown_type_is_valid() {
    let leaf = with_names(&[tlv(0x82, b"example.com"), tlv(0x89, b"x")]);
    assert_eq!(verify_name(&leaf, "example.com"), Ok(()));
}

#[test]
fn an_address_of_five_bytes_matches_no_address() {
    let leaf = with_names(&[tlv(0x87, &[192, 0, 2, 1, 0])]);
    assert_eq!(
        verify_name(&leaf, "192.0.2.1"),
        Err(Error::CertNotValidForName)
    );
}
