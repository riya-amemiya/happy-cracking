use hc_bigint::BigUint;

const TWO_200_PLUS_12345: &str = "1606938044258990275541962092341162602522202993782792835313721";
const SHIFTED: &str = "123456789abcdeffedcba98765432100f1e2d3c4b5a6978";
const SEEDS: [u64; 8] = [
    0x9e37_79b9_7f4a_7c15,
    0xbf58_476d_1ce4_e5b9,
    0x94d0_49bb_1331_11eb,
    0x2545_f491_4f6c_dd1d,
    0xd6e8_feb8_6659_fd93,
    0xa076_1d64_78bd_642f,
    0xe703_7ed1_a0b4_28db,
    0x8ebc_6af0_9c88_c6e3,
];

fn big(text: &str) -> BigUint {
    text.parse().unwrap()
}

fn hex(text: &str) -> BigUint {
    BigUint::from_str_radix(text, 16).unwrap()
}

fn xorshift(state: u64) -> u64 {
    let a = state ^ (state << 13);
    let b = a ^ (a >> 7);
    b ^ (b << 17)
}

fn operand(seed: u64, limbs: usize) -> BigUint {
    let bytes: Vec<u8> = std::iter::successors(Some(seed), |&state| Some(xorshift(state)))
        .skip(1)
        .take(limbs)
        .flat_map(u64::to_le_bytes)
        .collect();
    BigUint::from_bytes_le(&bytes)
}

fn fnv1a(value: &BigUint) -> u64 {
    value
        .to_bytes_be()
        .iter()
        .fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        })
}

#[test]
fn add_carries_into_a_second_limb() {
    assert_eq!(
        BigUint::from(u64::MAX) + BigUint::ONE,
        big("18446744073709551616")
    );
}

#[test]
fn add_carries_into_a_third_limb() {
    assert_eq!(
        BigUint::from(u128::MAX) + BigUint::ONE,
        big("340282366920938463463374607431768211456")
    );
}

#[test]
fn add_carries_through_every_full_limb() {
    assert_eq!(
        hex("ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff") + BigUint::ONE,
        hex("10000000000000000000000000000000000000000000000000000000000000000")
    );
}

#[test]
fn add_assign_of_one_carries_through_every_full_limb() {
    let mut value = hex("ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff");
    value += BigUint::ONE;
    assert_eq!(
        value,
        hex("10000000000000000000000000000000000000000000000000000000000000000")
    );
}

#[test]
fn add_assign_of_a_two_limb_value_carries_through_every_full_limb() {
    let mut value = hex("ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff");
    value += BigUint::from(u128::MAX);
    assert_eq!(
        value,
        hex("100000000000000000000000000000000fffffffffffffffffffffffffffffffe")
    );
}

#[test]
fn add_of_operands_of_different_lengths_is_commutative() {
    let short = BigUint::from(u64::MAX);
    let long = hex("ffffffffffffffffffffffffffffffffffffffff");
    let expected = hex("1000000000000000000000000fffffffffffffffe");
    assert_eq!(&short + &long, expected);
    assert_eq!(&long + &short, expected);
}

#[test]
fn add_of_zero_is_the_identity() {
    let value = hex(SHIFTED);
    assert_eq!(&value + BigUint::ZERO, value);
    assert_eq!(BigUint::ZERO + &value, value);
}

#[test]
fn add_of_8_to_13_limb_operands_carries_through_every_limb() {
    for limbs in 8..=13 {
        let all_ones = hex(&"f".repeat(16 * limbs));
        let top_and_one = hex(&format!("1{}1", "0".repeat(16 * (limbs - 1) - 1)));
        let expected = hex(&format!(
            "1{}1{}",
            "0".repeat(15),
            "0".repeat(16 * (limbs - 1))
        ));
        assert_eq!(&all_ones + &top_and_one, expected);
    }
}

#[test]
fn add_assign_of_8_to_13_limb_operands_carries_through_every_limb() {
    for limbs in 8..=13 {
        let mut value = hex(&"f".repeat(16 * limbs));
        value += hex(&format!("1{}1", "0".repeat(16 * (limbs - 1) - 1)));
        let expected = hex(&format!(
            "1{}1{}",
            "0".repeat(15),
            "0".repeat(16 * (limbs - 1))
        ));
        assert_eq!(value, expected);
    }
}

