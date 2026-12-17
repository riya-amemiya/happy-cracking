use std::collections::HashSet;
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;

use hc_bigint::BigUint;

fn hex(text: &str) -> BigUint {
    BigUint::from_str_radix(text, 16).unwrap()
}

fn two_to_the_128() -> BigUint {
    let bytes: [u8; 17] = std::array::from_fn(|i| u8::from(i == 0));
    BigUint::from_bytes_be(&bytes)
}

fn two_to_the_128_plus_5() -> BigUint {
    BigUint::from_bytes_be(&[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5])
}

#[test]
fn zero_constant_is_zero() {
    assert!(BigUint::ZERO.is_zero());
    assert_eq!(BigUint::ZERO, BigUint::from(0u8));
    assert_eq!(BigUint::ZERO, BigUint::default());
}

#[test]
fn one_constant_is_one() {
    assert!(!BigUint::ONE.is_zero());
    assert_eq!(BigUint::ONE, BigUint::from(1u64));
}

#[test]
fn every_primitive_width_gives_the_same_value() {
    let expected = BigUint::from(200u8);
    assert_eq!(BigUint::from(200u16), expected);
    assert_eq!(BigUint::from(200u32), expected);
    assert_eq!(BigUint::from(200u64), expected);
    assert_eq!(BigUint::from(200u128), expected);
    assert_eq!(BigUint::from(200usize), expected);
}

#[test]
fn zero_converts_to_every_width() {
    assert_eq!(u8::try_from(&BigUint::ZERO).unwrap(), 0);
    assert_eq!(u16::try_from(&BigUint::ZERO).unwrap(), 0);
    assert_eq!(u32::try_from(&BigUint::ZERO).unwrap(), 0);
    assert_eq!(u64::try_from(&BigUint::ZERO).unwrap(), 0);
    assert_eq!(u128::try_from(&BigUint::ZERO).unwrap(), 0);
    assert_eq!(usize::try_from(&BigUint::ZERO).unwrap(), 0);
}

#[test]
fn narrow_widths_convert_up_to_their_maximum() {
    assert_eq!(u8::try_from(&BigUint::from(u8::MAX)).unwrap(), u8::MAX);
    assert_eq!(u16::try_from(&BigUint::from(u16::MAX)).unwrap(), u16::MAX);
    assert_eq!(u32::try_from(&BigUint::from(u32::MAX)).unwrap(), u32::MAX);
    assert_eq!(
        usize::try_from(&BigUint::from(usize::MAX)).unwrap(),
        usize::MAX
    );
}

#[test]
fn narrow_widths_refuse_one_past_their_maximum() {
    assert!(u8::try_from(&BigUint::from(256u16)).is_err());
    assert!(u16::try_from(&BigUint::from(65_536u32)).is_err());
    assert!(u32::try_from(&BigUint::from(1u64 << 32)).is_err());
    assert!(usize::try_from(&(BigUint::from(usize::MAX) + BigUint::ONE)).is_err());
}

#[test]
fn u64_max_converts_back_to_u64() {
    assert_eq!(u64::try_from(&BigUint::from(u64::MAX)).unwrap(), u64::MAX);
}

#[test]
fn two_to_the_64_does_not_fit_in_u64() {
    let value = BigUint::from(1u128 << 64);
    assert!(u64::try_from(&value).is_err());
    assert_eq!(u128::try_from(&value).unwrap(), 1u128 << 64);
}

#[test]
fn u128_max_converts_back_to_u128() {
    assert_eq!(
        u128::try_from(&BigUint::from(u128::MAX)).unwrap(),
        u128::MAX
    );
}

#[test]
fn two_to_the_128_does_not_fit_in_u128() {
    assert!(u128::try_from(&two_to_the_128()).is_err());
    assert!(u64::try_from(&two_to_the_128()).is_err());
}

#[test]
fn try_from_takes_owned_values() {
    assert_eq!(u32::try_from(BigUint::from(7u8)).unwrap(), 7);
    assert_eq!(u128::try_from(BigUint::from(u128::MAX)).unwrap(), u128::MAX);
    assert!(u8::try_from(BigUint::from(300u16)).is_err());
    assert!(u128::try_from(two_to_the_128()).is_err());
}

#[test]
fn try_from_error_names_the_out_of_range_conversion() {
    let error = u8::try_from(&BigUint::from(256u16)).unwrap_err();
    assert_eq!(
        error.to_string(),
        "out of range conversion regarding big integer attempted"
    );
}

#[test]
fn try_from_error_is_a_std_error() {
    let error: Box<dyn std::error::Error> = Box::new(u128::try_from(two_to_the_128()).unwrap_err());
    assert_eq!(
        error.to_string(),
        "out of range conversion regarding big integer attempted"
    );
}

#[test]
fn from_bytes_be_reads_the_most_significant_byte_first() {
    assert_eq!(
        BigUint::from_bytes_be(&[0x01, 0x02, 0x03]),
        BigUint::from(0x0001_0203u32)
    );
}

