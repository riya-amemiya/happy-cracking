use hc_bigint::BigUint;

const TWO_64: &str = "18446744073709551616";
const TWO_128: &str = "340282366920938463463374607431768211456";
const TWO_200_PLUS_12345: &str = "1606938044258990275541962092341162602522202993782792835313721";

const EMPTY_MESSAGE: &str = "cannot parse integer from empty string";
const INVALID_MESSAGE: &str = "invalid digit found in string";

fn big(text: &str) -> BigUint {
    text.parse().unwrap()
}

#[test]
fn display_of_zero_is_a_single_digit() {
    assert_eq!(BigUint::ZERO.to_string(), "0");
}

#[test]
fn display_writes_a_small_value_in_decimal() {
    assert_eq!(BigUint::from(12_345u32).to_string(), "12345");
}

#[test]
fn display_writes_two_to_the_64() {
    assert_eq!(BigUint::from(1u128 << 64).to_string(), TWO_64);
}

#[test]
fn display_writes_two_to_the_128() {
    let bytes: [u8; 17] = std::array::from_fn(|i| u8::from(i == 0));
    assert_eq!(BigUint::from_bytes_be(&bytes).to_string(), TWO_128);
}

#[test]
fn from_str_reads_zero_and_small_values() {
    assert!(big("0").is_zero());
    assert_eq!(big("12345"), BigUint::from(12_345u32));
}

#[test]
fn from_str_reads_two_to_the_64_and_two_to_the_128() {
    assert_eq!(big(TWO_64), BigUint::from(1u128 << 64));
    assert_eq!(big(TWO_128), BigUint::from(u128::MAX) + BigUint::ONE);
}

#[test]
fn display_and_from_str_round_trip_values_across_limbs() {
    for text in [
        "0",
        "1",
        "18446744073709551615",
        TWO_64,
        TWO_128,
        TWO_200_PLUS_12345,
    ] {
        assert_eq!(big(text).to_string(), text);
    }
}

#[test]
fn display_and_from_str_round_trip_a_600_digit_value() {
    let text = "1234567890".repeat(60);
    assert_eq!(big(&text).to_string(), text);
}

#[test]
fn from_str_of_a_600_digit_value_matches_its_digits() {
    let text = "1234567890".repeat(60);
    let expected = (0..60).fold(BigUint::ZERO, |value, _| {
        value * 10_000_000_000u64 + 1_234_567_890u32
    });
    let value = big(&text);
    assert_eq!(value.bits(), 1991);
    assert_eq!(value, expected);
}

#[test]
fn display_writes_a_600_digit_power_of_ten() {
    assert_eq!(
        BigUint::from(10u8).pow(599).to_string(),
        format!("1{}", "0".repeat(599))
    );
}

#[test]
fn display_writes_a_2000_digit_power_of_ten() {
    assert_eq!(
        BigUint::from(10u8).pow(2000).to_string(),
        format!("1{}", "0".repeat(2000))
    );
}

#[test]
fn display_writes_2000_nines_for_one_below_a_power_of_ten() {
    let value = BigUint::from(10u8).pow(2000) - BigUint::ONE;
    assert_eq!(value.to_string(), "9".repeat(2000));
}

#[test]
fn from_str_of_2000_nines_is_one_below_a_power_of_ten() {
    assert_eq!(
        big(&"9".repeat(2000)) + BigUint::ONE,
        BigUint::from(10u8).pow(2000)
    );
}

#[test]
fn display_writes_12000_nines_for_one_below_a_power_of_ten() {
    let value = BigUint::from(10u8).pow(12_000) - BigUint::ONE;
    assert_eq!(value.to_string(), "9".repeat(12_000));
}

#[test]
fn from_str_of_12000_nines_is_one_below_a_power_of_ten() {
    assert_eq!(
        big(&"9".repeat(12_000)) + BigUint::ONE,
        BigUint::from(10u8).pow(12_000)
    );
}

#[test]
fn to_str_radix_writes_a_7000_bit_power_of_two_in_hexadecimal() {
    assert_eq!(
        BigUint::from(2u8).pow(7000).to_str_radix(16),
        format!("1{}", "0".repeat(1750))
    );
}

#[test]
fn from_str_radix_reads_a_7000_bit_hexadecimal_string() {
    assert_eq!(
        BigUint::from_str_radix(&"f".repeat(1750), 16).unwrap() + BigUint::ONE,
        BigUint::from(2u8).pow(7000)
    );
}