#[test]
fn add_of_an_8_limb_value_carries_past_its_limbs_through_the_longer_operand() {
    let sum = hex(&"f".repeat(16 * 12)) + hex(&format!("1{}1", "0".repeat(16 * 7 - 1)));
    assert_eq!(
        sum,
        hex(&format!("1{}1{}", "0".repeat(79), "0".repeat(16 * 7)))
    );
}

#[test]
fn sub_borrows_from_a_second_limb() {
    assert_eq!(
        big("18446744073709551616") - BigUint::ONE,
        BigUint::from(u64::MAX)
    );
}

#[test]
fn sub_borrows_through_every_limb() {
    assert_eq!(
        hex("10000000000000000000000000000000000000000000000000000000000000000") - BigUint::ONE,
        hex("ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff")
    );
}

#[test]
fn sub_of_equal_values_is_zero() {
    let value = hex("10000000000000000000000000000007");
    let difference = value.clone() - &value;
    assert!(difference.is_zero());
    assert_eq!(difference.bits(), 0);
}

#[test]
fn sub_that_clears_the_high_limbs_leaves_a_short_value() {
    let difference =
        hex("100000000000000000000000000000005") - hex("100000000000000000000000000000000");
    assert_eq!(difference, BigUint::from(5u8));
    assert_eq!(difference.to_bytes_be(), vec![5]);
}

#[test]
fn sub_of_8_to_13_limb_operands_borrows_through_every_limb() {
    for limbs in 8..=13 {
        let power = hex(&format!("1{}", "0".repeat(16 * limbs)));
        let top_and_one = hex(&format!("1{}1", "0".repeat(16 * (limbs - 1) - 1)));
        let expected = hex(&format!("fffffffffffffffe{}", "f".repeat(16 * (limbs - 1))));
        assert_eq!(&power - &top_and_one, expected);
    }
}

#[test]
fn sub_assign_of_8_to_13_limb_operands_borrows_through_every_limb() {
    for limbs in 8..=13 {
        let mut value = hex(&format!("1{}", "0".repeat(16 * limbs)));
        value -= hex(&format!("1{}1", "0".repeat(16 * (limbs - 1) - 1)));
        let expected = hex(&format!("fffffffffffffffe{}", "f".repeat(16 * (limbs - 1))));
        assert_eq!(value, expected);
    }
}

#[test]
fn sub_of_an_8_limb_value_borrows_past_its_limbs_through_the_longer_operand() {
    let difference = hex(&format!("1{}1{}", "0".repeat(79), "0".repeat(16 * 7)))
        - hex(&format!("1{}1", "0".repeat(16 * 7 - 1)));
    assert_eq!(difference, hex(&"f".repeat(16 * 12)));
}

#[test]
#[should_panic(expected = "Cannot subtract b from a because b is larger than a.")]
fn sub_below_zero_panics() {
    let _ = BigUint::from(3u8) - BigUint::from(4u8);
}

#[test]
#[should_panic(expected = "Cannot subtract b from a because b is larger than a.")]
fn sub_of_a_longer_value_panics() {
    let _ = BigUint::from(u64::MAX) - hex("10000000000000000");
}

#[test]
fn mul_of_full_limbs_carries_into_the_high_limb() {
    assert_eq!(
        BigUint::from(u64::MAX) * BigUint::from(u64::MAX),
        hex("fffffffffffffffe0000000000000001")
    );
}

#[test]
fn mul_of_two_limb_operands_fills_four_limbs() {
    assert_eq!(
        BigUint::from(u128::MAX) * BigUint::from(u128::MAX),
        hex("fffffffffffffffffffffffffffffffe00000000000000000000000000000001")
    );
}

#[test]
fn mul_by_zero_is_zero() {
    let product = hex(SHIFTED) * BigUint::ZERO;
    assert!(product.is_zero());
    assert_eq!(product.to_bytes_be(), vec![0]);
}

#[test]
fn mul_by_one_is_the_identity() {
    assert_eq!(hex(SHIFTED) * BigUint::ONE, hex(SHIFTED));
}

