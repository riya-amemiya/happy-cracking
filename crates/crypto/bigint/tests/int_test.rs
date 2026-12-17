use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;

use hc_bigint::{BigInt, BigUint};

const TWO_200_PLUS_12345: &str = "1606938044258990275541962092341162602522202993782792835313721";
const MINUS_TWO_200_PLUS_12345: &str =
    "-1606938044258990275541962092341162602522202993782792835313721";
const TWO_130_PLUS_7: &str = "1361129467683753853853498429727072845831";

fn int(text: &str) -> BigInt {
    text.parse().unwrap()
}

#[test]
fn zero_constant_is_zero_and_not_negative() {
    assert_eq!(BigInt::ZERO, BigInt::from(0i32));
    assert_eq!(BigInt::ZERO, BigInt::default());
    assert!(!BigInt::ZERO.is_negative());
}

#[test]
fn one_constant_is_one() {
    assert_eq!(BigInt::ONE, BigInt::from(1u8));
    assert!(!BigInt::ONE.is_negative());
}

#[test]
fn negative_primitives_give_negative_values() {
    assert!(BigInt::from(-1i8).is_negative());
    assert!(BigInt::from(i16::MIN).is_negative());
    assert!(BigInt::from(-1i32).is_negative());
    assert!(BigInt::from(i64::MIN).is_negative());
    assert!(BigInt::from(i128::MIN).is_negative());
    assert!(BigInt::from(-1isize).is_negative());
}

#[test]
fn unsigned_primitives_give_values_that_are_not_negative() {
    assert!(!BigInt::from(u8::MAX).is_negative());
    assert!(!BigInt::from(u16::MAX).is_negative());
    assert!(!BigInt::from(u32::MAX).is_negative());
    assert!(!BigInt::from(u64::MAX).is_negative());
    assert!(!BigInt::from(u128::MAX).is_negative());
    assert!(!BigInt::from(usize::MAX).is_negative());
}

#[test]
fn signed_and_unsigned_primitives_of_the_same_value_are_equal() {
    assert_eq!(BigInt::from(200i32), BigInt::from(200u8));
    assert_eq!(
        BigInt::from(i64::MAX),
        BigInt::from(i64::MAX.unsigned_abs())
    );
    assert_eq!(BigInt::from(7isize), BigInt::from(7usize));
}

#[test]
fn from_biguint_keeps_the_magnitude() {
    let magnitude: BigUint = TWO_200_PLUS_12345.parse().unwrap();
    let value = BigInt::from(magnitude.clone());
    assert!(!value.is_negative());
    assert_eq!(value.magnitude(), &magnitude);
}

#[test]
fn to_bigint_of_a_biguint_is_the_same_value() {
    let magnitude: BigUint = TWO_200_PLUS_12345.parse().unwrap();
    assert_eq!(magnitude.to_bigint(), int(TWO_200_PLUS_12345));
}

#[test]
fn i128_min_has_a_magnitude_of_two_to_the_127() {
    let value = BigInt::from(i128::MIN);
    assert!(value.is_negative());
    assert_eq!(value.magnitude(), &BigUint::from(1u128 << 127));
}

#[test]
fn display_of_a_negative_value_starts_with_a_minus_sign() {
    assert_eq!(BigInt::from(-42i32).to_string(), "-42");
    assert_eq!(
        BigInt::from(i128::MIN).to_string(),
        "-170141183460469231731687303715884105728"
    );
}

#[test]
fn display_of_zero_has_no_sign() {
    assert_eq!(BigInt::ZERO.to_string(), "0");
    assert_eq!((-BigInt::ZERO).to_string(), "0");
}

#[test]
fn from_str_reads_a_negative_value() {
    assert_eq!(int("-12345"), BigInt::from(-12345i32));
}

#[test]
fn from_str_reads_a_negative_value_above_two_to_the_128() {
    let value = int(MINUS_TWO_200_PLUS_12345);
    assert!(value.is_negative());
    assert_eq!(
        value.magnitude(),
        &TWO_200_PLUS_12345.parse::<BigUint>().unwrap()
    );
    assert_eq!(value.to_string(), MINUS_TWO_200_PLUS_12345);
}