#[test]
fn from_str_skips_leading_zeros() {
    assert_eq!(big("000123"), BigUint::from(123u8));
    assert!(big("0000").is_zero());
}

#[test]
fn from_str_of_an_empty_string_names_the_empty_input() {
    assert_eq!(
        "".parse::<BigUint>().unwrap_err().to_string(),
        EMPTY_MESSAGE
    );
}

#[test]
fn from_str_of_a_letter_names_an_invalid_digit() {
    assert_eq!(
        "12a".parse::<BigUint>().unwrap_err().to_string(),
        INVALID_MESSAGE
    );
}

#[test]
fn from_str_refuses_a_minus_sign() {
    assert_eq!(
        "-1".parse::<BigUint>().unwrap_err().to_string(),
        INVALID_MESSAGE
    );
}

#[test]
fn from_str_refuses_a_digit_outside_ascii() {
    assert!("1\u{0663}".parse::<BigUint>().is_err());
    assert!("\u{ff11}".parse::<BigUint>().is_err());
}

#[test]
fn parse_error_is_a_std_error() {
    let error: Box<dyn std::error::Error> = Box::new("".parse::<BigUint>().unwrap_err());
    assert_eq!(error.to_string(), EMPTY_MESSAGE);
}

#[test]
fn from_str_radix_reads_binary() {
    assert_eq!(
        BigUint::from_str_radix("101101", 2).unwrap(),
        BigUint::from(45u8)
    );
    assert_eq!(
        BigUint::from_str_radix(&format!("1{}", "0".repeat(128)), 2).unwrap(),
        big(TWO_128)
    );
}

#[test]
fn from_str_radix_refuses_a_digit_outside_binary() {
    assert_eq!(
        BigUint::from_str_radix("102", 2).unwrap_err().to_string(),
        INVALID_MESSAGE
    );
}

#[test]
fn from_str_radix_reads_hexadecimal_in_either_case() {
    let expected = BigUint::from(0xdead_beefu32);
    assert_eq!(BigUint::from_str_radix("deadbeef", 16).unwrap(), expected);
    assert_eq!(BigUint::from_str_radix("DEADBEEF", 16).unwrap(), expected);
    assert_eq!(BigUint::from_str_radix("DeadBeef", 16).unwrap(), expected);
    assert_eq!(
        BigUint::from_str_radix("FFFFFFFFFFFFFFFFffffffffffffffff", 16).unwrap(),
        BigUint::from(u128::MAX)
    );
}

#[test]
fn from_str_radix_reads_base_36_in_either_case() {
    assert_eq!(
        BigUint::from_str_radix("zz", 36).unwrap(),
        BigUint::from(1295u16)
    );
    assert_eq!(
        BigUint::from_str_radix("ZZ", 36).unwrap(),
        BigUint::from(1295u16)
    );
    assert_eq!(
        BigUint::from_str_radix("Hello", 36).unwrap(),
        BigUint::from(29_234_652u32)
    );
}

#[test]
fn from_str_radix_refuses_a_letter_past_the_radix() {
    assert!(BigUint::from_str_radix("g", 16).is_err());
    assert!(BigUint::from_str_radix("a", 10).is_err());
}

#[test]
fn from_str_radix_accepts_one_leading_plus() {
    assert_eq!(
        BigUint::from_str_radix("+42", 10).unwrap(),
        BigUint::from(42u8)
    );
    assert_eq!(
        BigUint::from_str_radix("+ff", 16).unwrap(),
        BigUint::from(255u8)
    );
}

#[test]
fn from_str_radix_refuses_two_leading_pluses() {
    assert!(BigUint::from_str_radix("++1", 10).is_err());
}

#[test]
fn from_str_radix_refuses_a_lone_plus() {
    assert!(BigUint::from_str_radix("+", 10).is_err());
}

#[test]
fn from_str_radix_refuses_a_plus_after_the_first_digit() {
    assert!(BigUint::from_str_radix("1+1", 10).is_err());
}

