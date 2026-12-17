mod chain;
mod common;
mod edit;
mod encode;

use chain::{NOW, anchor};
use common::fixture;
use edit::rebuild;
use encode::tlv;
use hc_x509::{Certificate, Error};

const LEAF_NOT_BEFORE: u64 = 1_735_689_600;
const LEAF_NOT_AFTER: u64 = 1_798_761_600;

fn verify(name: &str, now: u64) -> Result<(), Error> {
    Certificate::parse(fixture(name))
        .unwrap()
        .verify_for_server(&[], &[anchor("root.der")], now)
}

fn utc(text: &str) -> Vec<u8> {
    tlv(0x17, text.as_bytes())
}

fn generalized(text: &str) -> Vec<u8> {
    tlv(0x18, text.as_bytes())
}

fn with_validity(times: &[Vec<u8>], now: u64) -> Result<(), Error> {
    let validity = tlv(0x30, &times.concat());
    let der = rebuild(fixture("leaf-root.der"), |fields| fields[4] = validity);
    Certificate::parse(&der)
        .unwrap()
        .verify_for_server(&[], &[], now)
}

#[test]
fn a_certificate_is_valid_from_the_second_of_its_not_before() {
    assert_eq!(verify("leaf-root.der", LEAF_NOT_BEFORE), Ok(()));
}

#[test]
fn a_certificate_is_not_yet_valid_one_second_before_its_not_before() {
    assert_eq!(
        verify("leaf-root.der", LEAF_NOT_BEFORE - 1),
        Err(Error::CertNotValidYet)
    );
}

#[test]
fn a_certificate_is_valid_through_the_second_of_its_not_after() {
    assert_eq!(verify("leaf-root.der", LEAF_NOT_AFTER), Ok(()));
}

#[test]
fn a_certificate_has_expired_one_second_after_its_not_after() {
    assert_eq!(
        verify("leaf-root.der", LEAF_NOT_AFTER + 1),
        Err(Error::CertExpired)
    );
}

#[test]
fn an_expired_certificate_is_rejected() {
    assert_eq!(verify("leaf-expired.der", NOW), Err(Error::CertExpired));
}

#[test]
fn a_certificate_from_the_future_is_rejected() {
    assert_eq!(
        verify("leaf-not-yet-valid.der", NOW),
        Err(Error::CertNotValidYet)
    );
}

#[test]
fn a_validity_that_ends_before_it_starts_is_invalid() {
    assert_eq!(
        verify("leaf-backwards.der", NOW),
        Err(Error::InvalidCertValidity)
    );
}

#[test]
fn a_generalized_time_not_after_is_valid_through_its_second() {
    assert_eq!(verify("leaf-generalized.der", 2_682_374_400), Ok(()));
}

#[test]
fn a_generalized_time_not_after_expires_one_second_later() {
    assert_eq!(
        verify("leaf-generalized.der", 2_682_374_401),
        Err(Error::CertExpired)
    );
}

#[test]
fn a_two_digit_year_of_49_is_2049() {
    assert_eq!(
        with_validity(&[utc("250101000000Z"), utc("491231235959Z")], 2_524_608_000),
        Err(Error::CertExpired)
    );
}

#[test]
fn a_two_digit_year_of_50_is_1950_which_is_bad_der_time() {
    assert_eq!(
        with_validity(&[utc("500101000000Z"), utc("270101000000Z")], NOW),
        Err(Error::BadDerTime)
    );
}

#[test]
fn a_two_digit_year_of_70_is_1970() {
    assert_eq!(
        with_validity(&[utc("700101000000Z"), utc("270101000000Z")], 0),
        Err(Error::UnknownIssuer)
    );
}

#[test]
fn a_year_before_1970_is_bad_der_time() {
    assert_eq!(
        with_validity(&[generalized("19691231235959Z"), utc("270101000000Z")], NOW),
        Err(Error::BadDerTime)
    );
}

#[test]
fn february_29_is_read_in_a_leap_year() {
    assert_eq!(
        with_validity(&[utc("240229000000Z"), utc("270101000000Z")], NOW),
        Err(Error::UnknownIssuer)
    );
}

