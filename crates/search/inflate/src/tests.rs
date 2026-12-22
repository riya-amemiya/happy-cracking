use std::slice;

use crate::{
    DISTANCE_BASE, DISTANCE_EXTRA, Prefix, deflate, inflate, inflate_pieces, inflate_prefix, zlib,
    zlib_deflate,
};

const REPEATED: [u8; 5] = [0x4B, 0x4C, 0xC4, 0x04, 0x00];
const QUICK: [u8; 56] = [
    0x2B, 0xC9, 0x48, 0x55, 0x28, 0x2C, 0xCD, 0x4C, 0xCE, 0x56, 0x48, 0x2A, 0xCA, 0x2F, 0xCF, 0x53,
    0x48, 0xCB, 0xAF, 0x50, 0xC8, 0x2A, 0xCD, 0x2D, 0x28, 0x56, 0xC8, 0x2F, 0x4B, 0x2D, 0x52, 0x28,
    0x01, 0x4A, 0xE7, 0x24, 0x56, 0x55, 0x2A, 0xA4, 0xE4, 0xA7, 0x2B, 0x24, 0xE6, 0xA5, 0x80, 0x05,
    0x88, 0x56, 0x9F, 0x9E, 0x98, 0x99, 0x07, 0x00,
];
const TALE: [u8; 99] = [
    0x75, 0xCD, 0xC1, 0x09, 0x80, 0x30, 0x10, 0x44, 0xD1, 0x56, 0xB6, 0x00, 0xCB, 0xF0, 0x22, 0xD8,
    0x44, 0xD4, 0x49, 0xB2, 0x18, 0xB3, 0x92, 0x5D, 0x09, 0x76, 0x2F, 0x39, 0x89, 0x10, 0xCF, 0xEF,
    0x0F, 0x33, 0x19, 0x55, 0xA7, 0x64, 0x11, 0xB4, 0x40, 0x8D, 0xC4, 0x93, 0xF1, 0x01, 0x1D, 0x88,
    0x5F, 0xA9, 0x52, 0xFE, 0xC8, 0x05, 0x34, 0xA8, 0xAC, 0x9B, 0x1C, 0x3D, 0xF1, 0x22, 0x89, 0x35,
    0x66, 0xE8, 0x77, 0x88, 0x53, 0xD6, 0xD8, 0x82, 0x05, 0x89, 0xE1, 0xFB, 0xC6, 0x79, 0x2D, 0xD8,
    0xAE, 0xC4, 0x76, 0x7F, 0x02, 0x85, 0x53, 0xC9, 0xAD, 0x98, 0x39, 0x44, 0xFB, 0xB1, 0xD1, 0x95,
    0xBD, 0xFD, 0x3E,
];
const MIXED: [u8; 111] = [
    0x2A, 0xC9, 0x48, 0x55, 0x28, 0x2C, 0xCD, 0x4C, 0xCE, 0x56, 0x48, 0x2A, 0xCA, 0x2F, 0xCF, 0x53,
    0x48, 0xCB, 0xAF, 0x50, 0xC8, 0x2A, 0xCD, 0x2D, 0x28, 0x56, 0xC8, 0x2F, 0x4B, 0x2D, 0x52, 0x28,
    0x81, 0x4B, 0xA7, 0xE4, 0xA7, 0x03, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0x00, 0x1F, 0x00, 0xE0, 0xFF,
    0x73, 0x74, 0x6F, 0x72, 0x65, 0x64, 0x20, 0x62, 0x79, 0x74, 0x65, 0x73, 0x20, 0x63, 0x6F, 0x70,
    0x69, 0x65, 0x64, 0x20, 0x61, 0x73, 0x20, 0x74, 0x68, 0x65, 0x79, 0x20, 0x61, 0x72, 0x65, 0x53,
    0x48, 0xCC, 0x4B, 0x51, 0x28, 0xC9, 0x48, 0x55, 0x28, 0x2C, 0xCD, 0x4C, 0xCE, 0x56, 0x48, 0x2A,
    0xCA, 0x2F, 0xCF, 0x53, 0x48, 0xCB, 0xAF, 0x50, 0x48, 0x4C, 0x4F, 0xCC, 0xCC, 0x03, 0x00,
];
const MIXED_TEXT: &[u8] = b"the quick brown fox jumps over the quick dogstored bytes copied as they are and the quick brown fox again";
const SCANLINES: [u8; 26] = [
    0x08, 0xD7, 0x63, 0x64, 0x60, 0x60, 0x30, 0x62, 0x90, 0x84, 0x23, 0x16, 0x06, 0x23, 0x49, 0x06,
    0x06, 0x04, 0x22, 0x95, 0x0F, 0x00, 0xB0, 0x5E, 0x03, 0xFA,
];
const EMPTY: [u8; 8] = [0x78, 0x9C, 0x03, 0x00, 0x00, 0x00, 0x00, 0x01];
const PERIODS: [u8; 123] = [
    0x4B, 0x4A, 0x1A, 0x05, 0xC4, 0x82, 0xE4, 0xAC, 0x51, 0x48, 0x2C, 0x4C, 0xC9, 0x2E, 0x1A, 0x45,
    0x44, 0xA2, 0xD4, 0x9C, 0xE2, 0xAA, 0x51, 0x4C, 0x1C, 0x4E, 0xCB, 0x2D, 0x49, 0xCC, 0x18, 0x25,
    0x88, 0x22, 0x32, 0xF2, 0xCB, 0x92, 0xB3, 0x0A, 0x2B, 0x46, 0x29, 0x22, 0xA8, 0xCC, 0x82, 0x72,
    0x60, 0x4E, 0xAC, 0x4C, 0x1B, 0xA5, 0x09, 0xD3, 0x50, 0x26, 0x28, 0x89, 0x81, 0xC2, 0x6E, 0x94,
    0x8B, 0x87, 0x5B, 0x58, 0x01, 0x2A, 0xB5, 0xD2, 0xF3, 0x4A, 0x93, 0x20, 0x21, 0x38, 0xCA, 0xC7,
    0xCD, 0xC7, 0x08, 0xB6, 0x51, 0x01, 0x9C, 0x02, 0x38, 0x13, 0x58, 0x25, 0xA2, 0xFC, 0x1F, 0x95,
    0x86, 0x48, 0xA3, 0x2B, 0x1A, 0x95, 0xC7, 0x2D, 0x8F, 0x27, 0x6C, 0x51, 0x6A, 0xCD, 0x51, 0x05,
    0xF9, 0x65, 0xF8, 0x4B, 0x7A, 0xEA, 0xC8, 0x0C, 0x17, 0x3B, 0x00,
];

