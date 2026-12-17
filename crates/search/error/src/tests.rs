use std::borrow::Cow;
use std::char::ParseCharError;
use std::io;
use std::num::{ParseFloatError, ParseIntError};
use std::str::Utf8Error;
use std::string::FromUtf8Error;

use super::{Context, Error, Message, Result};

fn checked(code: u8) -> Result<u8> {
    if code > 5 {
        crate::bail!("refused {code}");
    }
    Ok(code)
}

fn missing() -> Result<u8> {
    Err(io::Error::new(io::ErrorKind::NotFound, "no such file").into())
}

fn whole(text: &str) -> Result<u8> {
    Ok(text.parse::<u8>()?)
}

fn fraction(text: &str) -> Result<f64> {
    Ok(text.parse::<f64>()?)
}

fn letter(text: &str) -> Result<char> {
    Ok(text.parse::<char>()?)
}

fn owned(bytes: Vec<u8>) -> Result<String> {
    Ok(String::from_utf8(bytes)?)
}

fn borrowed(bytes: Vec<u8>) -> Result<usize> {
    Ok(String::from_utf8(bytes)
        .map_err(|error| error.utf8_error())?
        .len())
}

#[test]
fn bail_returns_an_error_that_displays_its_message() {
    assert_eq!(checked(7).unwrap_err().to_string(), "refused 7");
}

#[test]
fn a_message_without_arguments_is_kept_without_a_copy() {
    let error = crate::err!("refused");
    assert!(matches!(
        error.downcast_ref::<Message>(),
        Some(Message(Cow::Borrowed("refused")))
    ));
}

#[test]
fn an_error_is_one_pointer_wide() {
    assert_eq!(size_of::<Error>(), size_of::<usize>());
}

#[test]
fn a_result_without_a_value_is_one_pointer_wide() {
    assert_eq!(size_of::<Result<()>>(), size_of::<usize>());
}

#[test]
fn context_becomes_the_message_and_keeps_the_reason_as_the_root_cause() {
    let error = checked(7).context("outer").unwrap_err();
    assert_eq!(error.to_string(), "outer");
    assert_eq!(error.root_cause().to_string(), "refused 7");
}

#[test]
fn the_alternate_form_joins_every_context_and_the_reason_with_colons() {
    let error = checked(7).context("inner").context("outer").unwrap_err();
    assert_eq!(format!("{error:#}"), "outer: inner: refused 7");
}

#[test]
fn the_last_of_three_contexts_is_the_message() {
    let error = checked(7)
        .context("inner")
        .context("middle")
        .context("outer")
        .unwrap_err();
    assert_eq!(error.to_string(), "outer");
}

#[test]
fn context_on_an_error_puts_the_message_over_its_reason() {
    let error = checked(7).unwrap_err().context("outer");
    assert_eq!(format!("{error:#}"), "outer: refused 7");
}

#[test]
fn debug_of_an_error_without_a_context_is_its_message() {
    assert_eq!(format!("{:?}", checked(7).unwrap_err()), "refused 7");
}

#[test]
fn debug_lists_one_cause_without_a_number() {
    let error = checked(7).context("outer").unwrap_err();
    assert_eq!(format!("{error:?}"), "outer\n\nCaused by:\n    refused 7");
}

#[test]
fn debug_numbers_several_causes_from_the_outside_in() {
    let error = checked(7).context("inner").context("outer").unwrap_err();
    assert_eq!(
        format!("{error:?}"),
        "outer\n\nCaused by:\n    0: inner\n    1: refused 7"
    );
}

#[test]
fn debug_indents_the_later_lines_of_a_cause() {
    let error = Err::<u8, Error>(crate::err!("first\nsecond"))
        .context("outer")
        .unwrap_err();
    assert_eq!(
        format!("{error:?}"),
        "outer\n\nCaused by:\n    first\n    second"
    );
}

#[test]
fn a_converted_error_is_reached_through_downcast_ref_under_a_context() {
    let error = missing().context("outer").unwrap_err();
    assert_eq!(
        error.downcast_ref::<io::Error>().map(io::Error::kind),
        Some(io::ErrorKind::NotFound)
    );
}

#[test]
fn a_converted_integer_error_keeps_its_type_and_its_message() {
    let error = whole("x").unwrap_err();
    assert!(error.downcast_ref::<ParseIntError>().is_some());
    assert_eq!(error.to_string(), "invalid digit found in string");
}

#[test]
fn a_converted_float_error_keeps_its_type_and_its_message() {
    let error = fraction("x").unwrap_err();
    assert!(error.downcast_ref::<ParseFloatError>().is_some());
    assert_eq!(error.to_string(), "invalid float literal");
}

#[test]
fn a_converted_utf8_error_keeps_its_type_and_the_valid_length() {
    let error = borrowed(vec![b'a', 0xff]).unwrap_err();
    assert_eq!(
        error
            .downcast_ref::<Utf8Error>()
            .map(Utf8Error::valid_up_to),
        Some(1)
    );
}

#[test]
fn a_converted_string_error_keeps_its_type_and_its_bytes() {
    let error = owned(vec![b'a', 0xff]).unwrap_err();
    assert_eq!(
        error
            .downcast_ref::<FromUtf8Error>()
            .map(FromUtf8Error::as_bytes),
        Some([b'a', 0xff].as_slice())
    );
}

#[test]
fn a_converted_error_of_any_other_type_keeps_its_type_and_its_message() {
    let error = letter("ab").unwrap_err();
    assert!(error.downcast_ref::<ParseCharError>().is_some());
    assert_eq!(error.to_string(), "too many characters in string");
}

#[test]
fn the_root_cause_of_a_converted_error_is_the_error_it_wraps() {
    let inner = io::Error::new(io::ErrorKind::InvalidData, "bad header");
    let error = Error::from(io::Error::other(inner));
    assert_eq!(error.root_cause().to_string(), "bad header");
}

#[test]
fn downcast_ref_of_another_type_is_none() {
    assert!(
        checked(7)
            .unwrap_err()
            .downcast_ref::<io::Error>()
            .is_none()
    );
}

#[test]
fn context_turns_none_into_an_error_with_that_message() {
    let error = None::<u8>.context("absent").unwrap_err();
    assert_eq!(error.to_string(), "absent");
}

#[test]
fn context_keeps_the_value_of_some() {
    assert_eq!(Some(3).context("absent").unwrap(), 3);
}

#[test]
fn context_keeps_the_value_of_ok() {
    assert_eq!(checked(3).context("outer").unwrap(), 3);
}

#[test]
fn with_context_builds_its_message_only_for_a_failure() {
    let value = checked(3)
        .with_context(|| -> String { unreachable!() })
        .unwrap();
    assert_eq!(value, 3);
}

#[test]
fn with_context_puts_its_message_over_the_reason() {
    let step = 2;
    let error = checked(7)
        .with_context(|| format!("step {step}"))
        .unwrap_err();
    assert_eq!(format!("{error:#}"), "step 2: refused 7");
}

#[test]
fn with_context_turns_none_into_an_error_with_its_message() {
    let error = None::<u8>.with_context(|| "absent").unwrap_err();
    assert_eq!(error.to_string(), "absent");
}

#[test]
fn with_context_keeps_the_value_of_some() {
    assert_eq!(Some(3).with_context(|| "absent").unwrap(), 3);
}