#[test]
fn mul_of_40_limb_operands_matches_the_reference() {
    let product = operand(SEEDS[0], 40) * operand(SEEDS[1], 40);
    assert_eq!(product.bits(), 5120);
    assert_eq!(fnv1a(&product), 0x1d98_9386_d2ba_ffaa);
}

#[test]
fn mul_of_300_limb_operands_matches_the_reference() {
    let product = operand(SEEDS[2], 300) * operand(SEEDS[3], 300);
    assert_eq!(product.bits(), 38396);
    assert_eq!(fnv1a(&product), 0xeedf_78eb_2bd1_7214);
}

#[test]
fn mul_of_300_limb_and_40_limb_operands_matches_the_reference() {
    let product = operand(SEEDS[2], 300) * operand(SEEDS[1], 40);
    assert_eq!(product.bits(), 21757);
    assert_eq!(fnv1a(&product), 0xaf25_42aa_d8fd_b40b);
}

#[test]
fn square_of_a_40_limb_operand_matches_the_reference() {
    let value = operand(SEEDS[0], 40);
    let square = &value * &value;
    assert_eq!(square.bits(), 5120);
    assert_eq!(fnv1a(&square), 0x97d0_aaed_0b5c_67ea);
}

#[test]
fn square_of_a_300_limb_operand_matches_the_reference() {
    let value = operand(SEEDS[2], 300);
    let square = &value * &value;
    assert_eq!(square.bits(), 38395);
    assert_eq!(fnv1a(&square), 0x6b7d_d7f2_b602_f9b6);
}

#[test]
fn square_agrees_with_pow_two() {
    let value = operand(SEEDS[2], 300);
    assert_eq!(&value * &value, value.pow(2));
}

#[test]
fn mul_of_300_limb_operands_is_commutative() {
    let a = operand(SEEDS[2], 300);
    let b = operand(SEEDS[3], 299);
    assert_eq!(&a * &b, &b * &a);
}

#[test]
fn square_of_a_sum_of_300_limb_operands_expands() {
    let a = operand(SEEDS[2], 300);
    let b = operand(SEEDS[3], 299);
    let sum = &a + &b;
    assert_eq!(&sum * &sum, &a * &a + (&a * &b) * 2u8 + &b * &b);
}

#[test]
fn product_of_300_limb_operands_divides_back_to_each_factor() {
    let a = operand(SEEDS[2], 300);
    let b = operand(SEEDS[3], 300);
    let product = &a * &b;
    assert_eq!(&product / &a, b);
    assert!((&product % &b).is_zero());
}

#[test]
fn div_and_rem_by_a_single_limb_divisor() {
    let value = big(TWO_200_PLUS_12345);
    let divisor = BigUint::from(7u8);
    assert_eq!(
        &value / &divisor,
        big("229562577751284325077423156048737514646028999111827547901960")
    );
    assert_eq!(&value % &divisor, BigUint::ONE);
}

#[test]
fn div_and_rem_by_a_two_limb_divisor() {
    let value = big(TWO_200_PLUS_12345);
    let divisor = BigUint::from(u128::MAX);
    assert_eq!(&value / &divisor, big("4722366482869645213696"));
    assert_eq!(&value % &divisor, big("4722366482869645226041"));
}

#[test]
fn div_of_a_smaller_dividend_is_zero_and_rem_is_the_dividend() {
    let small = hex("ffffffffffffffffffffffff");
    let large = hex("1000000000000000000000000");
    assert!((&small / &large).is_zero());
    assert_eq!(&small % &large, small);
}

#[test]
fn div_of_a_one_limb_value_by_a_two_limb_value_is_zero_and_rem_is_the_dividend() {
    let small = BigUint::from(12_345u16);
    let large = BigUint::from((1u128 << 64) | 3);
    assert!((&small / &large).is_zero());
    assert_eq!(&small % &large, small);
}

#[test]
fn div_of_a_shorter_multi_limb_dividend_is_zero_and_rem_is_the_dividend() {
    let small = operand(SEEDS[0], 5);
    let large = operand(SEEDS[1], 6);
    assert!((&small / &large).is_zero());
    assert_eq!(&small % &large, small);
}