#[test]
fn from_str_of_minus_zero_is_zero() {
    let value = int("-0");
    assert_eq!(value, BigInt::ZERO);
    assert!(!value.is_negative());
    assert_eq!(value.to_string(), "0");
}

#[test]
fn from_str_reads_a_leading_plus_sign() {
    assert_eq!(int("+7"), BigInt::from(7u8));
}

#[test]
fn from_str_refuses_a_lone_minus_sign() {
    assert!("-".parse::<BigInt>().is_err());
}

#[test]
fn from_str_refuses_two_minus_signs() {
    assert!("--1".parse::<BigInt>().is_err());
}

#[test]
fn from_str_of_an_empty_string_names_the_empty_input() {
    assert_eq!(
        "".parse::<BigInt>().unwrap_err().to_string(),
        "cannot parse integer from empty string"
    );
}

#[test]
fn from_str_of_a_letter_names_an_invalid_digit() {
    assert_eq!(
        "-12a".parse::<BigInt>().unwrap_err().to_string(),
        "invalid digit found in string"
    );
}

#[test]
fn div_truncates_toward_zero_for_every_sign_combination() {
    assert_eq!(BigInt::from(7) / BigInt::from(2), BigInt::from(3));
    assert_eq!(BigInt::from(-7) / BigInt::from(2), BigInt::from(-3));
    assert_eq!(BigInt::from(7) / BigInt::from(-2), BigInt::from(-3));
    assert_eq!(BigInt::from(-7) / BigInt::from(-2), BigInt::from(3));
}

#[test]
fn rem_takes_the_sign_of_the_dividend_for_every_sign_combination() {
    assert_eq!(BigInt::from(7) % BigInt::from(2), BigInt::from(1));
    assert_eq!(BigInt::from(-7) % BigInt::from(2), BigInt::from(-1));
    assert_eq!(BigInt::from(7) % BigInt::from(-2), BigInt::from(1));
    assert_eq!(BigInt::from(-7) % BigInt::from(-2), BigInt::from(-1));
}

#[test]
fn div_of_large_values_truncates_toward_zero_for_every_sign_combination() {
    let dividend = int(TWO_200_PLUS_12345);
    let divisor = int("1180591620717411303427");
    let quotient = int("1361129467683753853850039665213252304896");
    assert_eq!(&dividend / &divisor, quotient);
    assert_eq!(-&dividend / &divisor, -&quotient);
    assert_eq!(&dividend / -&divisor, -&quotient);
    assert_eq!(-&dividend / -&divisor, quotient);
}

#[test]
fn rem_of_large_values_takes_the_sign_of_the_dividend_for_every_sign_combination() {
    let dividend = int(TWO_200_PLUS_12345);
    let divisor = int("1180591620717411303427");
    let remainder = int("10376293541461635129");
    assert_eq!(&dividend % &divisor, remainder);
    assert_eq!(-&dividend % &divisor, -&remainder);
    assert_eq!(&dividend % -&divisor, remainder);
    assert_eq!(-&dividend % -&divisor, -&remainder);
}

#[test]
fn div_and_rem_rebuild_the_dividend_for_every_sign_combination() {
    let magnitude = int(TWO_200_PLUS_12345);
    let divisor_magnitude = int("1180591620717411303427");
    for dividend in [magnitude.clone(), -&magnitude] {
        for divisor in [divisor_magnitude.clone(), -&divisor_magnitude] {
            let quotient = &dividend / &divisor;
            let remainder = &dividend % &divisor;
            assert_eq!(quotient * &divisor + remainder, dividend);
        }
    }
}

#[test]
fn rem_of_an_exact_negative_multiple_is_zero_without_a_sign() {
    let remainder = BigInt::from(-6) % BigInt::from(3);
    assert_eq!(remainder, BigInt::ZERO);
    assert!(!remainder.is_negative());
}