fn bits(stream: &str) -> Vec<u8> {
    stream
        .bytes()
        .filter(|byte| !byte.is_ascii_whitespace())
        .collect::<Vec<u8>>()
        .chunks(8)
        .map(|chunk| {
            chunk
                .iter()
                .enumerate()
                .fold(0, |byte, (index, &bit)| byte | (bit - b'0') << index)
        })
        .collect()
}

#[test]
fn stored_block_copies_its_bytes() {
    assert_eq!(
        inflate(&[0x01, 0x03, 0x00, 0xFC, 0xFF, b'a', b'b', b'c'], 3).as_deref(),
        Some(&b"abc"[..])
    );
}

#[test]
fn blocks_are_read_until_the_final_one() {
    assert_eq!(
        inflate(
            &[
                0x00, 0x01, 0x00, 0xFE, 0xFF, b'a', 0x01, 0x01, 0x00, 0xFE, 0xFF, b'b'
            ],
            2
        )
        .as_deref(),
        Some(&b"ab"[..])
    );
}

#[test]
fn stored_block_with_a_mismatched_length_check_is_rejected() {
    assert_eq!(inflate(&[0x01, 0x01, 0x00, 0x00, 0x00, b'a'], 1), None);
}

#[test]
fn stored_block_shorter_than_its_length_is_rejected() {
    assert_eq!(inflate(&[0x01, 0x05, 0x00, 0xFA, 0xFF, b'a'], 5), None);
}

#[test]
fn stored_block_with_a_cut_header_is_rejected() {
    assert_eq!(inflate(&[0x01, 0x01], 1), None);
}

#[test]
fn stored_block_larger_than_the_limit_is_rejected() {
    assert_eq!(
        inflate(&[0x01, 0x03, 0x00, 0xFC, 0xFF, b'a', b'b', b'c'], 2),
        None
    );
}

