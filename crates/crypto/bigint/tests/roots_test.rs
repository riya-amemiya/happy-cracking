use hc_bigint::BigUint;

const TWO_200_PLUS_12345: &str = "1606938044258990275541962092341162602522202993782792835313721";

fn big(text: &str) -> BigUint {
    text.parse().unwrap()
}

#[test]
fn sqrt_of_small_values_rounds_down() {
    let cases = [
        (0u32, 0u32),
        (1, 1),
        (2, 1),
        (3, 1),
        (4, 2),
        (8, 2),
        (9, 3),
        (99, 9),
        (100, 10),
    ];
    for (value, root) in cases {
        assert_eq!(
            BigUint::from(value).sqrt(),
            BigUint::from(root),
            "sqrt of {value}"
        );
    }
}

#[test]
fn sqrt_of_u64_max_is_just_below_two_to_the_32() {
    assert_eq!(
        BigUint::from(u64::MAX).sqrt(),
        BigUint::from(u64::from(u32::MAX))
    );
}

#[test]
fn sqrt_of_u128_max_is_u64_max() {
    assert_eq!(BigUint::from(u128::MAX).sqrt(), BigUint::from(u64::MAX));
}

#[test]
fn sqrt_of_two_to_the_128_is_two_to_the_64() {
    assert_eq!(
        big("340282366920938463463374607431768211456").sqrt(),
        BigUint::from(1u128 << 64)
    );
}

#[test]
fn sqrt_of_a_perfect_square_above_two_to_the_128_is_exact() {
    assert_eq!(
        big("340282366920938463574055071874025521161").sqrt(),
        big("18446744073709551619")
    );
}

#[test]
fn sqrt_of_a_perfect_square_minus_one_rounds_down() {
    assert_eq!(
        big("340282366920938463574055071874025521160").sqrt(),
        big("18446744073709551618")
    );
}

#[test]
fn sqrt_of_a_value_above_two_to_the_200_matches_the_reference() {
    let value = BigUint::from(2u8).pow(201) + BigUint::ONE;
    assert_eq!(value.sqrt(), big("1792728671193156477399422023278"));
}

#[test]
fn sqrt_of_a_4096_bit_perfect_square_is_exact() {
    let square = BigUint::from(3u8).pow(2584);
    assert_eq!(square.bits(), 4096);
    assert_eq!(square.sqrt(), BigUint::from(3u8).pow(1292));
}

#[test]
fn sqrt_of_a_4096_bit_value_is_the_floor() {
    let value = BigUint::from(3u8).pow(2585);
    let root = value.sqrt();
    let next = &root + BigUint::ONE;
    assert!(&root * &root <= value);
    assert!(&next * &next > value);
}

#[test]
fn sqrt_agrees_with_nth_root_of_degree_two() {
    for value in [
        BigUint::from(u128::MAX),
        big(TWO_200_PLUS_12345),
        BigUint::from(3u8).pow(2585),
    ] {
        assert_eq!(value.sqrt(), value.nth_root(2));
    }
}

#[test]
fn nth_root_of_degree_one_is_the_identity() {
    for value in [
        BigUint::ZERO,
        BigUint::ONE,
        BigUint::from(u128::MAX),
        big(TWO_200_PLUS_12345),
    ] {
        assert_eq!(value.nth_root(1), value);
    }
}

#[test]
#[should_panic(expected = "root degree n must be at least 1")]
fn nth_root_of_degree_zero_panics() {
    let _ = BigUint::from(8u8).nth_root(0);
}

#[test]
fn nth_root_of_zero_and_one_is_the_value_itself() {
    for degree in [2, 3, 100] {
        assert!(BigUint::ZERO.nth_root(degree).is_zero(), "degree {degree}");
        assert_eq!(
            BigUint::ONE.nth_root(degree),
            BigUint::ONE,
            "degree {degree}"
        );
    }
}

#[test]
fn cube_root_of_a_perfect_cube_is_exact() {
    let ten_to_the_40 = BigUint::from(10u8).pow(40);
    assert_eq!(ten_to_the_40.pow(3).nth_root(3), ten_to_the_40);
    assert_eq!(
        big("6277101735386680763835789423207666416102355444464034512896").nth_root(3),
        BigUint::from(1u128 << 64)
    );
}

