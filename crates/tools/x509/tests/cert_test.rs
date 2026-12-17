mod common;
mod edit;
mod encode;

use std::path::Path;

use common::fixture;
use edit::rebuild;
use encode::tlv;
use hc_x509::{Certificate, Error};

const KEY_USAGE: [u8; 3] = [0x55, 0x1d, 0x0f];
const SUBJECT_ALT_NAME: [u8; 3] = [0x55, 0x1d, 0x11];
const CERTIFICATE_POLICIES: [u8; 3] = [0x55, 0x1d, 0x20];
const SCT_LIST: [u8; 10] = [0x2b, 0x06, 0x01, 0x04, 0x01, 0xd6, 0x79, 0x02, 0x04, 0x02];

fn parse(der: &[u8]) -> Option<Error> {
    Certificate::parse(der).err()
}

fn edited(edit: impl FnOnce(&mut Vec<Vec<u8>>)) -> Option<Error> {
    parse(&rebuild(fixture("leaf-root.der"), edit))
}

fn extension(oid: &[u8], critical: bool, value: &[u8]) -> Vec<u8> {
    let flag: &[u8] = if critical { &[0x01, 0x01, 0xff] } else { &[] };
    tlv(
        0x30,
        &[tlv(0x06, oid), flag.to_vec(), tlv(0x04, value)].concat(),
    )
}

fn with_extensions(extensions: &[Vec<u8>]) -> Option<Error> {
    let list = tlv(0xa3, &tlv(0x30, &extensions.concat()));
    edited(|fields| fields[7] = list)
}

fn names() -> Vec<u8> {
    tlv(0x30, &tlv(0x82, b"example.com"))
}

#[test]
fn every_test_certificate_except_the_two_built_to_fail_parses() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    for entry in std::fs::read_dir(data).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap();
        let built_to_fail = name == "leaf-v1.der" || name == "leaf-critical.der";
        if path.extension().is_some_and(|extension| extension == "der") && !built_to_fail {
            assert_eq!(parse(fixture(name)), None, "{name}");
        }
    }
}

#[test]
fn a_version_1_certificate_is_unsupported() {
    assert_eq!(
        parse(fixture("leaf-v1.der")),
        Some(Error::UnsupportedCertVersion)
    );
}

#[test]
fn a_version_2_certificate_is_unsupported() {
    assert_eq!(
        edited(|fields| fields[0] = tlv(0xa0, &[0x02, 0x01, 0x01])),
        Some(Error::UnsupportedCertVersion)
    );
}

#[test]
fn a_version_4_certificate_is_unsupported() {
    assert_eq!(
        edited(|fields| fields[0] = tlv(0xa0, &[0x02, 0x01, 0x03])),
        Some(Error::UnsupportedCertVersion)
    );
}

#[test]
fn a_version_with_trailing_bytes_is_unsupported() {
    assert_eq!(
        edited(|fields| fields[0] = tlv(0xa0, &[0x02, 0x01, 0x02, 0x00])),
        Some(Error::UnsupportedCertVersion)
    );
}

#[test]
fn a_serial_number_of_any_length_is_accepted() {
    assert_eq!(edited(|fields| fields[1] = tlv(0x02, &[0x7f; 40])), None);
}

#[test]
fn a_serial_number_that_is_not_an_integer_is_bad_der() {
    assert_eq!(
        edited(|fields| fields[1] = tlv(0x04, &[0x01])),
        Some(Error::BadDer)
    );
}

#[test]
fn an_inner_signature_algorithm_unlike_the_outer_one_is_a_mismatch() {
    let sha384 = tlv(
        0x30,
        &tlv(0x06, &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x03]),
    );
    assert_eq!(
        edited(|fields| fields[2] = sha384),
        Some(Error::SignatureAlgorithmMismatch)
    );
}

#[test]
fn an_unknown_critical_extension_is_unsupported() {
    assert_eq!(
        parse(fixture("leaf-critical.der")),
        Some(Error::UnsupportedCriticalExtension)
    );
}

#[test]
fn an_unknown_noncritical_extension_is_ignored() {
    assert_eq!(parse(fixture("leaf-noncritical.der")), None);
}

#[test]
fn a_critical_certificate_policies_extension_is_unsupported() {
    assert_eq!(
        with_extensions(&[extension(&CERTIFICATE_POLICIES, true, &[0x30, 0x00])]),
        Some(Error::UnsupportedCriticalExtension)
    );
}

#[test]
fn a_repeated_subject_alternative_name_is_an_invalid_extension_value() {
    let names = extension(&SUBJECT_ALT_NAME, false, &names());
    assert_eq!(
        with_extensions(&[names.clone(), names]),
        Some(Error::ExtensionValueInvalid)
    );
}

#[test]
fn a_repeated_extension_is_found_before_its_value_is_read() {
    assert_eq!(
        with_extensions(&[
            extension(&SUBJECT_ALT_NAME, false, &names()),
            extension(&SUBJECT_ALT_NAME, false, &[0x04, 0x00]),
        ]),
        Some(Error::ExtensionValueInvalid)
    );
}

#[test]
fn a_repeated_key_usage_is_an_invalid_extension_value() {
    let key_usage = extension(&KEY_USAGE, true, &[0x03, 0x02, 0x05, 0xa0]);
    assert_eq!(
        with_extensions(&[key_usage.clone(), key_usage]),
        Some(Error::ExtensionValueInvalid)
    );
}

#[test]
fn a_repeated_transparency_list_is_an_invalid_extension_value() {
    let list = extension(&SCT_LIST, false, &[0x04, 0x00]);
    assert_eq!(
        with_extensions(&[list.clone(), list]),
        Some(Error::ExtensionValueInvalid)
    );
}

#[test]
fn a_transparency_list_outside_an_octet_string_is_bad_der() {
    assert_eq!(
        with_extensions(&[extension(&SCT_LIST, false, &[0x30, 0x00])]),
        Some(Error::BadDer)
    );
}

#[test]
fn a_known_extension_that_is_not_a_sequence_is_bad_der() {
    assert_eq!(
        with_extensions(&[extension(&SUBJECT_ALT_NAME, false, &[0x04, 0x00])]),
        Some(Error::BadDer)
    );
}

#[test]
fn a_key_usage_value_is_not_read() {
    assert_eq!(with_extensions(&[extension(&KEY_USAGE, true, b"zz")]), None);
}

#[test]
fn an_empty_extension_list_is_accepted() {
    assert_eq!(with_extensions(&[]), None);
}

#[test]
fn a_certificate_without_extensions_is_accepted() {
    assert_eq!(edited(|fields| fields.truncate(7)), None);
}

#[test]
fn an_empty_extensions_field_is_trailing_data() {
    assert_eq!(
        edited(|fields| fields[7] = vec![0xa3, 0x00]),
        Some(Error::TrailingData)
    );
}

#[test]
fn a_field_after_the_extensions_is_trailing_data() {
    assert_eq!(
        edited(|fields| fields.push(vec![0x05, 0x00])),
        Some(Error::TrailingData)
    );
}

#[test]
fn a_unique_identifier_before_the_extensions_is_trailing_data() {
    assert_eq!(
        edited(|fields| fields.insert(7, vec![0x81, 0x01, 0x00])),
        Some(Error::TrailingData)
    );
}