#[test]
fn fixed_block_decodes_a_literal() {
    assert_eq!(inflate(&[0x4B, 0x04, 0x00], 1).as_deref(), Some(&b"a"[..]));
}

#[test]
fn literal_past_the_limit_is_rejected() {
    assert_eq!(inflate(&[0x4B, 0x04, 0x00], 0), None);
}

#[test]
fn match_longer_than_its_distance_repeats_the_copied_bytes() {
    assert_eq!(inflate(&REPEATED, 20), Some(vec![b'a'; 20]));
}

#[test]
fn match_past_the_limit_is_rejected() {
    assert_eq!(inflate(&REPEATED, 10), None);
}

#[test]
fn fixed_block_copies_earlier_text() {
    assert_eq!(
        inflate(&QUICK, 97).as_deref(),
        Some(
            &b"the quick brown fox jumps over the lazy dog and the quick brown fox jumps over the lazy dog again"[..]
        )
    );
}

#[test]
fn dynamic_block_builds_its_own_codes() {
    assert_eq!(
        inflate(&TALE, 228).as_deref(),
        Some(
            &b"It was the best of times, it was the worst of times, it was the age of wisdom, it was the age of foolishness, it was the epoch of belief, it was the epoch of incredulity, it was the season of Light, it was the season of Darkness"[..]
        )
    );
}

#[test]
fn dynamic_block_expands_every_run_length_code() {
    let stream = bits(
        "1 01 00000 00000 0111
         110 110 010 010 000 000 000 000 000 000 000 000 000 110 000 000 000 110
         01 0110101  101  110 00  01 1111111  111 111  111 001  100  00
         100 101 110 111 0",
    );
    assert_eq!(inflate(&stream, 4).as_deref(), Some(&b"abcd"[..]));
}

#[test]
fn reserved_block_type_is_rejected() {
    assert_eq!(inflate(&bits("1 11"), 1), None);
}

#[test]
fn empty_input_is_rejected() {
    assert_eq!(inflate(&[], 1), None);
}

#[test]
fn block_cut_inside_a_code_is_rejected() {
    assert_eq!(inflate(&[0x4B], 1), None);
}

#[test]
fn match_reaching_before_the_output_is_rejected() {
    assert_eq!(inflate(&bits("1 10 0000001 00000"), 3), None);
}

#[test]
fn unassigned_length_code_is_rejected() {
    assert_eq!(inflate(&bits("1 10 11000110"), 3), None);
}

#[test]
fn unassigned_distance_code_is_rejected() {
    assert_eq!(inflate(&bits("1 10 10010001 0000001 11110"), 4), None);
}

#[test]
fn more_literal_codes_than_the_format_allows_are_rejected() {
    assert_eq!(inflate(&bits("1 01 11111 00000 0000"), 1), None);
}

#[test]
fn more_distance_codes_than_the_format_allows_are_rejected() {
    assert_eq!(inflate(&bits("1 01 00000 11111 0000"), 1), None);
}

#[test]
fn oversubscribed_code_lengths_are_rejected() {
    assert_eq!(
        inflate(&bits("1 01 00000 00000 0000 100 100 100 100"), 1),
        None
    );
}

#[test]
fn code_without_an_assigned_symbol_is_rejected() {
    assert_eq!(
        inflate(
            &bits("1 01 00000 00000 0000 000 000 000 100 1111111111111111"),
            1
        ),
        None
    );
}

#[test]
fn repeat_code_without_a_previous_length_is_rejected() {
    assert_eq!(
        inflate(&bits("1 01 00000 00000 0000 100 000 000 100 1 00"), 1),
        None
    );
}

#[test]
fn run_past_the_announced_code_count_is_rejected() {
    assert_eq!(
        inflate(
            &bits("1 01 00000 00000 0000 000 000 100 100 1 1111111 1 1111111"),
            1
        ),
        None
    );
}

#[test]
fn dynamic_block_without_an_end_code_is_rejected() {
    assert_eq!(
        inflate(
            &bits("1 01 00000 00000 0000 000 000 100 100 1 1111111 1 1011011"),
            1
        ),
        None
    );
}

