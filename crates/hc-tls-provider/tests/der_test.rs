use hc_tls_provider::der::{INTEGER, Reader, SEQUENCE, sequence};

#[test]
fn reads_short_form() {
    let data = [INTEGER, 0x02, 0x01, 0x02, 0xff];
    let mut reader = Reader::new(&data);
    assert_eq!(reader.read(INTEGER), Some(&[0x01, 0x02][..]));
    assert!(!reader.is_empty());
}

#[test]
fn reads_long_form() {
    let data: Vec<u8> = [SEQUENCE, 0x81, 0x80]
        .into_iter()
        .chain(std::iter::repeat_n(0xaa, 0x80))
        .collect();
    let mut reader = Reader::new(&data);
    assert_eq!(reader.read(SEQUENCE).map(<[u8]>::len), Some(0x80));
    assert!(reader.is_empty());
}

#[test]
fn reads_two_byte_length() {
    let data: Vec<u8> = [SEQUENCE, 0x82, 0x01, 0x00]
        .into_iter()
        .chain(std::iter::repeat_n(0, 0x100))
        .collect();
    assert_eq!(
        Reader::new(&data).read(SEQUENCE).map(<[u8]>::len),
        Some(0x100)
    );
}

#[test]
fn rejects_wrong_tag() {
    assert_eq!(Reader::new(&[INTEGER, 0x00]).read(SEQUENCE), None);
}

#[test]
fn rejects_empty_input() {
    assert_eq!(Reader::new(&[]).read(SEQUENCE), None);
    assert_eq!(Reader::new(&[SEQUENCE]).read(SEQUENCE), None);
}

#[test]
fn rejects_non_minimal_length() {
    assert_eq!(
        Reader::new(&[SEQUENCE, 0x81, 0x05, 0, 0, 0, 0, 0]).read(SEQUENCE),
        None
    );
    let data: Vec<u8> = [SEQUENCE, 0x82, 0x00, 0x80]
        .into_iter()
        .chain(std::iter::repeat_n(0, 0x80))
        .collect();
    assert_eq!(Reader::new(&data).read(SEQUENCE), None);
    let data: Vec<u8> = [SEQUENCE, 0x82, 0x00, 0xff]
        .into_iter()
        .chain(std::iter::repeat_n(0, 0xff))
        .collect();
    assert_eq!(Reader::new(&data).read(SEQUENCE), None);
}

#[test]
fn rejects_indefinite_and_oversized_length_forms() {
    assert_eq!(
        Reader::new(&[SEQUENCE, 0x80, 0x00, 0x00]).read(SEQUENCE),
        None
    );
    assert_eq!(
        Reader::new(&[SEQUENCE, 0x84, 0x01, 0x00, 0x00, 0x00]).read(SEQUENCE),
        None
    );
}

#[test]
fn rejects_truncated_length_and_contents() {
    assert_eq!(Reader::new(&[SEQUENCE, 0x82, 0x01]).read(SEQUENCE), None);
    assert_eq!(Reader::new(&[SEQUENCE, 0x03, 0x00]).read(SEQUENCE), None);
}

#[test]
fn positive_integer_without_padding() {
    assert_eq!(
        Reader::new(&[INTEGER, 0x01, 0x7f]).read_positive_integer(),
        Some(&[0x7f][..])
    );
}

#[test]
fn positive_integer_with_required_padding() {
    assert_eq!(
        Reader::new(&[INTEGER, 0x02, 0x00, 0x80]).read_positive_integer(),
        Some(&[0x80][..])
    );
}

#[test]
fn positive_integer_rejects_unneeded_padding() {
    assert_eq!(
        Reader::new(&[INTEGER, 0x02, 0x00, 0x7f]).read_positive_integer(),
        None
    );
}

#[test]
fn positive_integer_rejects_zero_negative_and_empty() {
    assert_eq!(
        Reader::new(&[INTEGER, 0x01, 0x00]).read_positive_integer(),
        None
    );
    assert_eq!(
        Reader::new(&[INTEGER, 0x01, 0x80]).read_positive_integer(),
        None
    );
    assert_eq!(Reader::new(&[INTEGER, 0x00]).read_positive_integer(), None);
}

#[test]
fn positive_integer_rejects_other_tag() {
    assert_eq!(
        Reader::new(&[SEQUENCE, 0x01, 0x01]).read_positive_integer(),
        None
    );
}

#[test]
fn sequence_returns_inner_reader() {
    let mut inner = sequence(&[SEQUENCE, 0x03, INTEGER, 0x01, 0x05]).unwrap();
    assert_eq!(inner.read_positive_integer(), Some(&[0x05][..]));
    assert!(inner.is_empty());
}

#[test]
fn sequence_rejects_trailing_data() {
    assert!(sequence(&[SEQUENCE, 0x00, 0x00]).is_none());
}

#[test]
fn sequence_rejects_other_tag() {
    assert!(sequence(&[INTEGER, 0x01, 0x01]).is_none());
}