#[test]
fn div_of_a_smaller_negative_magnitude_is_zero_without_a_sign() {
    let quotient = BigInt::from(-1) / BigInt::from(2);
    assert_eq!(quotient, BigInt::ZERO);
    assert!(!quotient.is_negative());
}

#[test]
#[should_panic(expected = "attempt to divide by zero")]
fn div_by_zero_panics() {
    let _ = BigInt::from(-1) / BigInt::ZERO;
}

#[test]
#[should_panic(expected = "attempt to divide by zero")]
fn rem_by_zero_panics() {
    let _ = BigInt::from(-1) % BigInt::ZERO;
}

#[test]
fn neg_flips_the_sign() {
    assert_eq!(-BigInt::from(5), BigInt::from(-5));
    assert_eq!(-BigInt::from(-5), BigInt::from(5));
}

#[test]
fn neg_of_zero_is_zero_without_a_sign() {
    let negated = -BigInt::ZERO;
    assert_eq!(negated, BigInt::ZERO);
    assert!(!negated.is_negative());
}

#[test]
fn neg_of_a_reference_leaves_the_operand_unchanged() {
    let value = int(TWO_200_PLUS_12345);
    let negated = -&value;
    assert_eq!(negated, int(MINUS_TWO_200_PLUS_12345));
    assert!(!value.is_negative());
}

#[test]
fn to_biguint_of_a_negative_value_is_none() {
    assert!(BigInt::from(-1).to_biguint().is_none());
    assert!(int(MINUS_TWO_200_PLUS_12345).to_biguint().is_none());
}

#[test]
fn to_biguint_of_a_positive_value_is_its_magnitude() {
    assert_eq!(
        int(TWO_200_PLUS_12345).to_biguint(),
        Some(TWO_200_PLUS_12345.parse::<BigUint>().unwrap())
    );
}

#[test]
fn to_biguint_of_zero_is_zero() {
    assert_eq!(BigInt::ZERO.to_biguint(), Some(BigUint::ZERO));
    assert_eq!(int("-0").to_biguint(), Some(BigUint::ZERO));
}

#[test]
fn magnitude_drops_the_sign() {
    assert_eq!(BigInt::from(-300).magnitude(), &BigUint::from(300u16));
    assert_eq!(BigInt::from(300).magnitude(), &BigUint::from(300u16));
}

#[test]
fn bits_counts_the_bits_of_the_magnitude() {
    assert_eq!(BigInt::ZERO.bits(), 0);
    assert_eq!(BigInt::from(-256).bits(), 9);
    assert_eq!(BigInt::from(i128::MIN).bits(), 128);
    assert_eq!(int(MINUS_TWO_200_PLUS_12345).bits(), 201);
}

#[test]
fn i128_bounds_convert_back_to_i128() {
    assert_eq!(i128::try_from(&BigInt::from(i128::MAX)).unwrap(), i128::MAX);
    assert_eq!(i128::try_from(&BigInt::from(i128::MIN)).unwrap(), i128::MIN);
}

#[test]
fn one_past_the_i128_bounds_does_not_fit_in_i128() {
    let above = BigInt::from(i128::MAX) + BigInt::ONE;
    let below = BigInt::from(i128::MIN) - BigInt::ONE;
    assert!(i128::try_from(&above).is_err());
    assert!(i128::try_from(&below).is_err());
}

#[test]
fn u128_max_converts_back_to_u128() {
    assert_eq!(u128::try_from(&BigInt::from(u128::MAX)).unwrap(), u128::MAX);
}

#[test]
fn two_to_the_128_does_not_fit_in_u128() {
    let value = BigInt::from(u128::MAX) + BigInt::ONE;
    assert!(u128::try_from(&value).is_err());
}

#[test]
fn negative_values_do_not_fit_in_unsigned_widths() {
    let value = BigInt::from(-1);
    assert!(u8::try_from(&value).is_err());
    assert!(u16::try_from(&value).is_err());
    assert!(u32::try_from(&value).is_err());
    assert!(u64::try_from(&value).is_err());
    assert!(u128::try_from(&value).is_err());
    assert!(usize::try_from(&value).is_err());
}

