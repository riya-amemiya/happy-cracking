use crate::{Error, decode, decode_url_safe, encode, encode_url_safe};

#[test]
fn empty_input_encodes_to_nothing() {
    assert_eq!(encode(b""), b"");
    assert_eq!(encode_url_safe(b""), b"");
}

#[test]
fn three_bytes_encode_to_four_characters() {
    assert_eq!(encode(b"foo"), b"Zm9v");
}

#[test]
fn one_trailing_byte_takes_two_padding_characters() {
    assert_eq!(encode(b"f"), b"Zg==");
}

#[test]
fn two_trailing_bytes_take_one_padding_character() {
    assert_eq!(encode(b"fo"), b"Zm8=");
}

#[test]
fn several_groups_encode_in_order() {
    assert_eq!(encode(b"flag{b64}"), b"ZmxhZ3tiNjR9");
    assert_eq!(encode(b"Hello, World!"), b"SGVsbG8sIFdvcmxkIQ==");
}

#[test]
fn highest_values_encode_to_plus_and_slash() {
    assert_eq!(encode(&[0xFB, 0xFF, 0xBF]), b"+/+/");
}

#[test]
fn url_safe_encoding_writes_minus_and_underscore_without_padding() {
    assert_eq!(encode_url_safe(&[0xFB, 0xFF]), b"-_8");
    assert_eq!(encode_url_safe(b"flag{x}"), b"ZmxhZ3t4fQ");
    assert_eq!(encode_url_safe(b"foo"), b"Zm9v");
}

#[test]
fn empty_input_decodes_to_nothing() {
    assert_eq!(decode(b""), Ok(Vec::new()));
    assert_eq!(decode_url_safe(b""), Ok(Vec::new()));
}

#[test]
fn four_characters_decode_to_three_bytes() {
    assert_eq!(decode(b"Zm9v"), Ok(b"foo".to_vec()));
}

#[test]
fn padding_characters_leave_one_or_two_bytes() {
    assert_eq!(decode(b"Zg=="), Ok(b"f".to_vec()));
    assert_eq!(decode(b"Zm8="), Ok(b"fo".to_vec()));
}

#[test]
fn trailing_characters_without_padding_leave_one_or_two_bytes() {
    assert_eq!(decode(b"Zg"), Ok(b"f".to_vec()));
    assert_eq!(decode(b"Zm8"), Ok(b"fo".to_vec()));
}

#[test]
fn several_groups_decode_in_order() {
    assert_eq!(
        decode(b"SGVsbG8sIFdvcmxkIQ=="),
        Ok(b"Hello, World!".to_vec())
    );
}

#[test]
fn plus_and_slash_carry_the_two_highest_values() {
    assert_eq!(decode(b"+/+/"), Ok(vec![0xFB, 0xFF, 0xBF]));
}

#[test]
fn url_safe_decoding_reads_minus_and_underscore() {
    assert_eq!(decode_url_safe(b"-_8"), Ok(vec![0xFB, 0xFF]));
    assert_eq!(decode_url_safe(b"ZmxhZ3t4fQ"), Ok(b"flag{x}".to_vec()));
}

#[test]
fn character_outside_the_alphabet_is_rejected() {
    assert_eq!(decode(b"Zm9!"), Err(Error::Byte(b'!')));
    assert_eq!(decode(b"Zm9vYm\xC3"), Err(Error::Byte(0xC3)));
}

#[test]
fn first_character_outside_the_alphabet_is_reported() {
    assert_eq!(decode(b"Zm9vY*F?"), Err(Error::Byte(b'*')));
}

#[test]
fn url_safe_decoding_rejects_plus_and_slash() {
    assert_eq!(decode_url_safe(b"+/8"), Err(Error::Byte(b'+')));
    assert_eq!(decode_url_safe(b"-/8"), Err(Error::Byte(b'/')));
}

#[test]
fn standard_decoding_rejects_minus_and_underscore() {
    assert_eq!(decode(b"-_8"), Err(Error::Byte(b'-')));
}

#[test]
fn single_trailing_character_is_rejected() {
    assert_eq!(decode(b"Zm9vY"), Err(Error::Length));
    assert_eq!(decode_url_safe(b"ZmxhZ"), Err(Error::Length));
}

#[test]
fn padding_inside_the_text_is_rejected() {
    assert_eq!(decode(b"Zg==Zg=="), Err(Error::Padding));
    assert_eq!(decode(b"SG=sbG8="), Err(Error::Padding));
}

#[test]
fn padding_alone_is_rejected() {
    assert_eq!(decode(b"===="), Err(Error::Padding));
}

#[test]
fn url_safe_decoding_rejects_padding() {
    assert_eq!(decode_url_safe(b"ZmxhZ3t4fQ=="), Err(Error::Padding));
}

#[test]
fn nonzero_bits_after_the_last_byte_are_rejected() {
    assert_eq!(decode(b"Zh=="), Err(Error::TrailingBits));
    assert_eq!(decode(b"Zm9="), Err(Error::TrailingBits));
    assert_eq!(decode_url_safe(b"ZmxhZ3t4fR"), Err(Error::TrailingBits));
}

#[test]
fn character_outside_the_alphabet_is_reported_before_trailing_bits() {
    assert_eq!(decode(b"Z!"), Err(Error::Byte(b'!')));
}

#[test]
fn every_length_and_byte_round_trips() {
    let bytes: Vec<u8> = (0..=255).chain((0..=255).rev()).collect();
    for length in 0..bytes.len() {
        let bytes = &bytes[..length];
        assert_eq!(decode(&encode(bytes)).as_deref(), Ok(bytes));
        assert_eq!(
            decode_url_safe(&encode_url_safe(bytes)).as_deref(),
            Ok(bytes)
        );
    }
}

#[test]
fn unpadded_text_decodes_like_padded_text() {
    let bytes = "\u{3053}\u{3093}\u{306B}\u{3061}\u{306F}".as_bytes();
    let padded = encode(bytes);
    let unpadded: Vec<u8> = padded.iter().copied().filter(|&b| b != b'=').collect();
    assert_eq!(decode(&unpadded).as_deref(), Ok(bytes));
}

#[test]
fn errors_name_what_is_wrong() {
    assert_eq!(Error::Byte(b'!').to_string(), "invalid Base64 character: !");
    assert_eq!(Error::Padding.to_string(), "invalid Base64 padding");
    assert_eq!(Error::Length.to_string(), "invalid Base64 length");
    assert_eq!(
        Error::TrailingBits.to_string(),
        "invalid Base64 trailing bits"
    );
}
