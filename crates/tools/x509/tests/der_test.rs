mod chain;
mod common;
mod edit;
mod encode;

use chain::{NOW, anchor};
use common::fixture;
use edit::rebuild;
use encode::tlv;
use hc_x509::{Anchor, Certificate, Error};

fn parse(der: &[u8]) -> Option<Error> {
    Certificate::parse(der).err()
}

fn with_serial(serial: &[u8]) -> Vec<u8> {
    rebuild(fixture("leaf-root.der"), |fields| {
        fields[1] = serial.to_vec();
    })
}

fn with_critical_flag(flag: &[u8]) -> Vec<u8> {
    let extension = tlv(
        0x30,
        &[
            tlv(0x06, &[0x2a, 0x03]),
            flag.to_vec(),
            tlv(0x04, &[0x05, 0x00]),
        ]
        .concat(),
    );
    rebuild(fixture("leaf-root.der"), |fields| {
        fields[7] = tlv(0xa3, &tlv(0x30, &extension));
    })
}

fn with_path_length(path_length: &[u8]) -> Result<(), Error> {
    let extension = tlv(
        0x30,
        &[
            tlv(0x06, &[0x55, 0x1d, 0x13]),
            tlv(0x04, &tlv(0x30, path_length)),
        ]
        .concat(),
    );
    let der = rebuild(fixture("leaf-root.der"), |fields| {
        fields[7] = tlv(0xa3, &tlv(0x30, &extension));
    });
    Certificate::parse(&der)
        .unwrap()
        .verify_for_server(&[], &[], NOW)
}

#[test]
fn an_empty_input_is_trailing_data() {
    assert_eq!(parse(&[]), Some(Error::TrailingData));
}

#[test]
fn bytes_after_the_certificate_are_trailing_data() {
    let der = [fixture("leaf-root.der"), &[0x00]].concat();
    assert_eq!(parse(&der), Some(Error::TrailingData));
}

#[test]
fn a_truncated_certificate_is_trailing_data() {
    let der = fixture("leaf-root.der");
    assert_eq!(parse(&der[..der.len() - 1]), Some(Error::TrailingData));
}

#[test]
fn a_high_tag_number_is_bad_der() {
    assert_eq!(
        parse(&with_serial(&[0x1f, 0x01, 0x00])),
        Some(Error::BadDer)
    );
}

#[test]
fn a_one_byte_long_form_length_below_128_is_bad_der() {
    assert_eq!(
        parse(&with_serial(&[0x02, 0x81, 0x01, 0x07])),
        Some(Error::BadDer)
    );
}

#[test]
fn a_one_byte_long_form_length_of_128_is_read() {
    assert_eq!(parse(&with_serial(&tlv(0x02, &[0x01; 128]))), None);
}

#[test]
fn a_two_byte_length_below_256_is_bad_der() {
    let serial = [&[0x02, 0x82, 0x00, 0xff][..], &[0x01; 255]].concat();
    assert_eq!(parse(&with_serial(&serial)), Some(Error::BadDer));
}

#[test]
fn a_two_byte_length_of_256_is_read() {
    assert_eq!(parse(&with_serial(&tlv(0x02, &[0x01; 256]))), None);
}

#[test]
fn a_length_of_65535_is_bad_der() {
    assert_eq!(
        parse(&with_serial(&[0x02, 0x82, 0xff, 0xff])),
        Some(Error::BadDer)
    );
}

#[test]
fn a_three_byte_length_is_bad_der() {
    assert_eq!(
        parse(&with_serial(&[0x02, 0x83, 0x01, 0x00, 0x00])),
        Some(Error::BadDer)
    );
}

#[test]
fn an_indefinite_length_is_bad_der() {
    assert_eq!(
        parse(&with_serial(&[0x02, 0x80, 0x07, 0x00, 0x00])),
        Some(Error::BadDer)
    );
}

#[test]
fn a_boolean_of_ff_is_true() {
    assert_eq!(
        parse(&with_critical_flag(&[0x01, 0x01, 0xff])),
        Some(Error::UnsupportedCriticalExtension)
    );
}

#[test]
fn a_boolean_of_00_is_false() {
    assert_eq!(parse(&with_critical_flag(&[0x01, 0x01, 0x00])), None);
}

#[test]
fn an_absent_boolean_is_false() {
    assert_eq!(parse(&with_critical_flag(&[])), None);
}

#[test]
fn a_boolean_of_01_is_bad_der() {
    assert_eq!(
        parse(&with_critical_flag(&[0x01, 0x01, 0x01])),
        Some(Error::BadDer)
    );
}

#[test]
fn an_empty_boolean_is_bad_der() {
    assert_eq!(
        parse(&with_critical_flag(&[0x01, 0x00])),
        Some(Error::BadDer)
    );
}

#[test]
fn a_boolean_of_two_bytes_is_trailing_data() {
    assert_eq!(
        parse(&with_critical_flag(&[0x01, 0x02, 0xff, 0xff])),
        Some(Error::TrailingData)
    );
}

#[test]
fn a_path_length_of_zero_is_read() {
    assert_eq!(
        with_path_length(&[0x02, 0x01, 0x00]),
        Err(Error::UnknownIssuer)
    );
}

#[test]
fn a_path_length_of_255_is_read() {
    assert_eq!(
        with_path_length(&[0x02, 0x02, 0x00, 0xff]),
        Err(Error::UnknownIssuer)
    );
}

#[test]
fn a_path_length_above_255_is_bad_der() {
    assert_eq!(
        with_path_length(&[0x02, 0x02, 0x01, 0x00]),
        Err(Error::BadDer)
    );
}

#[test]
fn a_negative_path_length_is_bad_der() {
    assert_eq!(with_path_length(&[0x02, 0x01, 0xff]), Err(Error::BadDer));
}

#[test]
fn a_path_length_with_a_redundant_leading_zero_is_bad_der() {
    assert_eq!(
        with_path_length(&[0x02, 0x02, 0x00, 0x01]),
        Err(Error::BadDer)
    );
}

#[test]
fn an_empty_path_length_is_bad_der() {
    assert_eq!(with_path_length(&[0x02, 0x00]), Err(Error::BadDer));
}

#[test]
fn a_key_bit_string_with_unused_bits_is_bad_der() {
    let root = anchor("root.der");
    let mut key = root.subject_public_key_info.to_vec();
    let unused_bits = key.len() - 66;
    key[unused_bits] = 1;
    let anchors = [Anchor {
        subject_public_key_info: key.leak(),
        ..root
    }];
    let certificate = Certificate::parse(fixture("leaf-root.der")).unwrap();
    assert_eq!(
        certificate.verify_for_server(&[], &anchors, NOW),
        Err(Error::BadDer)
    );
}