#[test]
fn narrow_signed_widths_convert_at_their_bounds() {
    assert_eq!(i8::try_from(&BigInt::from(i8::MIN)).unwrap(), i8::MIN);
    assert_eq!(i8::try_from(&BigInt::from(i8::MAX)).unwrap(), i8::MAX);
    assert_eq!(i16::try_from(&BigInt::from(i16::MIN)).unwrap(), i16::MIN);
    assert_eq!(i32::try_from(&BigInt::from(i32::MIN)).unwrap(), i32::MIN);
    assert_eq!(i64::try_from(&BigInt::from(i64::MIN)).unwrap(), i64::MIN);
    assert_eq!(i64::try_from(&BigInt::from(i64::MAX)).unwrap(), i64::MAX);
    assert_eq!(
        isize::try_from(&BigInt::from(isize::MIN)).unwrap(),
        isize::MIN
    );
}

#[test]
fn narrow_signed_widths_refuse_one_past_their_bounds() {
    assert!(i8::try_from(&BigInt::from(128)).is_err());
    assert!(i8::try_from(&BigInt::from(-129)).is_err());
    assert!(i16::try_from(&BigInt::from(32_768)).is_err());
    assert!(i32::try_from(&(BigInt::from(i32::MIN) - BigInt::ONE)).is_err());
    assert!(i64::try_from(&(BigInt::from(i64::MAX) + BigInt::ONE)).is_err());
    assert!(i64::try_from(&(BigInt::from(i64::MIN) - BigInt::ONE)).is_err());
    assert!(isize::try_from(&(BigInt::from(isize::MAX) + BigInt::ONE)).is_err());
}

#[test]
fn try_from_takes_owned_values() {
    assert_eq!(i64::try_from(BigInt::from(-9)).unwrap(), -9);
    assert!(u64::try_from(BigInt::from(-9)).is_err());
}

#[test]
fn try_from_error_names_the_out_of_range_conversion() {
    assert_eq!(
        u8::try_from(&BigInt::from(-1)).unwrap_err().to_string(),
        "out of range conversion regarding big integer attempted"
    );
}

#[test]
fn add_of_large_values_with_opposite_signs() {
    assert_eq!(
        int(MINUS_TWO_200_PLUS_12345) + int(TWO_130_PLUS_7),
        int("-1606938044258990275540600962873478848668349495353065762467890")
    );
}

#[test]
fn sub_of_large_values_with_opposite_signs() {
    assert_eq!(
        int(MINUS_TWO_200_PLUS_12345) - int(TWO_130_PLUS_7),
        int("-1606938044258990275543323221808846356376056492212519908159552")
    );
    assert_eq!(
        int(TWO_130_PLUS_7) - int(MINUS_TWO_200_PLUS_12345),
        int("1606938044258990275543323221808846356376056492212519908159552")
    );
}

#[test]
fn mul_of_large_values_with_opposite_signs_is_negative() {
    assert_eq!(
        int(MINUS_TWO_200_PLUS_12345) * int(TWO_130_PLUS_7),
        int(concat!(
            "-21872507247830119243725022271176213653644179972030253683713674843348970",
            "78742852782294973441151947151"
        ))
    );
}

#[test]
fn mul_of_two_large_negative_values_is_positive() {
    let other = -(BigInt::from(1u128 << 75) * BigInt::from(1u128 << 75) + BigInt::ONE);
    assert_eq!(
        int(MINUS_TWO_200_PLUS_12345) * other,
        int(concat!(
            "22934986159900715116108208953020869407965649907752191680141984876953400",
            "43161311950885075564351563528941625"
        ))
    );
}

#[test]
fn add_of_a_value_and_its_negation_is_zero_without_a_sign() {
    let value = int(TWO_200_PLUS_12345);
    let sum = -&value + &value;
    assert_eq!(sum, BigInt::ZERO);
    assert!(!sum.is_negative());
}