#[test]
fn from_bytes_le_reads_the_least_significant_byte_first() {
    assert_eq!(
        BigUint::from_bytes_le(&[0x01, 0x02, 0x03]),
        BigUint::from(0x0003_0201u32)
    );
}

#[test]
fn from_bytes_of_empty_input_is_zero() {
    assert!(BigUint::from_bytes_be(&[]).is_zero());
    assert!(BigUint::from_bytes_le(&[]).is_zero());
}

#[test]
fn from_bytes_of_only_zero_bytes_is_zero() {
    assert!(BigUint::from_bytes_be(&[0; 20]).is_zero());
    assert!(BigUint::from_bytes_le(&[0; 20]).is_zero());
}

#[test]
fn to_bytes_of_zero_is_one_zero_byte() {
    assert_eq!(BigUint::ZERO.to_bytes_be(), vec![0]);
    assert_eq!(BigUint::ZERO.to_bytes_le(), vec![0]);
}

#[test]
fn from_bytes_be_skips_leading_zero_bytes() {
    let value = BigUint::from_bytes_be(&[0, 0, 0, 0x12, 0x34]);
    assert_eq!(value, BigUint::from(0x1234u16));
    assert_eq!(value.to_bytes_be(), vec![0x12, 0x34]);
}

#[test]
fn from_bytes_be_skips_leading_zero_limbs() {
    let bytes: Vec<u8> = [0u8; 24].into_iter().chain([0x0a, 0x0b]).collect();
    assert_eq!(
        BigUint::from_bytes_be(&bytes).to_bytes_be(),
        vec![0x0a, 0x0b]
    );
}