#[test]
fn div_by_a_three_limb_divisor_with_a_small_top_limb_recovers_quotient_and_remainder() {
    let divisor = hex(&format!("1{}3", "0".repeat(31)));
    let quotient = operand(SEEDS[7], 6);
    let remainder = operand(SEEDS[6], 2);
    let dividend = &quotient * &divisor + &remainder;
    assert_eq!(&dividend / &divisor, quotient);
    assert_eq!(&dividend % &divisor, remainder);
}

#[test]
fn div_of_a_value_by_itself_is_one() {
    let value = hex(SHIFTED);
    assert_eq!(&value / &value.clone(), BigUint::ONE);
    assert!((&value % &value.clone()).is_zero());
}

#[test]
fn div_by_two_limbs_with_a_high_bit_top_limb_corrects_the_quotient_estimate() {
    let divisor = hex("80000000000000000000000000000001");
    let quotient = hex("1ffffffffffffffff");
    let remainder = hex("7ffffffffffffffe0000000000000001");
    let dividend = &quotient * &divisor + &remainder;
    assert_eq!(&dividend / &divisor, quotient);
    assert_eq!(&dividend % &divisor, remainder);
}

#[test]
fn div_by_three_limbs_with_a_high_bit_top_limb_adds_back_the_divisor() {
    let divisor = hex("800000000000000000000000000000000000000000000001");
    let quotient = hex("1ffffffffffffffff");
    let remainder = hex("7ffffffffffffffffffffffffffffffe0000000000000001");
    let dividend = &quotient * &divisor + &remainder;
    assert_eq!(&dividend / &divisor, quotient);
    assert_eq!(&dividend % &divisor, remainder);
}

#[test]
fn div_by_two_limbs_with_an_all_ones_top_limb_corrects_the_quotient_estimate() {
    let divisor = hex("ffffffffffffffff0000000000000001");
    let quotient = hex("10000000000000000");
    let remainder = hex("ffffffffffffffff0000000000000000");
    let dividend = &quotient * &divisor + &remainder;
    assert_eq!(&dividend / &divisor, quotient);
    assert_eq!(&dividend % &divisor, remainder);
}

#[test]
fn div_by_three_limbs_with_an_all_ones_top_limb_adds_back_the_divisor() {
    let divisor = hex("ffffffffffffffff00000000000000000000000000000001");
    let quotient = hex("ffffffffffffffffffffffffffffffff");
    let remainder = hex("fffffffffffffffe00000000000000000000000000000001");
    let dividend = &quotient * &divisor + &remainder;
    assert_eq!(&dividend / &divisor, quotient);
    assert_eq!(&dividend % &divisor, remainder);
}

#[test]
fn div_by_a_divisor_with_a_small_top_limb_recovers_quotient_and_remainder() {
    let divisor = hex("10000000000000003");
    let quotient = operand(SEEDS[7], 6);
    let remainder = BigUint::from(u64::MAX);
    let dividend = &quotient * &divisor + &remainder;
    assert_eq!(&dividend / &divisor, quotient);
    assert_eq!(&dividend % &divisor, remainder);
}

#[test]
fn div_by_a_five_limb_divisor_recovers_an_eight_limb_quotient() {
    let divisor = operand(SEEDS[4], 5);
    let quotient = operand(SEEDS[5], 8);
    let remainder = operand(SEEDS[6], 4);
    let dividend = &quotient * &divisor + &remainder;
    assert_eq!(&dividend / &divisor, quotient);
    assert_eq!(&dividend % &divisor, remainder);
}

#[test]
fn div_by_a_100_limb_divisor_recovers_a_250_limb_quotient() {
    let divisor = operand(SEEDS[4], 100);
    let quotient = operand(SEEDS[5], 250);
    let remainder = operand(SEEDS[6], 99);
    let dividend = &quotient * &divisor + &remainder;
    assert_eq!(&dividend / &divisor, quotient);
    assert_eq!(&dividend % &divisor, remainder);
}

#[test]
#[should_panic(expected = "attempt to divide by zero")]
fn div_by_zero_panics() {
    let _ = BigUint::ONE / BigUint::ZERO;
}