#[test]
fn sub_crosses_zero() {
    assert_eq!(BigInt::from(5) - BigInt::from(7), BigInt::from(-2));
    assert_eq!(
        int(TWO_130_PLUS_7) - (int(TWO_130_PLUS_7) + BigInt::ONE),
        BigInt::from(-1)
    );
}

#[test]
fn mul_by_zero_is_zero_without_a_sign() {
    let product = int(MINUS_TWO_200_PLUS_12345) * BigInt::ZERO;
    assert_eq!(product, BigInt::ZERO);
    assert!(!product.is_negative());
}

#[test]
fn pow_of_a_negative_base_alternates_the_sign() {
    assert_eq!(BigInt::from(-2).pow(3), BigInt::from(-8));
    assert_eq!(BigInt::from(-2).pow(4), BigInt::from(16));
    assert_eq!(BigInt::from(-2).pow(0), BigInt::ONE);
    assert_eq!(
        BigInt::from(-3).pow(101),
        int("-1546132562196033993109383389296863818106322566003")
    );
}

#[test]
fn add_accepts_owned_and_borrowed_operands() {
    let a = BigInt::from(-7);
    let b = BigInt::from(2);
    assert_eq!(a.clone() + b.clone(), BigInt::from(-5));
    assert_eq!(a.clone() + &b, BigInt::from(-5));
    assert_eq!(&a + b.clone(), BigInt::from(-5));
    assert_eq!(&a + &b, BigInt::from(-5));
}

#[test]
fn sub_accepts_owned_and_borrowed_operands() {
    let a = BigInt::from(-7);
    let b = BigInt::from(2);
    assert_eq!(a.clone() - b.clone(), BigInt::from(-9));
    assert_eq!(a.clone() - &b, BigInt::from(-9));
    assert_eq!(&a - b.clone(), BigInt::from(-9));
    assert_eq!(&a - &b, BigInt::from(-9));
}

#[test]
fn mul_accepts_owned_and_borrowed_operands() {
    let a = BigInt::from(-7);
    let b = BigInt::from(2);
    assert_eq!(a.clone() * b.clone(), BigInt::from(-14));
    assert_eq!(a.clone() * &b, BigInt::from(-14));
    assert_eq!(&a * b.clone(), BigInt::from(-14));
    assert_eq!(&a * &b, BigInt::from(-14));
}

#[test]
fn div_accepts_owned_and_borrowed_operands() {
    let a = BigInt::from(-7);
    let b = BigInt::from(2);
    assert_eq!(a.clone() / b.clone(), BigInt::from(-3));
    assert_eq!(a.clone() / &b, BigInt::from(-3));
    assert_eq!(&a / b.clone(), BigInt::from(-3));
    assert_eq!(&a / &b, BigInt::from(-3));
}

#[test]
fn rem_accepts_owned_and_borrowed_operands() {
    let a = BigInt::from(-7);
    let b = BigInt::from(2);
    assert_eq!(a.clone() % b.clone(), BigInt::from(-1));
    assert_eq!(a.clone() % &b, BigInt::from(-1));
    assert_eq!(&a % b.clone(), BigInt::from(-1));
    assert_eq!(&a % &b, BigInt::from(-1));
}

#[test]
fn add_of_a_negative_primitive_subtracts() {
    assert_eq!(BigInt::from(10) + -15i32, BigInt::from(-5));
    assert_eq!(BigInt::from(10) + -15i64, BigInt::from(-5));
    assert_eq!(BigInt::from(i128::MAX) + i128::MIN, BigInt::from(-1));
}

#[test]
fn sub_of_an_unsigned_primitive_crosses_zero() {
    assert_eq!(BigInt::from(3) - 5u64, BigInt::from(-2));
    assert_eq!(BigInt::from(3) - 5u32, BigInt::from(-2));
    assert_eq!(BigInt::ZERO - u128::MAX, -BigInt::from(u128::MAX));
}