#[test]
fn dynamic_block_reads_codes_longer_than_ten_bits() {
    let stream = bits(
        "1 01 00000 00000 1111
         000 101 101 000 001 001 001 001 001 001 001 001 001 001 001 001 001 001 001
         11111 0110101 1110 1101 1100 1011 1010 1001 1000 0111 0110 0101 0100 0011 0010 0001 0000
         11111 1111111 11110 110 1110 0000
         111111111111110 11111111111110 1111111111110 111111111110 11111111110 1111111110
         111111110 11111110 1111110 111110 11110 1110 110 10 0 111111111111111",
    );
    assert_eq!(
        inflate(&stream, 15).as_deref(),
        Some(&b"abcdefghijklmno"[..])
    );
}

#[test]
fn matches_at_every_distance_repeat_their_period() {
    let expected: Vec<u8> = [1, 2, 3, 4, 5, 7, 8, 15, 16, 17, 31, 32, 33, 100]
        .iter()
        .flat_map(|&period| {
            (0..300).map(move |index| b'a' + ((index % period * 7 + period) % 26) as u8)
        })
        .collect();
    assert_eq!(inflate(&PERIODS, expected.len()), Some(expected));
}

#[test]
fn zlib_stream_yields_the_wrapped_data() {
    let expected = [
        &[1, 0, 0, 0, 50, 0, 25, 50, 0, 25, 50, 0, 25, 50, 0, 25][..],
        &[4, 0, 50, 25, 0, 0, 25, 0, 0, 25, 0, 0, 25, 0, 0, 25].repeat(4),
    ]
    .concat();
    assert_eq!(zlib(&SCANLINES, 80), Some(expected));
}

#[test]
fn zlib_stream_of_no_data_is_accepted() {
    assert_eq!(zlib(&EMPTY, 0), Some(Vec::new()));
}

#[test]
fn zlib_checksum_covers_data_longer_than_one_summing_block() {
    let stream = [
        &[0x78, 0x01, 0x01, 0x70, 0x17, 0x8F, 0xE8][..],
        &[0xFF; 6000],
        &[0xA4, 0x97, 0x59, 0xEA],
    ]
    .concat();
    assert_eq!(zlib(&stream, 6000), Some(vec![0xFF; 6000]));
}

#[test]
fn zlib_stream_cut_inside_its_header_is_rejected() {
    assert_eq!(zlib(&[0x78], 1), None);
}

#[test]
fn zlib_stream_with_another_compression_method_is_rejected() {
    assert_eq!(
        zlib(&[0x79, 0x18, 0x03, 0x00, 0x00, 0x00, 0x00, 0x01], 0),
        None
    );
}

#[test]
fn zlib_stream_with_a_failing_header_check_is_rejected() {
    assert_eq!(
        zlib(&[0x78, 0x9D, 0x03, 0x00, 0x00, 0x00, 0x00, 0x01], 0),
        None
    );
}

#[test]
fn zlib_stream_asking_for_a_preset_dictionary_is_rejected() {
    assert_eq!(
        zlib(&[0x78, 0x20, 0x03, 0x00, 0x00, 0x00, 0x00, 0x01], 0),
        None
    );
}

#[test]
fn zlib_stream_with_broken_data_is_rejected() {
    assert_eq!(zlib(&[0x78, 0x9C, 0x07], 1), None);
}

#[test]
fn zlib_stream_with_a_wrong_checksum_is_rejected() {
    assert_eq!(
        zlib(&[0x78, 0x9C, 0x03, 0x00, 0x00, 0x00, 0x00, 0x02], 0),
        None
    );
}

#[test]
fn zlib_stream_cut_inside_its_checksum_is_rejected() {
    assert_eq!(zlib(&[0x78, 0x9C, 0x03, 0x00, 0x00, 0x00, 0x00], 0), None);
}

#[test]
fn prefix_holding_the_whole_stream_yields_its_output() {
    assert_eq!(
        inflate_prefix(&TALE, 228, 0),
        Prefix::Complete(inflate(&TALE, 228).unwrap_or_default())
    );
}

#[test]
fn prefix_ignores_the_bytes_after_the_final_block() {
    let stream = [&QUICK[..], &[0xFF; 16]].concat();
    assert_eq!(
        inflate_prefix(&stream, 97, 97),
        Prefix::Complete(inflate(&QUICK, 97).unwrap_or_default())
    );
}

