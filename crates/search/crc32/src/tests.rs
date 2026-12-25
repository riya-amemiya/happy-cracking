use crate::{LANE, LANES, checksum, fold_byte, fold_chunk8};

fn sample(len: usize) -> Vec<u8> {
    (0..len)
        .map(|index| (index.wrapping_mul(2_654_435_761) >> 13) as u8)
        .collect()
}

fn bytewise(data: &[u8]) -> u32 {
    !data
        .iter()
        .fold(u32::MAX, |crc, &byte| fold_byte(crc, byte))
}

#[test]
fn empty_input_has_the_checksum_zero() {
    assert_eq!(checksum(b""), 0);
}

#[test]
fn check_value_of_the_catalogue_matches() {
    assert_eq!(checksum(b"123456789"), 0xCBF4_3926);
}

#[test]
fn flag_checksum_matches_zlib() {
    assert_eq!(checksum(b"flag{crc32}"), 0xA66C_2572);
}

#[test]
fn folding_bytes_gives_the_check_value() {
    assert_eq!(bytewise(b"123456789"), 0xCBF4_3926);
}

#[test]
fn folding_a_chunk_equals_folding_its_bytes() {
    let chunk = *b"flag{8b}";
    assert_eq!(
        fold_chunk8(0x1234_5678, chunk),
        chunk
            .iter()
            .fold(0x1234_5678, |crc, &byte| fold_byte(crc, byte))
    );
}

#[test]
fn every_short_length_equals_folding_bytes() {
    let data = sample(64);
    for len in 0..=data.len() {
        assert_eq!(
            checksum(&data[..len]),
            bytewise(&data[..len]),
            "length {len}"
        );
    }
}

#[test]
fn lengths_around_the_lane_blocks_equal_folding_bytes() {
    let block = LANE * LANES;
    let data = sample(3 * block + 13);
    for len in [
        LANE,
        block - 1,
        block,
        block + 1,
        block + 12,
        2 * block,
        data.len(),
    ] {
        assert_eq!(
            checksum(&data[..len]),
            bytewise(&data[..len]),
            "length {len}"
        );
    }
}

#[test]
fn a_changed_byte_in_each_lane_changes_the_checksum() {
    let data = sample(LANE * LANES);
    let whole = checksum(&data);
    for lane in 0..LANES {
        let mut changed = data.clone();
        changed[lane * LANE] ^= 1;
        assert_ne!(checksum(&changed), whole, "lane {lane}");
    }
}