#[test]
fn from_str_radix_skips_underscore_separators() {
    assert_eq!(
        BigUint::from_str_radix("1_000_000", 10).unwrap(),
        BigUint::from(1_000_000u32)
    );
    assert_eq!(
        BigUint::from_str_radix("ff_ff", 16).unwrap(),
        BigUint::from(0xffffu16)
    );
    assert_eq!(
        BigUint::from_str_radix("1__0", 10).unwrap(),
        BigUint::from(10u8)
    );
    assert_eq!(
        BigUint::from_str_radix("7_", 10).unwrap(),
        BigUint::from(7u8)
    );
}

#[test]
fn from_str_radix_refuses_a_leading_underscore() {
    assert_eq!(
        BigUint::from_str_radix("_1", 10).unwrap_err().to_string(),
        INVALID_MESSAGE
    );
    assert!(BigUint::from_str_radix("_", 10).is_err());
}

#[test]
fn from_str_radix_of_an_empty_string_names_the_empty_input() {
    assert_eq!(
        BigUint::from_str_radix("", 16).unwrap_err().to_string(),
        EMPTY_MESSAGE
    );
}

#[test]
fn from_str_radix_refuses_whitespace() {
    assert!(BigUint::from_str_radix(" 1", 10).is_err());
    assert!(BigUint::from_str_radix("1 ", 10).is_err());
}

#[test]
fn from_str_radix_refuses_a_hexadecimal_prefix() {
    assert!(BigUint::from_str_radix("0x10", 16).is_err());
}

#[test]
fn parse_bytes_reads_ascii_digits() {
    assert_eq!(BigUint::parse_bytes(b"ff", 16), Some(BigUint::from(255u8)));
    assert_eq!(
        BigUint::parse_bytes(b"flag", 36),
        Some(BigUint::from(727_432u32))
    );
    assert_eq!(
        BigUint::parse_bytes(TWO_128.as_bytes(), 10),
        Some(big(TWO_128))
    );
}

#[test]
fn parse_bytes_of_invalid_input_is_none() {
    assert_eq!(BigUint::parse_bytes(b"", 10), None);
    assert_eq!(BigUint::parse_bytes(b"12z", 10), None);
    assert_eq!(BigUint::parse_bytes(b"\xff", 16), None);
}

#[test]
fn to_str_radix_writes_lowercase_letters() {
    assert_eq!(BigUint::from(255u8).to_str_radix(16), "ff");
    assert_eq!(BigUint::from(1295u16).to_str_radix(36), "zz");
    assert_eq!(
        BigUint::from(u128::MAX).to_str_radix(36),
        "f5lxx1zz5pnorynqglhzmsp33"
    );
}

#[test]
fn to_str_radix_writes_binary() {
    assert_eq!(BigUint::from(45u8).to_str_radix(2), "101101");
}

#[test]
fn to_str_radix_writes_two_to_the_128_in_hexadecimal() {
    assert_eq!(
        big(TWO_128).to_str_radix(16),
        format!("1{}", "0".repeat(32))
    );
}

#[test]
fn to_str_radix_of_zero_is_a_single_zero_in_every_radix() {
    for radix in 2..=36 {
        assert_eq!(BigUint::ZERO.to_str_radix(radix), "0", "radix {radix}");
    }
}

#[test]
fn to_str_radix_and_from_str_radix_round_trip_in_every_radix() {
    let value = big(TWO_200_PLUS_12345);
    for radix in 2..=36 {
        let text = value.to_str_radix(radix);
        assert_eq!(
            BigUint::from_str_radix(&text, radix).unwrap(),
            value,
            "radix {radix}"
        );
    }
}

#[test]
fn to_radix_be_writes_binary_digits() {
    assert_eq!(BigUint::from(10u8).to_radix_be(2), vec![1, 0, 1, 0]);
}

#[test]
fn to_radix_be_writes_decimal_digits() {
    assert_eq!(BigUint::from(1234u16).to_radix_be(10), vec![1, 2, 3, 4]);
    assert_eq!(
        big(TWO_64).to_radix_be(10),
        vec![1, 8, 4, 4, 6, 7, 4, 4, 0, 7, 3, 7, 0, 9, 5, 5, 1, 6, 1, 6]
    );
}

#[test]
fn to_radix_be_writes_base_58_digits() {
    assert_eq!(
        BigUint::from_bytes_be(b"flag{base58}").to_radix_be(58),
        vec![
            1, 54, 5, 57, 46, 16, 56, 44, 44, 1, 25, 27, 3, 27, 38, 40, 13
        ]
    );
}