#[test]
fn prefix_cut_inside_a_fixed_block_is_truncated() {
    assert_eq!(inflate_prefix(&QUICK[..20], 97, 20), Prefix::Truncated);
}

#[test]
fn prefix_cut_inside_a_dynamic_header_is_truncated() {
    assert_eq!(inflate_prefix(&TALE[..10], 228, 10), Prefix::Truncated);
}

#[test]
fn prefix_cut_inside_a_stored_header_is_truncated() {
    assert_eq!(inflate_prefix(&[0x01, 0x01], 1, 1), Prefix::Truncated);
}

#[test]
fn prefix_cut_inside_a_stored_body_is_truncated() {
    assert_eq!(
        inflate_prefix(&[0x01, 0x05, 0x00, 0xFA, 0xFF, b'a'], 5, 5),
        Prefix::Truncated
    );
}

#[test]
fn prefix_of_no_bytes_is_truncated() {
    assert_eq!(inflate_prefix(&[], 1, 1), Prefix::Truncated);
}

#[test]
fn prefix_with_a_mismatched_stored_length_check_is_invalid() {
    assert_eq!(
        inflate_prefix(&[0x01, 0x01, 0x00, 0x00, 0x00, b'a'], 1, 1),
        Prefix::Invalid
    );
}

#[test]
fn prefix_with_the_reserved_block_type_before_its_end_is_invalid() {
    assert_eq!(
        inflate_prefix(&[0x07, 0, 0, 0, 0, 0, 0, 0, 0], 1, 1),
        Prefix::Invalid
    );
}

#[test]
fn prefix_whose_output_passes_the_limit_before_its_end_is_invalid() {
    assert_eq!(inflate_prefix(&QUICK, 10, 10), Prefix::Invalid);
}

#[test]
fn prefix_output_grows_past_its_size_hint() {
    assert_eq!(
        inflate_prefix(&REPEATED, 20, 1),
        Prefix::Complete(vec![b'a'; 20])
    );
}

#[test]
fn two_pieces_cut_at_any_byte_yield_the_whole_output() {
    for stream in [&QUICK[..], &TALE[..], &MIXED[..]] {
        let whole = inflate(stream, 228);
        for cut in 0..=stream.len() {
            let (left, right) = stream.split_at(cut);
            assert_eq!(inflate_pieces([left, right], 228, 0), whole);
        }
    }
}

#[test]
fn pieces_of_one_byte_yield_the_whole_output() {
    assert_eq!(
        inflate_pieces(MIXED.chunks(1), 105, 105).as_deref(),
        Some(MIXED_TEXT)
    );
}

#[test]
fn empty_pieces_between_the_bytes_are_skipped() {
    let pieces = MIXED
        .iter()
        .flat_map(|byte| [&[][..], slice::from_ref(byte)]);
    assert_eq!(
        inflate_pieces(pieces, 105, 105).as_deref(),
        Some(MIXED_TEXT)
    );
}

#[test]
fn pieces_that_end_before_the_final_block_are_rejected() {
    assert_eq!(
        inflate_pieces([&MIXED[..50], &MIXED[50..80]], 105, 105),
        None
    );
}

#[test]
fn stored_block_spanning_pieces_past_the_limit_is_rejected() {
    assert_eq!(inflate_pieces([&MIXED[..50], &MIXED[50..]], 60, 60), None);
}

fn noise(length: usize, alphabet: &[u8]) -> Vec<u8> {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    (0..length)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            alphabet[(state >> 32) as usize % alphabet.len()]
        })
        .collect()
}

fn every_byte() -> Vec<u8> {
    (0..=u8::MAX).collect()
}

fn assert_restored(data: &[u8]) {
    assert_eq!(inflate(&deflate(data), data.len()).as_deref(), Some(data));
}

#[test]
fn deflating_no_bytes_writes_an_empty_fixed_block() {
    assert_eq!(deflate(&[]), [0x03, 0x00]);
}

#[test]
fn deflating_a_short_text_writes_a_fixed_block() {
    assert_eq!(deflate(b"abc"), [0x4B, 0x4C, 0x4A, 0x06, 0x00]);
}