#[test]
fn mul_by_a_negative_primitive_flips_the_sign() {
    assert_eq!(
        int(MINUS_TWO_200_PLUS_12345) * -3i64,
        int("4820814132776970826625886277023487807566608981348378505941163")
    );
    assert_eq!(BigInt::from(4) * -3i32, BigInt::from(-12));
}

#[test]
fn div_and_rem_by_a_negative_primitive_truncate_toward_zero() {
    assert_eq!(BigInt::from(-7) / -2i32, BigInt::from(3));
    assert_eq!(BigInt::from(-7) % -2i32, BigInt::from(-1));
    assert_eq!(BigInt::from(7) / -2i64, BigInt::from(-3));
    assert_eq!(BigInt::from(7) % -2i64, BigInt::from(1));
    assert_eq!(
        int(MINUS_TWO_200_PLUS_12345) / -1000i32,
        int("1606938044258990275541962092341162602522202993782792835313")
    );
    assert_eq!(int(MINUS_TWO_200_PLUS_12345) % -1000i32, BigInt::from(-721));
}

#[test]
fn add_assign_accepts_owned_borrowed_and_primitive_operands() {
    let mut value = BigInt::from(-10);
    value += BigInt::from(3);
    value += &BigInt::from(-4);
    value += 20i32;
    assert_eq!(value, BigInt::from(9));
}

#[test]
fn sub_assign_accepts_owned_borrowed_and_primitive_operands() {
    let mut value = BigInt::from(10);
    value -= BigInt::from(3);
    value -= &BigInt::from(-4);
    value -= 20i64;
    assert_eq!(value, BigInt::from(-9));
}

#[test]
fn mul_assign_accepts_owned_borrowed_and_primitive_operands() {
    let mut value = BigInt::from(-2);
    value *= BigInt::from(3);
    value *= &BigInt::from(-4);
    value *= -5i32;
    assert_eq!(value, BigInt::from(-120));
}

#[test]
fn div_assign_accepts_owned_borrowed_and_primitive_operands() {
    let mut value = BigInt::from(-1000);
    value /= BigInt::from(3);
    value /= &BigInt::from(-4);
    value /= -5i32;
    assert_eq!(value, BigInt::from(-16));
}

#[test]
fn rem_assign_accepts_owned_borrowed_and_primitive_operands() {
    let mut value = BigInt::from(-1000);
    value %= BigInt::from(301);
    value %= &BigInt::from(-50);
    value %= 7i32;
    assert_eq!(value, BigInt::from(-5));
}

#[test]
fn negative_values_order_below_positive_values() {
    assert!(BigInt::from(-1) < BigInt::ZERO);
    assert!(BigInt::ZERO < BigInt::ONE);
    assert!(int(MINUS_TWO_200_PLUS_12345) < BigInt::ONE);
}

#[test]
fn larger_negative_magnitudes_order_lower() {
    assert!(int(MINUS_TWO_200_PLUS_12345) < -int(TWO_130_PLUS_7));
    assert!(BigInt::from(-3) < BigInt::from(-2));
}

#[test]
fn ordering_agrees_with_i128_ordering() {
    let numbers = [i128::MIN, -(1 << 64), -1, 0, 1, 1 << 64, i128::MAX];
    for a in numbers {
        for b in numbers {
            assert_eq!(
                BigInt::from(a).cmp(&BigInt::from(b)),
                a.cmp(&b),
                "{a} against {b}"
            );
        }
    }
}

#[test]
fn equal_values_hash_equally() {
    let state = RandomState::new();
    assert_eq!(state.hash_one(int("-0")), state.hash_one(BigInt::ZERO));
    assert_eq!(
        state.hash_one(int("-123")),
        state.hash_one(BigInt::from(-123))
    );
    assert_eq!(
        state.hash_one(int(MINUS_TWO_200_PLUS_12345) + int(TWO_200_PLUS_12345)),
        state.hash_one(BigInt::ZERO)
    );
}