#[test]
#[should_panic(expected = "attempt to divide by zero")]
fn rem_by_zero_panics() {
    let _ = BigUint::ONE % BigUint::ZERO;
}

#[test]
#[should_panic(expected = "attempt to divide by zero")]
fn div_by_a_zero_primitive_panics() {
    let _ = hex(SHIFTED) / 0u32;
}

#[test]
#[should_panic(expected = "attempt to divide by zero")]
fn rem_by_a_zero_primitive_panics() {
    let _ = hex(SHIFTED) % 0u64;
}

#[test]
fn add_accepts_owned_and_borrowed_operands() {
    let a = hex("400000000000000000000000000001234");
    let b = hex("10000000000000005");
    let expected = hex("400000000000000010000000000001239");
    assert_eq!(a.clone() + b.clone(), expected);
    assert_eq!(a.clone() + &b, expected);
    assert_eq!(&a + b.clone(), expected);
    assert_eq!(&a + &b, expected);
}

#[test]
fn sub_accepts_owned_and_borrowed_operands() {
    let a = hex("400000000000000000000000000001234");
    let b = hex("10000000000000005");
    let expected = hex("3ffffffffffffffff000000000000122f");
    assert_eq!(a.clone() - b.clone(), expected);
    assert_eq!(a.clone() - &b, expected);
    assert_eq!(&a - b.clone(), expected);
    assert_eq!(&a - &b, expected);
}

#[test]
fn mul_accepts_owned_and_borrowed_operands() {
    let a = hex("400000000000000000000000000001234");
    let b = hex("10000000000000005");
    let expected = hex("4000000000000001400000000000012340000000000005b04");
    assert_eq!(a.clone() * b.clone(), expected);
    assert_eq!(a.clone() * &b, expected);
    assert_eq!(&a * b.clone(), expected);
    assert_eq!(&a * &b, expected);
}

#[test]
fn div_accepts_owned_and_borrowed_operands() {
    let a = hex("400000000000000000000000000001234");
    let b = hex("10000000000000005");
    let expected = hex("3ffffffffffffffec");
    assert_eq!(a.clone() / b.clone(), expected);
    assert_eq!(a.clone() / &b, expected);
    assert_eq!(&a / b.clone(), expected);
    assert_eq!(&a / &b, expected);
}

#[test]
fn rem_accepts_owned_and_borrowed_operands() {
    let a = hex("400000000000000000000000000001234");
    let b = hex("10000000000000005");
    let expected = hex("1298");
    assert_eq!(a.clone() % b.clone(), expected);
    assert_eq!(a.clone() % &b, expected);
    assert_eq!(&a % b.clone(), expected);
    assert_eq!(&a % &b, expected);
}

#[test]
fn shl_moves_the_bits_up_by_each_amount() {
    let value = hex(SHIFTED);
    let cases = [
        (0u32, "123456789abcdeffedcba98765432100f1e2d3c4b5a6978"),
        (1, "2468acf13579bdffdb97530eca864201e3c5a7896b4d2f0"),
        (
            63,
            "91a2b3c4d5e6f7ff6e5d4c3b2a1908078f169e25ad34bc0000000000000000",
        ),
        (
            64,
            "123456789abcdeffedcba98765432100f1e2d3c4b5a69780000000000000000",
        ),
        (
            65,
            "2468acf13579bdffdb97530eca864201e3c5a7896b4d2f00000000000000000",
        ),
        (
            127,
            "91a2b3c4d5e6f7ff6e5d4c3b2a1908078f169e25ad34bc00000000000000000000000000000000",
        ),
        (
            128,
            "123456789abcdeffedcba98765432100f1e2d3c4b5a697800000000000000000000000000000000",
        ),
        (
            200,
            "123456789abcdeffedcba98765432100f1e2d3c4b5a697800000000000000000000000000000000000000000000000000",
        ),
    ];
    for (amount, expected) in cases {
        assert_eq!(&value << amount, hex(expected), "shift by {amount}");
    }
}