#[test]
fn deflating_a_run_writes_one_literal_and_one_match() {
    assert_eq!(
        deflate(&[b'a'; 20]),
        bits("1 10 10010001 0001101 00 00000 0000000")
    );
}

#[test]
fn deflating_text_writes_a_dynamic_block() {
    let text = noise(4096, b"etaoin shrdlu");
    let stream = deflate(&text);
    assert_eq!(stream[0] & 7, 5);
    assert!(stream.len() < 2048);
    assert_eq!(inflate(&stream, 4096), Some(text));
}

#[test]
fn deflating_noise_writes_stored_blocks() {
    let data = noise(66_536, &every_byte());
    let stream = deflate(&data);
    assert_eq!(stream[0], 0);
    assert!(stream.len() <= data.len() + 15);
    assert_eq!(inflate(&stream, data.len()), Some(data));
}

#[test]
fn deflating_one_stored_block_ends_the_stream_with_it() {
    let data = noise(1000, &every_byte());
    let stream = deflate(&data);
    assert_eq!(stream[..5], [0x01, 0xE8, 0x03, 0x17, 0xFC]);
    assert_eq!(stream[5..], data);
}

#[test]
fn deflating_more_tokens_than_one_block_holds_writes_more_blocks() {
    let data = noise(200_000, b"0123456789abcdef");
    let stream = deflate(&data);
    assert_eq!(stream[0] & 7, 4);
    assert_eq!(inflate(&stream, data.len()), Some(data));
}

#[test]
fn deflated_matches_of_every_length_are_restored() {
    let source = noise(300, &every_byte());
    for length in 3..=300 {
        assert_restored(&[&source[..], b"|", &source[..length], b"|"].concat());
    }
}

#[test]
fn deflated_matches_at_every_distance_code_are_restored() {
    for (&base, &extra) in DISTANCE_BASE.iter().zip(&DISTANCE_EXTRA) {
        for distance in [usize::from(base), usize::from(base) + (1 << extra) - 1] {
            assert_restored(&noise(distance, &every_byte()).repeat(2));
        }
    }
}

#[test]
fn match_reaches_back_at_most_the_whole_window() {
    let word = noise(200, &every_byte());
    let near = [&word[..], &vec![0; 32768 - 200], &word[..]].concat();
    let far = [&word[..], &vec![0; 32769 - 200], &word[..]].concat();
    assert_restored(&near);
    assert_restored(&far);
    assert!(deflate(&near).len() + 150 < deflate(&far).len());
}

#[test]
fn longer_match_one_byte_later_is_taken() {
    let data = b"abcde bcdefghijk abcdefghijk";
    let plain = b"abcde bcdefghijk ABCDEFGHIJK";
    assert_restored(data);
    assert!(deflate(data).len() + 7 < deflate(plain).len());
}

#[test]
fn deflated_codes_stay_within_fifteen_bits() {
    let mut weights = vec![1, 1];
    while weights.len() < 21 {
        weights.push(weights[weights.len() - 1] + weights[weights.len() - 2]);
    }
    let mut left: Vec<(u8, usize)> = (0..).zip(weights).collect();
    let mut data = Vec::new();
    while left.iter().any(|&(_, count)| count > 0) {
        for (byte, count) in &mut left {
            let taken = count.div_ceil(64);
            *count -= taken;
            data.extend(noise(taken, &[*byte]));
        }
    }
    assert_restored(&data);
}

#[test]
fn deflated_alphabets_with_gaps_of_every_run_code_are_restored() {
    for gaps in [
        &[0, 1, 2, 3][..],
        &[0, 2, 4, 6, 8],
        &[0, 4, 14, 25, 100, 239],
        &[200, 201, 202, 203, 204, 205, 206, 207, 208, 209, 210, 211],
    ] {
        assert_restored(&noise(3000, gaps));
    }
}

#[test]
fn deflated_zlib_stream_holds_the_header_and_the_checksum() {
    assert_eq!(
        zlib_deflate(&[]),
        [0x78, 0x9C, 0x03, 0x00, 0x00, 0x00, 0x00, 0x01]
    );
}

#[test]
fn deflated_zlib_stream_is_restored() {
    let data = noise(100_000, b"zlib wrapper");
    assert_eq!(zlib(&zlib_deflate(&data), data.len()), Some(data));
}