#[test]
fn from_bytes_le_skips_trailing_zero_bytes() {
    let value = BigUint::from_bytes_le(&[0x34, 0x12, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(value, BigUint::from(0x1234u16));
    assert_eq!(value.to_bytes_le(), vec![0x34, 0x12]);
}

#[test]
fn bytes_round_trip_across_limb_boundaries() {
    for length in [1u8, 7, 8, 9, 15, 16, 17, 24, 25, 33, 64, 65] {
        let bytes: Vec<u8> = (1..=length).map(|i| i.wrapping_mul(37) | 1).collect();
        assert_eq!(
            BigUint::from_bytes_be(&bytes).to_bytes_be(),
            bytes,
            "big-endian length {length}"
        );
        assert_eq!(
            BigUint::from_bytes_le(&bytes).to_bytes_le(),
            bytes,
            "little-endian length {length}"
        );
    }
}

#[test]
fn to_bytes_le_is_the_reverse_of_to_bytes_be() {
    let value = BigUint::from_bytes_be(b"flag{little_and_big_endian}");
    let reversed: Vec<u8> = value.to_bytes_be().into_iter().rev().collect();
    assert_eq!(value.to_bytes_le(), reversed);
}

#[test]
fn bytes_of_a_flag_round_trip() {
    let value = BigUint::from_bytes_be(b"flag{bigint}");
    assert_eq!(value.to_bytes_be(), b"flag{bigint}".to_vec());
}

#[test]
fn from_bytes_be_agrees_with_from_u128() {
    let number = 0x0123_4567_89ab_cdef_fedc_ba98_7654_3210_u128;
    assert_eq!(
        BigUint::from_bytes_be(&number.to_be_bytes()),
        BigUint::from(number)
    );
    assert_eq!(
        BigUint::from_bytes_le(&number.to_le_bytes()),
        BigUint::from(number)
    );
    assert_eq!(
        BigUint::from(number).to_bytes_be(),
        number.to_be_bytes().to_vec()
    );
}

#[test]
fn bits_of_zero_is_zero() {
    assert_eq!(BigUint::ZERO.bits(), 0);
}

#[test]
fn bits_counts_up_to_the_highest_set_bit() {
    assert_eq!(BigUint::ONE.bits(), 1);
    assert_eq!(BigUint::from(255u8).bits(), 8);
    assert_eq!(BigUint::from(256u16).bits(), 9);
    assert_eq!(BigUint::from(u64::MAX).bits(), 64);
    assert_eq!(BigUint::from(1u128 << 64).bits(), 65);
    assert_eq!(BigUint::from(u128::MAX).bits(), 128);
    assert_eq!(two_to_the_128().bits(), 129);
}

#[test]
fn bit_reads_each_position_across_limbs() {
    let value = hex("200000000000000018000000000000001");
    for position in [0, 63, 64, 129] {
        assert!(value.bit(position), "bit {position}");
    }
    for position in [1, 62, 65, 127, 128, 130, 1000] {
        assert!(!value.bit(position), "bit {position}");
    }
}

#[test]
fn bit_of_zero_is_clear_everywhere() {
    for position in [0, 1, 63, 64, 1000] {
        assert!(!BigUint::ZERO.bit(position), "bit {position}");
    }
}

#[test]
fn trailing_zeros_of_zero_is_none() {
    assert_eq!(BigUint::ZERO.trailing_zeros(), None);
}

#[test]
fn trailing_zeros_counts_the_low_zero_bits() {
    assert_eq!(BigUint::ONE.trailing_zeros(), Some(0));
    assert_eq!(BigUint::from(8u8).trailing_zeros(), Some(3));
    assert_eq!(BigUint::from(1u64 << 63).trailing_zeros(), Some(63));
}

#[test]
fn trailing_zeros_counts_across_empty_limbs() {
    assert_eq!(BigUint::from(1u128 << 64).trailing_zeros(), Some(64));
    assert_eq!(BigUint::from(3u128 << 64).trailing_zeros(), Some(64));
    assert_eq!(two_to_the_128().trailing_zeros(), Some(128));
    assert_eq!(
        hex("400000000000000000000000000000000").trailing_zeros(),
        Some(130)
    );
}

#[test]
fn is_zero_is_false_for_nonzero_values() {
    assert!(!BigUint::from(u128::MAX).is_zero());
    assert!(!two_to_the_128().is_zero());
    assert!(!BigUint::from_bytes_le(&[0, 0, 0, 0, 0, 0, 0, 0, 1]).is_zero());
}

#[test]
fn more_limbs_order_above_fewer_limbs() {
    assert!(BigUint::from(u64::MAX) < BigUint::from(1u128 << 64));
    assert!(BigUint::from(u128::MAX) < two_to_the_128());
    assert!(two_to_the_128() > BigUint::from(u128::MAX));
}

#[test]
fn equal_lengths_order_by_the_high_limbs_first() {
    let high = BigUint::from(2u128 << 64);
    let low = BigUint::from((1u128 << 64) | u128::from(u64::MAX));
    assert!(high > low);
    assert!(hex("200000000000000000000000000000000") > hex("1ffffffffffffffffffffffffffffffff"));
}

#[test]
fn ordering_agrees_with_u128_ordering() {
    let numbers = [
        0u128,
        1,
        u128::from(u64::MAX),
        1 << 64,
        u128::MAX - 1,
        u128::MAX,
    ];
    for a in numbers {
        for b in numbers {
            assert_eq!(
                BigUint::from(a).cmp(&BigUint::from(b)),
                a.cmp(&b),
                "{a} against {b}"
            );
        }
    }
}

#[test]
fn values_built_in_different_ways_are_equal() {
    let from_bytes = two_to_the_128_plus_5();
    let from_arithmetic = BigUint::from(u128::MAX) + BigUint::from(6u8);
    let from_text: BigUint = "340282366920938463463374607431768211461".parse().unwrap();
    let from_le = BigUint::from_bytes_le(&[5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0]);
    assert_eq!(from_bytes, from_arithmetic);
    assert_eq!(from_bytes, from_text);
    assert_eq!(from_bytes, from_le);
}

#[test]
fn equal_values_hash_equally() {
    let state = RandomState::new();
    let from_bytes = two_to_the_128_plus_5();
    let from_arithmetic = BigUint::from(u128::MAX) + BigUint::from(6u8);
    let from_text: BigUint = "340282366920938463463374607431768211461".parse().unwrap();
    assert_eq!(
        state.hash_one(&from_bytes),
        state.hash_one(&from_arithmetic)
    );
    assert_eq!(state.hash_one(&from_bytes), state.hash_one(&from_text));
}

#[test]
fn a_value_that_shrank_hashes_like_its_short_form() {
    let state = RandomState::new();
    let shrunk = two_to_the_128_plus_5() - BigUint::from(u128::MAX);
    assert_eq!(shrunk, BigUint::from(6u8));
    assert_eq!(state.hash_one(&shrunk), state.hash_one(BigUint::from(6u8)));
}

#[test]
fn equal_values_are_one_key_of_a_hash_set() {
    let keys: HashSet<BigUint> = [
        two_to_the_128_plus_5(),
        BigUint::from(u128::MAX) + BigUint::from(6u8),
        BigUint::from(6u8),
        two_to_the_128_plus_5() - BigUint::from(u128::MAX),
    ]
    .into_iter()
    .collect();
    assert_eq!(keys.len(), 2);
}

#[test]
fn a_value_takes_the_size_of_a_vec() {
    assert_eq!(size_of::<BigUint>(), size_of::<Vec<u64>>());
}

#[test]
fn a_two_limb_value_hashes_like_the_same_value_shrunk_from_three_limbs() {
    let state = RandomState::new();
    let shrunk = two_to_the_128_plus_5() - BigUint::from(6u8);
    assert_eq!(shrunk, BigUint::from(u128::MAX));
    assert_eq!(
        state.hash_one(&shrunk),
        state.hash_one(BigUint::from(u128::MAX))
    );
}