#[test]
fn shr_moves_the_bits_down_by_each_amount() {
    let value = hex(SHIFTED);
    let cases = [
        (0u32, "123456789abcdeffedcba98765432100f1e2d3c4b5a6978"),
        (1, "91a2b3c4d5e6f7ff6e5d4c3b2a1908078f169e25ad34bc"),
        (63, "2468acf13579bdffdb97530eca86420"),
        (64, "123456789abcdeffedcba9876543210"),
        (65, "91a2b3c4d5e6f7ff6e5d4c3b2a1908"),
        (127, "2468acf13579bdf"),
        (128, "123456789abcdef"),
    ];
    for (amount, expected) in cases {
        assert_eq!(&value >> amount, hex(expected), "shift by {amount}");
    }
}

#[test]
fn shr_past_the_top_bit_is_zero() {
    let value = hex(SHIFTED);
    assert!((&value >> 185u32).is_zero());
    assert!((&value >> 200u32).is_zero());
    assert!((value >> 10_000u32).is_zero());
}

#[test]
fn shl_of_zero_is_zero() {
    assert!((BigUint::ZERO << 200u32).is_zero());
}

#[test]
fn shl_then_shr_restores_the_value() {
    let value = hex(SHIFTED);
    for amount in [0u32, 1, 63, 64, 65, 127, 128, 200] {
        assert_eq!((&value << amount) >> amount, value, "shift by {amount}");
    }
}

#[test]
fn shifts_accept_u32_u64_and_usize_amounts() {
    let value = hex(SHIFTED);
    assert_eq!(&value << 65u32, &value << 65u64);
    assert_eq!(&value << 65u32, &value << 65usize);
    assert_eq!(&value >> 65u32, &value >> 65u64);
    assert_eq!(&value >> 65u32, &value >> 65usize);
}

#[test]
fn shifts_accept_owned_values() {
    assert_eq!(
        hex(SHIFTED) << 64u64,
        hex("123456789abcdeffedcba98765432100f1e2d3c4b5a69780000000000000000")
    );
    assert_eq!(
        hex(SHIFTED) >> 64usize,
        hex("123456789abcdeffedcba9876543210")
    );
}

#[test]
fn shl_assign_shifts_in_place() {
    let mut value = hex(SHIFTED);
    value <<= 65u32;
    assert_eq!(
        value,
        hex("2468acf13579bdffdb97530eca864201e3c5a7896b4d2f00000000000000000")
    );
    value <<= 63u64;
    value <<= 0usize;
    assert_eq!(
        value,
        hex("123456789abcdeffedcba98765432100f1e2d3c4b5a697800000000000000000000000000000000")
    );
}

#[test]
fn shr_assign_shifts_in_place() {
    let mut value = hex(SHIFTED);
    value >>= 65u32;
    assert_eq!(value, hex("91a2b3c4d5e6f7ff6e5d4c3b2a1908"));
    value >>= 62u64;
    value >>= 1usize;
    assert_eq!(value, hex("123456789abcdef"));
}

#[test]
fn add_assign_accepts_owned_borrowed_and_primitive_operands() {
    let mut total = BigUint::from(u64::MAX);
    total += BigUint::ONE;
    total += &BigUint::from(u64::MAX);
    total += 1u8;
    total += u128::MAX;
    assert_eq!(total, hex("10000000000000001ffffffffffffffff"));
}

#[test]
fn sub_assign_accepts_owned_borrowed_and_primitive_operands() {
    let mut value = big(TWO_200_PLUS_12345);
    value -= BigUint::ONE;
    value -= &hex("10000000000000005");
    value -= 7u32;
    value -= u128::MAX;
    assert_eq!(
        value,
        hex("fffffffffffffffffeffffffffffffffff000000000000302d")
    );
}

#[test]
fn mul_assign_accepts_owned_borrowed_and_primitive_operands() {
    let factor = hex("10000000000000005");
    let mut value = factor.clone();
    value *= factor.clone();
    value *= &factor;
    value *= 3u16;
    value *= u128::MAX;
    assert_eq!(
        value,
        hex("3000000000000002d00000000000000de0000000000000149ffffffffffffff1efffffffffffffe89")
    );
}

