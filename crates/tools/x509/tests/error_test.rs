use hc_x509::{Certificate, Error};

#[test]
fn an_error_displays_its_variant_name() {
    assert_eq!(Error::CertExpired.to_string(), "CertExpired");
}

#[test]
fn an_error_is_a_standard_error_without_a_source() {
    let error: Box<dyn std::error::Error> = Box::new(Error::UnknownIssuer);
    assert!(error.source().is_none());
}

#[test]
fn an_error_is_copied_and_compared_by_value() {
    let error = Error::BadDer;
    let copy = error;
    assert_eq!(error, copy);
}

#[test]
fn a_failed_parse_returns_an_error_that_displays_its_name() {
    let error = Certificate::parse(b"flag{x509}").err().unwrap();
    assert_eq!(error.to_string(), "TrailingData");
}