#[test]
fn cube_root_of_a_perfect_cube_minus_one_rounds_down() {
    let ten_to_the_40 = BigUint::from(10u8).pow(40);
    assert_eq!(
        (ten_to_the_40.pow(3) - BigUint::ONE).nth_root(3),
        ten_to_the_40 - BigUint::ONE
    );
    assert_eq!(
        big("6277101735386680763835789423207666416102355444464034512895").nth_root(3),
        BigUint::from(u64::MAX)
    );
}

#[test]
fn cube_root_of_a_value_above_two_to_the_200_matches_the_reference() {
    assert_eq!(
        big(TWO_200_PLUS_12345).nth_root(3),
        big("117129523791978766508")
    );
}

#[test]
fn fifth_root_of_a_value_just_above_a_perfect_power_rounds_down() {
    assert_eq!(
        big(TWO_200_PLUS_12345).nth_root(5),
        BigUint::from(1u64 << 40)
    );
}

#[test]
fn fifth_root_of_a_fifth_power_above_two_to_the_128_is_exact() {
    let root = big("1180591620717411303425");
    assert_eq!(root.pow(5).nth_root(5), root);
    assert_eq!(
        (root.pow(5) - BigUint::ONE).nth_root(5),
        big("1180591620717411303424")
    );
}

#[test]
fn nth_root_of_a_degree_above_the_bit_length_is_one() {
    let value = big("340282366920938463463374607431768211456");
    assert_eq!(value.nth_root(128), BigUint::from(2u8));
    assert_eq!(value.nth_root(129), BigUint::ONE);
    assert_eq!(value.nth_root(200), BigUint::ONE);
    assert_eq!(value.nth_root(u32::MAX), BigUint::ONE);
}

#[test]
fn nth_root_of_degree_64_of_u64_max_is_one() {
    assert_eq!(BigUint::from(u64::MAX).nth_root(64), BigUint::ONE);
    assert_eq!(BigUint::from(1u128 << 64).nth_root(64), BigUint::from(2u8));
}

#[test]
fn nth_root_of_a_4096_bit_perfect_power_is_exact() {
    let power = BigUint::from(7u8).pow(1460);
    assert_eq!(power.bits(), 4099);
    assert_eq!(power.nth_root(4), BigUint::from(7u8).pow(365));
}

#[test]
fn nth_root_of_a_4096_bit_value_is_the_floor() {
    let value = BigUint::from(7u8).pow(1460) + BigUint::from(3u8).pow(1000);
    for degree in [3, 5, 17, 100] {
        let root = value.nth_root(degree);
        assert!(root.pow(degree) <= value, "degree {degree}");
        assert!(
            (&root + BigUint::ONE).pow(degree) > value,
            "degree {degree}"
        );
    }
}

#[test]
fn pow_zero_is_one() {
    assert_eq!(BigUint::from(5u8).pow(0), BigUint::ONE);
    assert_eq!(big(TWO_200_PLUS_12345).pow(0), BigUint::ONE);
}

#[test]
fn zero_pow_zero_is_one() {
    assert_eq!(BigUint::ZERO.pow(0), BigUint::ONE);
}

#[test]
fn zero_pow_a_positive_exponent_is_zero() {
    assert!(BigUint::ZERO.pow(5).is_zero());
}

#[test]
fn pow_one_is_the_identity() {
    assert_eq!(big(TWO_200_PLUS_12345).pow(1), big(TWO_200_PLUS_12345));
}

#[test]
fn pow_of_two_matches_the_reference() {
    assert_eq!(
        BigUint::from(2u8).pow(200),
        big("1606938044258990275541962092341162602522202993782792835301376")
    );
}

#[test]
fn pow_of_three_matches_the_reference() {
    assert_eq!(
        BigUint::from(3u8).pow(100),
        big("515377520732011331036461129765621272702107522001")
    );
}

#[test]
fn pow_of_a_two_limb_base_matches_the_reference() {
    assert_eq!(
        big("18446744073709551617").pow(3),
        big("6277101735386680764856636523970481806547819498980467802113")
    );
}