#[test]
fn div_assign_accepts_owned_borrowed_and_primitive_operands() {
    let mut value = big(TWO_200_PLUS_12345);
    value /= hex("10000000000000005");
    value /= &BigUint::from(7u8);
    value /= hex("20000000000000000");
    value /= 3u64;
    assert_eq!(value, hex("61861861861861843"));
}

#[test]
fn rem_assign_accepts_owned_borrowed_and_primitive_operands() {
    let mut value = big(TWO_200_PLUS_12345);
    value %= hex("400000000000000000000000000001234");
    value %= &hex("400000000000000001");
    value %= 0xffff_ffff_ffff_ffc5u64;
    assert_eq!(value, hex("f000000000006327"));
}

#[test]
fn add_accepts_each_primitive_width() {
    let value = BigUint::from(u64::MAX);
    let expected = big("18446744073709551616");
    assert_eq!(&value + 1u8, expected);
    assert_eq!(&value + 1u16, expected);
    assert_eq!(&value + 1u32, expected);
    assert_eq!(&value + 1u64, expected);
    assert_eq!(&value + 1u128, expected);
    assert_eq!(value + 1usize, expected);
}

#[test]
fn add_of_a_u128_carries_into_a_third_limb() {
    assert_eq!(
        BigUint::from(u128::MAX) + u128::MAX,
        hex("1fffffffffffffffffffffffffffffffe")
    );
}

#[test]
fn sub_of_a_primitive_borrows_across_limbs() {
    assert_eq!(big("18446744073709551616") - 1u64, BigUint::from(u64::MAX));
    assert_eq!(
        big("340282366920938463463374607431768211456") - u128::MAX,
        BigUint::ONE
    );
}

#[test]
#[should_panic(expected = "Cannot subtract b from a because b is larger than a.")]
fn sub_of_a_larger_primitive_panics() {
    let _ = BigUint::from(5u8) - 6u32;
}

#[test]
fn mul_by_a_primitive_carries_across_limbs() {
    assert_eq!(
        BigUint::from(u128::MAX) * u64::MAX,
        hex("fffffffffffffffeffffffffffffffff0000000000000001")
    );
    assert_eq!(
        BigUint::from(u128::MAX) * 3u8,
        hex("2fffffffffffffffffffffffffffffffd")
    );
}

#[test]
fn div_and_rem_by_primitives() {
    let value = big(TWO_200_PLUS_12345);
    assert_eq!(
        &value / 1000u32,
        big("1606938044258990275541962092341162602522202993782792835313")
    );
    assert_eq!(&value % 1000u16, BigUint::from(721u16));
    assert_eq!(
        &value / u64::MAX,
        hex("10000000000000001000000000000000100")
    );
    assert_eq!(&value % u128::MAX, big("4722366482869645226041"));
    assert_eq!(&value % 7usize, BigUint::ONE);
}

#[test]
fn sum_of_owned_values_adds_them() {
    let values = [
        BigUint::from(u64::MAX),
        BigUint::from(u64::MAX),
        BigUint::from(2u8),
    ];
    assert_eq!(
        values.into_iter().sum::<BigUint>(),
        hex("20000000000000000")
    );
}

#[test]
fn sum_of_borrowed_values_adds_them() {
    let values = [
        BigUint::from(u64::MAX),
        BigUint::from(u64::MAX),
        BigUint::from(2u8),
    ];
    assert_eq!(values.iter().sum::<BigUint>(), hex("20000000000000000"));
}

#[test]
fn sum_of_nothing_is_zero() {
    assert!(std::iter::empty::<BigUint>().sum::<BigUint>().is_zero());
}

#[test]
fn product_of_owned_values_multiplies_them() {
    assert_eq!(
        (1..=30u32).map(BigUint::from).product::<BigUint>(),
        big("265252859812191058636308480000000")
    );
}

#[test]
fn product_of_borrowed_values_multiplies_them() {
    let values: Vec<BigUint> = (1..=30u32).map(BigUint::from).collect();
    assert_eq!(
        values.iter().product::<BigUint>(),
        big("265252859812191058636308480000000")
    );
}

#[test]
fn product_of_nothing_is_one() {
    assert_eq!(
        std::iter::empty::<BigUint>().product::<BigUint>(),
        BigUint::ONE
    );
}