#[test]
fn february_29_is_bad_der_time_in_a_common_year() {
    assert_eq!(
        with_validity(&[utc("230229000000Z"), utc("270101000000Z")], NOW),
        Err(Error::BadDerTime)
    );
}

#[test]
fn february_29_is_bad_der_time_in_a_century_year_not_divisible_by_400() {
    assert_eq!(
        with_validity(&[utc("250101000000Z"), generalized("21000229000000Z")], NOW),
        Err(Error::BadDerTime)
    );
}

#[test]
fn february_29_is_read_in_the_year_2000() {
    assert_eq!(
        with_validity(&[utc("000229000000Z"), utc("270101000000Z")], NOW),
        Err(Error::UnknownIssuer)
    );
}

#[test]
fn april_31_is_bad_der_time() {
    assert_eq!(
        with_validity(&[utc("250431000000Z"), utc("270101000000Z")], NOW),
        Err(Error::BadDerTime)
    );
}

#[test]
fn month_13_is_bad_der_time() {
    assert_eq!(
        with_validity(&[utc("251301000000Z"), utc("270101000000Z")], NOW),
        Err(Error::BadDerTime)
    );
}

#[test]
fn hour_24_is_bad_der_time() {
    assert_eq!(
        with_validity(&[utc("250101240000Z"), utc("270101000000Z")], NOW),
        Err(Error::BadDerTime)
    );
}

#[test]
fn second_60_is_bad_der_time() {
    assert_eq!(
        with_validity(&[utc("250101000060Z"), utc("270101000000Z")], NOW),
        Err(Error::BadDerTime)
    );
}

#[test]
fn a_time_without_its_z_is_bad_der_time() {
    assert_eq!(
        with_validity(&[utc("250101000000"), utc("270101000000Z")], NOW),
        Err(Error::BadDerTime)
    );
}

#[test]
fn fractional_seconds_are_bad_der_time() {
    assert_eq!(
        with_validity(
            &[generalized("20250101000000.000Z"), utc("270101000000Z")],
            NOW
        ),
        Err(Error::BadDerTime)
    );
}

#[test]
fn a_letter_in_place_of_a_digit_is_bad_der_time() {
    assert_eq!(
        with_validity(&[utc("25010100000aZ"), utc("270101000000Z")], NOW),
        Err(Error::BadDerTime)
    );
}

#[test]
fn bytes_after_the_z_are_trailing_data() {
    assert_eq!(
        with_validity(&[utc("250101000000ZZ"), utc("270101000000Z")], NOW),
        Err(Error::TrailingData)
    );
}

#[test]
fn a_time_with_another_tag_is_trailing_data() {
    assert_eq!(
        with_validity(&[tlv(0x13, b"250101000000Z"), utc("270101000000Z")], NOW),
        Err(Error::TrailingData)
    );
}

#[test]
fn a_validity_with_a_third_time_is_bad_der() {
    let times = [
        utc("250101000000Z"),
        utc("270101000000Z"),
        utc("270101000000Z"),
    ];
    assert_eq!(with_validity(&times, NOW), Err(Error::BadDer));
}

#[test]
fn an_expired_validity_with_a_third_time_is_expired() {
    let times = [
        utc("250101000000Z"),
        utc("270101000000Z"),
        utc("270101000000Z"),
    ];
    assert_eq!(
        with_validity(&times, LEAF_NOT_AFTER + 1),
        Err(Error::CertExpired)
    );
}

#[test]
fn an_expired_intermediate_rejects_the_chain() {
    let validity = tlv(0x30, &[utc("200101000000Z"), utc("210101000000Z")].concat());
    let upper = rebuild(fixture("int-a.der"), |fields| fields[4] = validity);
    let certificate = Certificate::parse(fixture("leaf-two.der")).unwrap();
    assert_eq!(
        certificate.verify_for_server(&[fixture("int-b.der"), &upper], &[anchor("root.der")], NOW),
        Err(Error::CertExpired)
    );
}