#[test]
fn to_radix_be_writes_base_62_digits() {
    assert_eq!(
        big(TWO_128).to_radix_be(62),
        vec![
            7, 49, 4, 2, 13, 16, 22, 5, 29, 41, 47, 46, 9, 49, 8, 48, 55, 7, 15, 43, 38, 8
        ]
    );
}

#[test]
fn to_radix_be_in_radix_256_matches_to_bytes_be() {
    let value = BigUint::from_bytes_be(b"flag{radix_256}");
    assert_eq!(value.to_radix_be(256), b"flag{radix_256}".to_vec());
    assert_eq!(value.to_radix_be(256), value.to_bytes_be());
}

#[test]
fn to_radix_be_of_zero_is_a_single_zero_digit() {
    for radix in [2, 10, 58, 62, 256] {
        assert_eq!(BigUint::ZERO.to_radix_be(radix), vec![0], "radix {radix}");
    }
}

#[test]
fn to_radix_be_of_zero_is_a_single_zero_digit_for_a_radix_out_of_range() {
    for radix in [0, 1, 257] {
        assert_eq!(BigUint::ZERO.to_radix_be(radix), vec![0], "radix {radix}");
    }
}

#[test]
fn from_radix_be_reads_binary_and_decimal_digits() {
    assert_eq!(
        BigUint::from_radix_be(&[1, 0, 1, 0], 2),
        Some(BigUint::from(10u8))
    );
    assert_eq!(
        BigUint::from_radix_be(&[1, 2, 3, 4], 10),
        Some(BigUint::from(1234u16))
    );
}

#[test]
fn from_radix_be_reads_base_58_digits() {
    assert_eq!(
        BigUint::from_radix_be(
            &[
                1, 54, 5, 57, 46, 16, 56, 44, 44, 1, 25, 27, 3, 27, 38, 40, 13
            ],
            58
        ),
        Some(BigUint::from_bytes_be(b"flag{base58}"))
    );
}

#[test]
fn from_radix_be_reads_base_62_digits() {
    assert_eq!(
        BigUint::from_radix_be(
            &[
                7, 49, 4, 2, 13, 16, 22, 5, 29, 41, 47, 46, 9, 49, 8, 48, 55, 7, 15, 43, 38, 8
            ],
            62
        ),
        Some(big(TWO_128))
    );
}

#[test]
fn from_radix_be_in_radix_256_matches_from_bytes_be() {
    assert_eq!(
        BigUint::from_radix_be(b"flag{radix_256}", 256),
        Some(BigUint::from_bytes_be(b"flag{radix_256}"))
    );
    assert_eq!(
        BigUint::from_radix_be(&[255, 0, 255], 256),
        Some(BigUint::from(0x00ff_00ffu32))
    );
}

#[test]
fn from_radix_be_reads_what_to_radix_be_writes() {
    let value = big(TWO_200_PLUS_12345);
    for radix in [2, 3, 10, 16, 36, 58, 62, 255, 256] {
        assert_eq!(
            BigUint::from_radix_be(&value.to_radix_be(radix), radix),
            Some(value.clone()),
            "radix {radix}"
        );
    }
}

#[test]
fn from_radix_be_of_empty_input_is_zero() {
    for radix in [2, 10, 58, 62, 256] {
        assert_eq!(
            BigUint::from_radix_be(&[], radix),
            Some(BigUint::ZERO),
            "radix {radix}"
        );
    }
}

#[test]
fn from_radix_be_refuses_a_digit_equal_to_the_radix() {
    assert_eq!(BigUint::from_radix_be(&[1, 2], 2), None);
    assert_eq!(BigUint::from_radix_be(&[9, 10], 10), None);
    assert_eq!(BigUint::from_radix_be(&[58], 58), None);
    assert_eq!(BigUint::from_radix_be(&[61, 62], 62), None);
}

#[test]
fn from_radix_be_refuses_a_digit_above_the_radix() {
    assert_eq!(BigUint::from_radix_be(&[3, 200], 10), None);
}

#[test]
fn from_radix_be_skips_leading_zero_digits() {
    assert_eq!(
        BigUint::from_radix_be(&[0, 0, 1, 2], 10),
        Some(BigUint::from(12u8))
    );
}

#[test]
fn from_radix_be_of_only_zero_digits_is_zero() {
    assert_eq!(BigUint::from_radix_be(&[0, 0, 0], 58), Some(BigUint::ZERO));
}
